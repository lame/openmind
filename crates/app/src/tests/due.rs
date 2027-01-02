//! Private sessions that are paid before they are booked, whole or with a deposit.

use openmind_contract::appointments::{
    AppointmentOptions, BookAppointment, MoveAppointment, MoveAppointmentForClient, OptionPlan,
};
use openmind_contract::bookings::{
    BookingMade, Bookings, CancelBooking, CheckIn, ListMyBookings, MarkNoShow, Payment,
    SetBookingRules, UndoCheckIn,
};
use openmind_contract::checkout::{CheckCheckout, Checkout, StartCheckout};
use openmind_contract::people::SetGuardian;
use openmind_contract::requests::AcceptOffer;
use openmind_contract::sales::{Bills, ListMyBills, SaleLine};
use openmind_contract::schedule::{CancelSession, GetOfficeSchedule, OfficeSchedule};
use openmind_core::appointment::{Deposit, DepositKept, PaidWhen};
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, MissedRule};
use openmind_core::id::{Booking, Order, Studio as StudioKind};
use openmind_core::order::OrderState;
use openmind_core::payment::{PaymentFailure, PaymentState};
use openmind_ports::ambient::Clock;
use openmind_testkit::stripe::GOOD_CARD;

use super::booking::{EVE, FLO, GUS};
use super::cards::buying::{PAID, Shop, minutes, stands};
use super::office::{ANA, wrong};
use super::private::{ELEVEN, FRIDAY, NINE, Private};
use super::products::cents;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::appointments::options::ListAppointmentOptions;
use crate::jobs::run_at_once;

const SENT_BACK: (OrderState, PaymentState, Option<PaymentFailure>) = (
    OrderState::Void,
    PaymentState::Failed,
    Some(PaymentFailure::SentBack),
);

/// A studio with an hour for $90 that takes cards.
struct Studio {
    shop: Shop,
    hour: BookAppointment,
}

/// Paid whole when it is booked, or with a deposit of this many cents.
fn open(deposit: Option<i64>) -> Studio {
    let private = Private::open();
    let plan = OptionPlan {
        paid: deposit.map_or(PaidWhen::AtBooking, |_| PaidWhen::Deposit),
        deposit: deposit.map(|amount| Deposit {
            amount: cents(amount),
            kept: DepositKept::LateOrNoShow,
        }),
        ..private.plan.clone()
    };
    assert!(private.change(plan).is_ok());
    let hour = private.asks(NINE);
    let shop = Shop::of(private.desk.classes.office, id(2));
    Studio { shop, hour }
}

impl Studio {
    fn books(&self, person: u8) -> Outcome {
        self.shop.till.act(person, &self.hour)
    }

    fn keeps(&self) -> Id<Booking> {
        let made: BookingMade = read(self.books(FLO));
        assert_eq!(made.state, BookingState::Held);
        assert!(made.kept_until.is_some());
        made.booking_id
    }

    fn wants(&self, booking: &Id<Booking>) -> StartCheckout {
        StartCheckout {
            lines: Vec::new(),
            booking_id: Some(booking.clone()),
            ..self.shop.wants()
        }
    }

    /// Of the hour, how many have a place, and how many of these are only kept.
    fn places(&self) -> (u32, u32) {
        let week = format!(
            "studio_id={}&from=2027-01-04&to=2027-01-10",
            id::<StudioKind>(1)
        );
        let office = &self.shop.till.office;
        let all: OfficeSchedule = read(office.ask::<GetOfficeSchedule>(ANA, pairs(&week)));
        let hour = all.items.iter().find(|one| one.booked > 0);
        hour.map_or((0, 0), |one| (one.booked, one.kept))
    }

    fn starts(&self, booking: &Id<Booking>) -> Checkout {
        let begun: Checkout = read(self.shop.till.act(FLO, &self.wants(booking)));
        assert_eq!(begun.order.state, OrderState::AwaitingPayment);
        self.shop.till.works();
        begun
    }

