//! Private sessions that are paid before they are booked, whole or with a deposit.

use openmind_contract::appointments::OptionPlan;
use openmind_contract::bookings::{BookingMade, Bookings, CancelBooking, ListMyBookings, Payment};
use openmind_contract::checkout::{CheckCheckout, Checkout, StartCheckout};
use openmind_contract::requests::AcceptOffer;
use openmind_contract::sales::SaleLine;
use openmind_contract::schedule::CancelSession;
use openmind_core::appointment::{Deposit, DepositKept, PaidWhen};
use openmind_core::booking::BookingState;
use openmind_core::id::{Booking, Order};
use openmind_core::order::OrderState;
use openmind_core::payment::{PaymentFailure, PaymentState};
use openmind_ports::ambient::Clock;
use openmind_testkit::stripe::GOOD_CARD;

use super::booking::{EVE, FLO};
use super::cards::buying::{PAID, Shop, minutes, stands};
use super::office::{ANA, wrong};
use super::private::{ELEVEN, FRIDAY, NINE, Private};
use super::products::cents;
use super::second_factor::read;
use super::*;
use crate::jobs::run_due;

const SENT_BACK: (OrderState, PaymentState, Option<PaymentFailure>) = (
    OrderState::Void,
    PaymentState::Failed,
    Some(PaymentFailure::SentBack),
);

/// A studio with an hour for $90 that takes cards.
struct Studio {
    shop: Shop,
    hour: openmind_contract::appointments::BookAppointment,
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
        assert!(run_due(&till.office.studio.store, &ask).is_ok());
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
    assert_eq!(studio.keeps(), booking);
    let begun = studio.starts(&booking);
    assert_eq!(begun.order.total, cents(3_000));
    let paid = studio.pays(&begun.order.order_id);
    assert_eq!(stands(&paid), PAID);
    assert_eq!(paid.place.unwrap().state, BookingState::Booked);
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
        code: Some("SPRING".to_owned()),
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