    /// What the page that took the card is told, and nothing of it changes later.
    fn pays(&self, order: &Id<Order>) -> Checkout {
        assert!(self.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
        let check = CheckCheckout {
            order_id: order.clone(),
        };
        let told: Checkout = read(self.shop.till.act(FLO, &check));
        self.shop.waits(minutes(2));
        let later: Checkout = read(self.shop.till.act(FLO, &check));
        assert_eq!(stands(&told), stands(&later));
        later
    }

    fn coming(&self, person: u8) -> Vec<(BookingState, Payment)> {
        let all: Bookings = read(self.shop.till.asks::<ListMyBookings>(person, ""));
        let coming = all.coming.iter();
        coming.map(|one| (one.state, one.payment)).collect()
    }

    fn cancels(&self, booking: &Id<Booking>) {
        let booking_id = booking.clone();
        let done = self.shop.till.act(FLO, &CancelBooking { booking_id });
        assert!(done.is_ok());
    }

    /// Ten minutes are over, and the jobs ran.
    fn lets_it_run_out(&self) {
        let till = &self.shop.till;
        till.clock.pass(minutes(11));
        let ask = Ask {
            now: till.clock.now(),
            ..till.office.studio.ask(&Actor::Visitor)
        };
        assert!(run_at_once(&till.office.studio.store, &ask).is_ok());
        till.works();
    }

    /// What came by card, what is still to be given, and what became credit.
    fn books_hold(&self) -> [i64; 3] {
        ["provider_clearing", "deferred_revenue", "client_credit"].map(|one| self.shop.holds(one))
    }

    /// What the hour costs is sold alone too, and pays for any such hour.
    fn pays_for_any_hour(&self) {
        self.shop.till.office.studio.script(
            "UPDATE products SET on_sale = 1;
             INSERT INTO product_coverage (product_id, line, service_id)
             SELECT product_id, 1, service_id FROM appointment_options;",
        );
    }

    fn passes(&self) -> i64 {
        let passes = "SELECT count(*) AS n FROM entitlements WHERE state <> 'void'";
        self.shop.till.office.studio.count(passes)
    }
}

#[test]
fn a_deposit_that_is_paid_books_the_time() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    // Nobody else gets the time meanwhile, and asking twice is asking once.
    assert_eq!(code(studio.books(EVE)), Some(ProblemCode::TimeTaken));
    assert_eq!((studio.keeps(), studio.places()), (booking.clone(), (1, 1)));
    let begun = studio.starts(&booking);
    assert_eq!(begun.order.total, cents(3_000));
    let paid = studio.pays(&begun.order.order_id);
    assert_eq!(stands(&paid), PAID);
    let now = (paid.place.unwrap().state, studio.places());
    assert_eq!(now, (BookingState::Booked, (1, 0)));
    assert_eq!(
        studio.coming(FLO),
        [(BookingState::Booked, Payment::Deposit)]
    );
    assert_eq!(studio.books_hold(), [3_000, -3_000, 0]);
    studio.lets_it_run_out();
    assert_eq!(studio.coming(FLO).len(), 1);
    studio.cancels(&booking);
    studio.shop.waits(minutes(2));
    // Only what Stripe keeps of its fee is missing.
    assert_eq!(
        (studio.books_hold()[1..].to_vec(), studio.passes()),
        (vec![0, 0], 0)
    );
    studio.shop.till.office.books_agree();
}

#[test]
fn all_of_it_is_due_where_it_is_paid_at_booking() {
    let studio = open(None);
    studio.pays_for_any_hour();
    let booking = studio.keeps();
    let begun = studio.starts(&booking);
    assert_eq!(begun.order.total, cents(9_000));
    assert_eq!(stands(&studio.pays(&begun.order.order_id)), PAID);
    let (state, _) = studio.coming(FLO)[0];
    assert_eq!(state, BookingState::Booked);
    // They paid a whole visit, so after a cancel in time they have it for another day.
    studio.cancels(&booking);
    assert_eq!(studio.books_hold(), [9_000, -9_000, 0]);
    let again: BookingMade = read(studio.books(FLO));
    assert_eq!(again.state, BookingState::Booked);
    studio.shop.till.office.books_agree();
}

#[test]
fn a_time_that_nobody_paid_is_free_again() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    studio.starts(&booking);
    studio.shop.till.clock.pass(minutes(11));
    // Also before any job ran.
    let again = studio.keeps();
    assert_ne!(again, booking);
    studio.lets_it_run_out();
    assert_eq!(studio.coming(FLO), []);
    let other: BookingMade = read(studio.books(EVE));
    assert_eq!(other.state, BookingState::Held);
    let late = studio.shop.till.act(FLO, &studio.wants(&booking));
    assert_eq!(code(late), Some(ProblemCode::WrongMoment));
    assert_eq!((studio.books_hold(), studio.passes()), ([0, 0, 0], 0));
}

#[test]
fn money_that_comes_late_books_the_time_if_it_is_still_free() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    let begun = studio.starts(&booking);
    studio.lets_it_run_out();
    assert_eq!(studio.coming(FLO), []);
    let paid = studio.pays(&begun.order.order_id);
    assert_eq!(stands(&paid), PAID);
    let place = paid.place.unwrap();
    assert_eq!(place.state, BookingState::Booked);
    assert_ne!(place.booking_id, booking);
    assert_eq!(
        studio.coming(FLO),
        [(BookingState::Booked, Payment::Deposit)]
    );
    assert_eq!(studio.books_hold(), [3_000, -3_000, 0]);
    studio.shop.till.office.books_agree();
}

#[test]
fn money_that_comes_late_goes_back_if_someone_else_has_the_time() {
    for deposit in [None, Some(3_000)] {
        let studio = open(deposit);
        let begun = studio.starts(&studio.keeps());
        studio.lets_it_run_out();
        assert!(studio.books(EVE).is_ok());
        let paid = studio.pays(&begun.order.order_id);
        assert_eq!(stands(&paid), SENT_BACK);
        assert_eq!(studio.coming(FLO), []);
        assert_eq!((studio.books_hold(), studio.passes()), ([0, 0, 0], 0));
    }
}

#[test]
fn money_for_a_time_that_was_given_up_goes_back() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    let begun = studio.starts(&booking);
    studio.cancels(&booking);
    let paid = studio.pays(&begun.order.order_id);
    assert_eq!(stands(&paid), SENT_BACK);
    assert_eq!((studio.coming(FLO), studio.passes()), (vec![], 0));
    // The time is free at once.
    assert!(studio.books(EVE).is_ok());
}

#[test]
fn a_session_that_the_studio_cancelled_does_not_come_back_with_the_money() {
    let studio = open(Some(3_000));
    let begun = studio.starts(&studio.keeps());
    let office = &studio.shop.till.office;
    let cancel = CancelSession {
        session_id: begun.place.unwrap().session_id,
        ..CancelSession::example()
    };
    assert_eq!(code(office.act(ANA, &cancel)), None);
    let paid = studio.pays(&begun.order.order_id);
    assert_eq!(stands(&paid), SENT_BACK);
    let coming = studio.coming(FLO);
    assert_eq!(coming, [(BookingState::Cancelled, Payment::NotNeeded)]);
    assert_eq!(studio.passes(), 0);
}

#[test]
fn what_was_paid_goes_back_if_no_other_hour_could_be_booked_with_it() {
    let studio = open(None);
    let booking = studio.keeps();
    let begun = studio.starts(&booking);
    assert_eq!(stands(&studio.pays(&begun.order.order_id)), PAID);
    studio.cancels(&booking);
    studio.shop.waits(minutes(2));
    assert_eq!((studio.books_hold(), studio.passes()), ([0, 0, 0], 0));
    studio.shop.till.office.books_agree();
}

#[test]
fn one_time_has_one_order_and_only_for_who_keeps_it() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    let first = studio.starts(&booking).order.order_id;
    assert_eq!(studio.starts(&booking).order.order_id, first);
    let till = &studio.shop.till;
    let other = till.act(EVE, &studio.wants(&booking));
    assert_eq!(code(other), Some(ProblemCode::DoesNotFit));
    let with_code = StartCheckout {
        code: Some("SPRING".into()),
        ..studio.wants(&booking)
    };
    let refused = till.act(FLO, &with_code);
    assert_eq!(code(refused), Some(ProblemCode::DiscountNotForThis));
    let nothing = StartCheckout {
        booking_id: None,
        ..studio.wants(&booking)
    };
    assert_eq!(wrong(till.act(FLO, &nothing))[0].0, "lines");
}

#[test]
fn a_pack_pays_for_a_time_that_is_kept_too() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    let first = studio.starts(&booking).order.order_id;
    let till = &studio.shop.till;
    studio.pays_for_any_hour();
    let with_pack = StartCheckout {
        lines: vec![SaleLine {
            product_id: id(2),
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        ..studio.wants(&booking)
    };
    let second: Checkout = read(till.act(FLO, &with_pack));
    assert_ne!(second.order.order_id, first);
    till.works();
    // The form for the deposit takes no money any more.
    assert!(!till.stripe.fills_in("pi_000", GOOD_CARD));
    assert!(till.stripe.fills_in("pi_001", GOOD_CARD));
    let order_id = second.order.order_id;
    let paid: Checkout = read(till.act(FLO, &CheckCheckout { order_id }));
    assert_eq!(stands(&paid), PAID);
    assert_eq!(studio.coming(FLO), [(BookingState::Booked, Payment::Order)]);
    assert_eq!(studio.passes(), 1);
}

#[test]
fn credit_that_is_enough_books_at_once() {
    let studio = open(Some(3_000));
    let till = &studio.shop.till;
    assert!(till.office.gives_credit(FLO, 5_000).is_ok());
    let wanted = StartCheckout {
        use_credit: true,
        ..studio.wants(&studio.keeps())
    };
    let done: Checkout = read(till.act(FLO, &wanted));
    assert_eq!(done.order.state, OrderState::Paid);
    assert_eq!(done.place.unwrap().state, BookingState::Booked);
    assert_eq!(studio.books_hold(), [0, -3_000, -2_000]);
}

#[test]
fn an_hour_without_a_price_is_not_kept() {
    let studio = open(Some(3_000));
    let office = &studio.shop.till.office;
    office.studio.script("DELETE FROM prices;");
    assert_eq!(code(studio.books(FLO)), Some(ProblemCode::NoUsablePass));
    assert_eq!(
        office
            .studio
            .count("SELECT count(*) AS n FROM sessions WHERE appointment_option_id IS NOT NULL"),
        0
    );
}

#[test]
fn an_offered_time_is_kept_until_it_is_paid() {
    let private = Private::open();
    let plan = OptionPlan {
        paid: PaidWhen::Deposit,
        deposit: Some(Deposit {
            amount: cents(3_000),
            kept: DepositKept::Never,
        }),
        ..private.plan.clone()
    };
    assert!(private.change(plan).is_ok());
    let request = private.request(FLO);
    let offer = super::requests::at(ELEVEN);
    assert!(private.answer(ANA, &request, offer).is_ok());
    let version = private.mine(FLO)[0].version;
    let hour = private.asks(ELEVEN);
    assert!(!private.times(EVE, FRIDAY).contains(&"11:00".to_owned()));
    let shop = Shop::of(private.desk.classes.office, id(2));
    let studio = Studio { shop, hour };
    let accept = AcceptOffer {
        request_id: request,
        version,
        pass_id: None,
    };
    let made: BookingMade = read(studio.shop.till.act(FLO, &accept));
    assert_eq!(made.state, BookingState::Held);
    let begun = studio.starts(&made.booking_id);
    assert_eq!(stands(&studio.pays(&begun.order.order_id)), PAID);
    assert_eq!(studio.coming(FLO).len(), 1);
}

impl Studio {
    fn act<C: Command>(&self, person: u8, command: &C) {
        assert_eq!(code(self.shop.till.act(person, command)), None);
    }

    fn rules(&self, policy: BookingPolicy) {
        let version = "SELECT version AS n FROM studios WHERE slug = 'x'";
        let version = self.shop.till.office.studio.count(version);
        self.act(
            ANA,
            &SetBookingRules {
                studio_id: id(1),
                rules: policy.into(),
                version: u32::try_from(version).unwrap(),
            },
        );
    }

    /// Pays the form that was opened as this one, counted from 0.
    fn fills_in(&self, form: u8, order_id: &Id<Order>) -> Checkout {
        self.shop.till.works();
        let stripe = &self.shop.till.stripe;
        assert!(stripe.fills_in(&format!("pi_00{form}"), GOOD_CARD));
        let order_id = order_id.clone();
        let told: Checkout = read(self.shop.till.act(FLO, &CheckCheckout { order_id }));
        self.shop.waits(minutes(2));
        told
    }

    fn fate(&self, order_id: &Id<Order>) -> OrderState {
        let order_id = order_id.clone();
        let told: Checkout = read(self.shop.till.act(FLO, &CheckCheckout { order_id }));
        told.order.state
    }

    fn keeps_and_pays(&self) -> Id<Booking> {
        let booking = self.keeps();
        let order = self.starts(&booking).order.order_id;
        assert_eq!(stands(&self.pays(&order)), PAID);
        booking
    }

    fn goes_to(&self, moment: &str) {
        let clock = &self.shop.till.clock;
        let moment: jiff::Timestamp = moment.parse().unwrap();
        clock.pass(moment.duration_since(clock.now()));
    }

    fn owes(&self) -> Vec<i64> {
        let bills: Bills = read(self.shop.till.asks::<ListMyBills>(FLO, ""));
        bills
            .items
            .iter()
            .map(|bill| bill.order.total.get())
            .collect()
    }

    /// The visit that the studio gives Flo for nothing.
    fn gives_a_pass(&self) {
        self.shop.till.office.studio.script(
            "INSERT INTO entitlements
             SELECT 'pas' || substr(person_id, 4), person_id, 'prd_00000000020000000000000000',
               'mer_00000000010000000000000000', 'courtesy', NULL, 1, 0, '2027-01-01', NULL,
               'active', 0
             FROM people WHERE given_name = 'Flo';",
        );
    }
}

#[test]
fn who_cancelled_late_and_books_the_same_time_again_pays_once() {
    for (deposit, price) in [(Some(3_000), 3_000), (None, 9_000)] {
        let studio = open(deposit);
        studio.rules(BookingPolicy {
            cancel_minutes: 5 * 24 * 60,
            ..BookingPolicy::default()
        });
        let first = studio.keeps_and_pays();
        studio.cancels(&first);
        assert_eq!(studio.shop.holds("provider_clearing"), price);
        let again = studio.keeps();
        let order = studio.starts(&again).order.order_id;
        assert_eq!(stands(&studio.fills_in(1, &order)), PAID);
        assert_eq!(studio.coming(FLO).len(), 1);
        // What the first one cost went back.
        assert_eq!(studio.books_hold(), [price, -price, 0]);
        studio.shop.till.office.books_agree();
    }
}

#[test]
fn what_was_paid_for_one_session_moves_with_it() {
    for deposit in [None, Some(3_000)] {
        let studio = open(deposit);
        let booking_id = studio.keeps_and_pays();
        let to = |starts_at: &str| MoveAppointment {
            booking_id: booking_id.clone(),
            starts_at: starts_at.parse().unwrap(),
            instructor_id: None,
        };
        studio.act(FLO, &to(ELEVEN));
        studio.act(
            ANA,
            &MoveAppointmentForClient {
                studio_id: id(1),
                booking_id: booking_id.clone(),
                starts_at: NINE.parse().unwrap(),
                instructor_id: None,
                version: None,
            },
        );
        assert_eq!(studio.coming(FLO).len(), 1);
    }
}

#[test]
fn who_was_missing_and_came_after_all_owes_what_went_back() {
    let studio = open(None);
    studio.rules(BookingPolicy {
        no_show: MissedRule::GiveBack,
        ..BookingPolicy::default()
    });
    let booking_id = studio.keeps_and_pays();
    studio.goes_to("2027-01-08T14:30:00Z");
    let studio_id = id(1);
    let missing = MarkNoShow {
        studio_id,
        booking_id: booking_id.clone(),
    };
    let studio_id = id(1);
    let came = CheckIn {
        studio_id,
        booking_id: booking_id.clone(),
    };
    let studio_id = id(1);
    let undo = UndoCheckIn {
        studio_id,
        booking_id,
    };
    // The same once more changes nothing.
    for _ in 0..2 {
        studio.act(ANA, &missing);
        studio.shop.waits(minutes(2));
        assert_eq!((studio.books_hold(), studio.owes()), ([0, 0, 0], vec![]));
        studio.act(ANA, &came);
        assert_eq!(studio.owes(), [9_000]);
        studio.act(ANA, &undo);
    }
    studio.shop.till.office.books_agree();
}

#[test]
fn a_pass_that_came_meanwhile_books_the_time_that_is_kept() {
    let studio = open(Some(3_000));
    let booking = studio.keeps();
    let order = studio.starts(&booking).order.order_id;
    studio.pays_for_any_hour();
    studio.gives_a_pass();
    let made: BookingMade = read(studio.books(FLO));
    assert_eq!(
        (made.state, made.booking_id),
        (BookingState::Booked, booking)
    );
    // Nobody can pay the deposit any more.
    studio.shop.till.works();
    assert!(!studio.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    studio.shop.waits(minutes(2));
    assert_eq!(studio.fate(&order), OrderState::Void);
    assert_eq!((studio.books_hold(), studio.passes()), ([0, 0, 0], 1));
}

#[test]
fn late_money_pays_for_the_same_time_that_they_took_once_more() {
    let studio = open(Some(3_000));
    let first = studio.starts(&studio.keeps()).order.order_id;
    studio.shop.till.clock.pass(minutes(11));
    let again = studio.keeps();
    let second = studio.starts(&again).order.order_id;
    let paid = studio.fills_in(0, &first);
    assert_eq!(stands(&paid), PAID);
    let place = paid.place.unwrap();
    assert_eq!(
        (place.booking_id, place.state, place.for_this_alone),
        (again, BookingState::Booked, true)
    );
    // The form that they opened for it takes nothing more.
    assert!(!studio.shop.till.stripe.fills_in("pi_001", GOOD_CARD));
    assert_eq!(studio.fate(&second), OrderState::Void);
    assert_eq!(studio.books_hold(), [3_000, -3_000, 0]);
}

#[test]
fn late_money_books_only_what_a_client_could_book_now() {
    for gone in [
        "UPDATE appointment_options SET archived_at = 1;",
        "UPDATE studios SET state = 'closed';",
        "UPDATE merchants SET state = 'paused';",
    ] {
        let studio = open(Some(3_000));
        let order = studio.starts(&studio.keeps()).order.order_id;
        studio.lets_it_run_out();
        studio.shop.till.office.studio.script(gone);
        assert_eq!(stands(&studio.fills_in(0, &order)), SENT_BACK, "{gone}");
        assert_eq!(studio.passes(), 0);
    }
}

#[test]
fn a_pack_that_is_paid_late_books_the_time_if_it_is_still_free() {
    for is_taken in [false, true] {
        let studio = open(Some(3_000));
        studio.pays_for_any_hour();
        let with_pack = StartCheckout {
            lines: vec![SaleLine {
                product_id: id(2),
                quantity: 1,
                for_person_id: None,
                amount: None,
            }],
            ..studio.wants(&studio.keeps())
        };
        let begun: Checkout = read(studio.shop.till.act(FLO, &with_pack));
        studio.shop.till.works();
        studio.lets_it_run_out();
        assert!(!is_taken || studio.books(EVE).is_ok());
        let paid = studio.fills_in(0, &begun.order.order_id);
        assert_eq!(stands(&paid), PAID);
        let place = paid.place.unwrap();
        let state = if is_taken {
            BookingState::Cancelled
        } else {
            BookingState::Booked
        };
        assert_eq!((place.state, place.for_this_alone), (state, false));
        // In any case the pass is theirs.
        assert_eq!(studio.passes(), 1);
        assert_eq!(studio.coming(FLO).len(), usize::from(!is_taken));
    }
}

#[test]
fn one_person_keeps_three_times_at_once() {
    let studio = open(Some(3_000));
    let at = |hour: &str| BookAppointment {
        starts_at: format!("2027-01-{hour}:00:00Z").parse().unwrap(),
        ..studio.hour.clone()
    };
    for hour in ["07T14", "07T16", "08T14"] {
        studio.act(FLO, &at(hour));
    }
    let fourth = studio.shop.till.act(FLO, &at("08T16"));
    assert_eq!(code(fourth), Some(ProblemCode::TooManyRequests));
}

#[test]
fn a_guardian_pays_for_the_session_of_a_child() {
    let studio = open(Some(3_000));
    let hour = BookAppointment {
        person_id: Some(id(GUS)),
        ..studio.hour.clone()
    };
    let till = &studio.shop.till;
    let looks_after = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book: true,
        can_pay: false,
    };
    studio.act(ANA, &looks_after);
    let made: BookingMade = read(till.act(EVE, &hour));
    let begun: Checkout = read(till.act(EVE, &studio.wants(&made.booking_id)));
    till.works();
    assert!(till.stripe.fills_in("pi_000", GOOD_CARD));
    let order_id = begun.order.order_id;
    let paid: Checkout = read(till.act(EVE, &CheckCheckout { order_id }));
    assert_eq!(stands(&paid), PAID);
    assert_eq!(
        studio.coming(GUS),
        [(BookingState::Booked, Payment::Deposit)]
    );
}

#[test]
fn the_list_says_whether_tax_comes_on_top_and_cards_are_taken() {
    let studio = open(Some(3_000));
    let told = || -> (bool, bool) {
        let all: AppointmentOptions =
            read(studio.shop.till.asks::<ListAppointmentOptions>(FLO, ""));
        (all.items[0].adds_tax, all.items[0].takes_cards)
    };
    assert_eq!(told(), (false, true));
    studio.shop.till.office.studio.script(
        "UPDATE merchants SET tax_mode = 'exclusive';
         INSERT INTO tax_rates (tax_rate_id, merchant_id, name, rate_millionths, from_on)
         VALUES ('tax_00000000010000000000000000', 'mer_00000000010000000000000000', 'Sales',
           100000, '2026-01-01');
         UPDATE products SET tax_rate_id = 'tax_00000000010000000000000000';",
    );
    assert_eq!(told(), (true, true));
    let begun = studio.starts(&studio.keeps());
    assert_eq!(begun.order.total, cents(3_300));
}

#[test]
fn what_a_bank_gives_back_after_a_cancel_goes_to_the_client() {
    for (deposit, price) in [(Some(3_000), 3_000), (None, 9_000)] {
        let studio = open(deposit);
        let booking = studio.keeps_and_pays();
        let stripe = &studio.shop.till.stripe;
        stripe.disputes("pi_000", -price);
        let _ = studio.shop.reads();
        studio.cancels(&booking);
        let refunds = || {
            let studio = &studio.shop.till.office.studio;
            studio.count("SELECT coalesce(sum(amount_cents), 0) AS n FROM refunds")
        };
        assert_eq!(refunds(), 0);
        stripe.disputes("pi_000", price);
        let _ = studio.shop.reads();
        assert_eq!(refunds(), price);
        studio.shop.waits(minutes(5));
        assert_eq!(stripe.refunded(), price);
        studio.shop.till.office.books_agree();
    }
}

#[test]
fn what_a_bank_gives_back_stays_while_the_session_is_to_come() {
    for deposit in [Some(3_000), None] {
        let studio = open(deposit);
        let _ = studio.keeps_and_pays();
        for amount in [-3_000, 3_000] {
            studio.shop.till.stripe.disputes("pi_000", amount);
            let _ = studio.shop.reads();
        }
        assert_eq!(studio.coming(FLO)[0].0, BookingState::Booked);
        let refunds = "SELECT count(*) AS n FROM refunds";
        assert_eq!(studio.shop.till.office.studio.count(refunds), 0);
    }
}

#[test]
fn a_session_whose_pass_stands_still_says_so_when_it_is_moved() {
    let studio = open(Some(3_000));
    let booking_id = studio.keeps();
    studio.pays_for_any_hour();
    let with_pack = StartCheckout {
        lines: vec![SaleLine {
            product_id: id(2),
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        ..studio.wants(&booking_id)
    };
    let till = &studio.shop.till;
    let begun: Checkout = read(till.act(FLO, &with_pack));
    till.works();
    let _ = studio.pays(&begun.order.order_id);
    let moves = MoveAppointment {
        booking_id: booking_id.clone(),
        starts_at: ELEVEN.parse().unwrap(),
        instructor_id: None,
    };
    till.stripe.disputes("pi_000", -9_000);
    let _ = studio.shop.reads();
    assert_eq!(code(till.act(FLO, &moves)), Some(ProblemCode::PassStopped));
    till.stripe.disputes("pi_000", 9_000);
    let _ = studio.shop.reads();
    assert!(till.act(FLO, &moves).is_ok());
}

impl Studio {
    /// The bank takes the first payment back and gives it again.
    fn bank_changes_its_mind(&self, amount: i64) {
        for amount in [amount.saturating_neg(), amount] {
            self.shop.till.stripe.disputes("pi_000", amount);
            let _ = self.shop.reads();
        }
    }

    fn paid_back(&self) -> i64 {
        let studio = &self.shop.till.office.studio;
        studio.count("SELECT coalesce(sum(amount_cents), 0) AS n FROM refunds")
    }
}

#[test]
fn a_visit_that_was_used_for_another_day_is_not_paid_back_later() {
    let studio = open(None);
    studio.pays_for_any_hour();
    let first = studio.keeps_and_pays();
    studio.cancels(&first);
    assert_eq!(studio.paid_back(), 0);
    let again: BookingMade = read(studio.books(FLO));
    assert_eq!(again.state, BookingState::Booked);
    studio.bank_changes_its_mind(9_000);
    studio.goes_to("2027-01-09T12:00:00Z");
    studio.bank_changes_its_mind(9_000);
    assert_eq!(studio.paid_back(), 0);
    assert_eq!(studio.passes(), 1);
}

#[test]
fn a_visit_that_is_kept_for_another_day_stays_while_a_bank_has_its_money() {
    let studio = open(None);
    studio.pays_for_any_hour();
    let booking = studio.keeps_and_pays();
    let stripe = &studio.shop.till.stripe;
    stripe.disputes("pi_000", -9_000);
    let _ = studio.shop.reads();
    studio.cancels(&booking);
    assert_eq!(studio.passes(), 1);
    stripe.disputes("pi_000", 9_000);
    let _ = studio.shop.reads();
    assert_eq!((studio.paid_back(), studio.passes()), (0, 1));
    let again: BookingMade = read(studio.books(FLO));
    assert_eq!(again.state, BookingState::Booked);
}

#[test]
fn what_staff_kept_of_a_cancelled_session_stays_theirs() {
    let studio = open(None);
    studio.pays_for_any_hour();
    let booking = studio.keeps_and_pays();
    studio.cancels(&booking);
    let mine: openmind_contract::sales::Orders = read(
        studio
            .shop
            .till
            .asks::<openmind_contract::sales::ListMyOrders>(FLO, ""),
    );
    let order = &mine.items[0];
    let wanted = super::sales::back(order, 0, 5_000);
    studio.act(ANA, &wanted);
    studio.shop.waits(minutes(5));
    studio.bank_changes_its_mind(4_000);
    assert_eq!(studio.paid_back(), 5_000);
}

#[test]
fn a_deposit_that_went_back_at_stripe_leaves_no_visit() {
    for is_taken in [false, true] {
        let studio = open(Some(3_000));
        studio.pays_for_any_hour();
        let booking = studio.keeps_and_pays();
        let stripe = &studio.shop.till.stripe;
        if is_taken {
            stripe.disputes("pi_000", -3_000);
        } else {
            stripe.refunds_by_hand("pi_000");
        }
        let _ = studio.shop.reads();
        studio.cancels(&booking);
        assert_eq!((studio.paid_back(), studio.passes()), (0, 0));
        let again: BookingMade = read(studio.books(FLO));
        assert_eq!(again.state, BookingState::Held);
        studio.shop.till.office.books_agree();
    }
}
