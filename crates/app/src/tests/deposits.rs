//! Deposits for private sessions: what is owed when, and what goes back.

use openmind_contract::appointments::{MoveAppointmentForClient, OptionPlan};
use openmind_contract::bookings::{
    BookingMade, CancelBooking, CheckIn, ForgiveBooking, MarkNoShow, Payment, UndoCheckIn, UsePass,
};
use openmind_contract::reports::{GetSalesReport, SalesReport};
use openmind_contract::sales::{
    DeskPayment, DeskTender, GetOrder, LetBillGo, OrderInfo, PaySale, RefundOrder,
};
use openmind_core::appointment::{Deposit, DepositKept, PaidWhen};
use openmind_core::booking::policy::{BookingPolicy, FeeFor, LateRule};
use openmind_core::order::{AfterRefund, BackTo};

use super::bills::{LATER, NEXT_DAY, Room};
use super::booking::FLO;
use super::cards::buying::{Shop, minutes};
use super::office::ANA;
use super::private::{ELEVEN, NINE, Private};
use super::products::cents;
use super::schedule::pairs;
use super::second_factor::read;
use super::telling::give_addresses;
use super::*;

/// While the session is on.
const DURING: &str = "2027-01-08T14:30:00Z";

fn plan(private: &Private, amount: i64, kept: DepositKept) -> OptionPlan {
    OptionPlan {
        paid: PaidWhen::Deposit,
        deposit: Some(Deposit {
            amount: cents(amount),
            kept,
        }),
        ..private.plan.clone()
    }
}

/// The desk booked an hour for $90 for Flo, who has no pass. The deposit is $30.
pub fn booked(kept: DepositKept) -> Room {
    booked_for(3_000, kept)
}

/// The same, with a deposit of this many cents.
pub fn booked_for(amount: i64, kept: DepositKept) -> Room {
    let private = Private::open();
    give_addresses(&private.desk.classes.office);
    assert!(private.change(plan(&private, amount, kept)).is_ok());
    let made: BookingMade = read(private.desk.act(ANA, &private.for_client(FLO, NINE)));
    Room::of(private, made)
}

impl Room {
    fn act<C: Command>(&self, command: &C) {
        assert_eq!(code(self.office().act(ANA, command)), None);
    }

    pub fn at(&mut self, now: &str) {
        self.private.desk.classes.office.now = now.parse().unwrap();
    }

    /// Pays the one bill there is, in cash.
    pub fn pays(&self) {
        let mut bills = self.bills(FLO);
        assert_eq!(bills.len(), 1);
        let bill = bills.remove(0);
        self.act(&PaySale {
            order_id: bill.order_id,
            payments: vec![DeskPayment {
                with: DeskTender::Cash,
                amount: bill.total,
            }],
        });
    }

    fn comes(&mut self) {
        self.at(DURING);
        self.act(&CheckIn {
            studio_id: id(1),
            booking_id: self.booking.clone(),
        });
    }

    fn is_missing(&self) {
        self.act(&MarkNoShow {
            studio_id: id(1),
            booking_id: self.booking.clone(),
        });
    }

    fn was_not_there(&self) {
        self.act(&UndoCheckIn {
            studio_id: id(1),
            booking_id: self.booking.clone(),
        });
    }

    pub fn owes(&self) -> Vec<i64> {
        let bills = self.bills(FLO);
        bills.iter().map(|bill| bill.total.get()).collect()
    }

    fn credit(&self) -> i64 {
        self.office().studio.holds("client_credit")
    }
}

#[test]
fn a_deposit_is_owed_from_the_booking_on_and_the_rest_once_they_came() {
    let mut room = booked(DepositKept::LateOrNoShow);
    assert_eq!(
        (room.owes(), room.payment(FLO)),
        (vec![3_000], Payment::Bill)
    );
    room.pays();
    assert_eq!((room.owes(), room.payment(FLO)), (vec![], Payment::Deposit));
    assert_eq!(room.books(), [0, -3_000, 0]);
    room.comes();
    assert_eq!(
        (room.owes(), room.payment(FLO)),
        (vec![6_000], Payment::Bill)
    );
    room.pays();
    assert_eq!(room.payment(FLO), Payment::Order);
    room.comes_to(NEXT_DAY);
    assert_eq!((room.owes(), room.books()), (vec![], [0, 0, -9_000]));
    room.office().books_agree();
    // The report says of it what the books say, though only the deposit gave a pass.
    room.at(NEXT_DAY);
    let days = pairs("from=2027-01-01&until=2027-01-09");
    let report: SalesReport = read(room.office().ask::<GetSalesReport>(ANA, days));
    assert_eq!(report.total.sold, cents(9_000));
    assert_eq!(report.total.visits_worth, cents(9_000));
    let by: Vec<_> = report.by_instructor.iter().map(|line| line.worth).collect();
    assert_eq!(by, [cents(9_000)]);
}

#[test]
fn an_email_asks_for_the_deposit_and_another_for_the_rest() {
    let private = Private::open();
    give_addresses(&private.desk.classes.office);
    assert!(
        private
            .change(plan(&private, 3_000, DepositKept::Never))
            .is_ok()
    );
    let made: BookingMade = read(private.desk.act(ANA, &private.for_client(FLO, NINE)));
    let booking = made.booking_id;
    let mut room = Room { private, booking };
    let subjects = |mail: Vec<openmind_ports::messages::OutgoingMessage>| -> Vec<String> {
        let subjects = mail.into_iter().map(|one| one.subject);
        subjects.filter(|one| one.contains("Your")).collect()
    };
    let asked = subjects(room.comes_to("2027-01-05T15:00:00Z"));
    assert_eq!(asked, ["Harbour Yoga: Your deposit, $30.00"]);
    room.pays();
    room.comes();
    assert_eq!(subjects(room.comes_to("2027-01-08T20:00:00Z")).len(), 1);
    let rest = subjects(room.comes_to(LATER));
    assert_eq!(rest, ["Harbour Yoga: Your bill, $60.00"]);
}

#[test]
fn a_deposit_nobody_paid_becomes_one_bill_for_all_of_it() {
    let mut room = booked(DepositKept::LateOrNoShow);
    room.comes();
    assert_eq!(
        (room.owes(), room.payment(FLO)),
        (vec![9_000], Payment::Bill)
    );
    room.comes_to(NEXT_DAY);
    assert_eq!(room.books(), [9_000, 0, -9_000]);
}

#[test]
fn who_was_not_there_after_all_owes_no_rest() {
    let mut room = booked(DepositKept::LateOrNoShow);
    room.pays();
    room.comes();
    let undo = UndoCheckIn {
        studio_id: id(1),
        booking_id: room.booking.clone(),
    };
    room.act(&undo);
    assert_eq!((room.owes(), room.books()), (vec![], [0, -3_000, 0]));
    room.comes();
    assert_eq!(room.owes(), [6_000]);
    room.act(&undo);
    room.act(&MarkNoShow {
        studio_id: id(1),
        booking_id: room.booking.clone(),
    });
    room.comes_to(NEXT_DAY);
    assert_eq!((room.owes(), room.books()), (vec![], [0, 0, -3_000]));
    assert_eq!(room.payment(FLO), Payment::Order);
}

#[test]
fn who_cancels_in_time_gets_the_deposit_back() {
    for is_paid in [false, true] {
        let room = booked(DepositKept::LateOrNoShow);
        if is_paid {
            room.pays();
        }
        let booking_id = room.booking.clone();
        assert!(
            room.office()
                .act(FLO, &CancelBooking { booking_id })
                .is_ok()
        );
        assert_eq!((room.owes(), room.books()), (vec![], [0, 0, 0]));
        assert_eq!(room.credit(), if is_paid { -3_000 } else { 0 });
        room.office().books_agree();
    }
}

#[test]
fn a_late_cancel_costs_the_deposit_only_if_the_session_says_so() {
    for (kept, earned, credit) in [
        (DepositKept::LateOrNoShow, -3_000, 0),
        (DepositKept::Never, 0, -3_000),
    ] {
        let mut room = booked(kept);
        room.pays();
        room.cancels_late();
        assert_eq!((room.owes(), room.books()), (vec![], [0, 0, earned]));
        assert_eq!(room.credit(), credit);
        room.comes_to(LATER);
        assert_eq!((room.owes(), room.books()), (vec![], [0, 0, earned]));
    }
}

#[test]
fn a_deposit_that_was_kept_goes_back_when_the_desk_lets_it_pass() {
    let mut room = booked(DepositKept::LateOrNoShow);
    room.pays();
    room.cancels_late();
    room.act(&ForgiveBooking {
        studio_id: id(1),
        booking_id: room.booking.clone(),
    });
    assert_eq!((room.books(), room.credit()), ([0, 0, 0], -3_000));
}

#[test]
fn who_books_the_same_time_again_pays_one_deposit() {
    let mut room = booked(DepositKept::LateOrNoShow);
    room.script(
        "INSERT INTO product_coverage (product_id, line, service_id)
         SELECT product_id, 1, service_id FROM appointment_options;",
    );
    room.pays();
    room.cancels_late();
    let again = room.private.for_client(FLO, NINE);
    let made: BookingMade = read(room.office().act(ANA, &again));
    room.booking = made.booking_id;
    assert_eq!((room.owes(), room.credit()), (vec![3_000], -3_000));
}

#[test]
fn a_pass_can_pay_instead_of_deposit_and_rest() {
    let mut room = booked(DepositKept::LateOrNoShow);
    room.pays();
    room.comes();
    room.private.desk.give_pass(FLO, 10);
    room.act(&UsePass {
        studio_id: id(1),
        booking_id: room.booking.clone(),
        pass_id: None,
    });
    assert_eq!((room.owes(), room.payment(FLO)), (vec![], Payment::Pass));
    assert_eq!(room.credit(), -3_000);
    room.comes_to(NEXT_DAY);
    let [owed, _, earned] = room.books();
    assert_eq!((owed, earned), (0, -1_000));
}

#[test]
fn who_has_a_pass_owes_no_deposit() {
    let private = Private::open();
    assert!(
        private
            .change(plan(&private, 3_000, DepositKept::Never))
            .is_ok()
    );
    private.desk.give_pass(FLO, 10);
    let made: BookingMade = read(private.book(FLO, NINE));
    let room = Room::of(private, made);
    assert_eq!((room.owes(), room.payment(FLO)), (vec![], Payment::Pass));
}

#[test]
fn a_deposit_above_the_price_is_all_of_it() {
    let private = Private::open();
    assert!(
        private
            .change(plan(&private, 20_000, DepositKept::Never))
            .is_ok()
    );
    let made: BookingMade = read(private.desk.act(ANA, &private.for_client(FLO, NINE)));
    let mut room = Room::of(private, made);
    assert_eq!(room.owes(), [9_000]);
    room.pays();
    room.comes();
    room.comes_to(NEXT_DAY);
    assert_eq!((room.owes(), room.books()), (vec![], [0, 0, -9_000]));
}

#[test]
fn a_deposit_that_the_studio_lets_go_stays_gone() {
    let mut room = booked(DepositKept::LateOrNoShow);
    let order_id = room.bills(FLO).remove(0).order_id;
    room.act(&LetBillGo { order_id });
    room.comes();
    room.comes_to(NEXT_DAY);
    assert_eq!((room.owes(), room.books()), (vec![], [0, 0, 0]));
}

#[test]
fn a_deposit_paid_by_card_goes_back_to_the_card() {
    let room = booked(DepositKept::LateOrNoShow);
    let order_id = room.bills(FLO).remove(0).order_id;
    let booking_id = room.booking.clone();
    let shop = Shop::of(room.private.desk.classes.office, id(2));
    let pay = openmind_contract::saved_cards::PayMyBill {
        order_id: order_id.clone(),
    };
    assert!(shop.till.act(FLO, &pay).is_ok());
    shop.till.works();
    let good = openmind_testkit::stripe::GOOD_CARD;
    assert!(shop.till.stripe.fills_in("pi_000", good));
    let check = openmind_contract::checkout::CheckCheckout { order_id };
    assert!(shop.till.act(FLO, &check).is_ok());
    let studio = &shop.till.office.studio;
    let held =
        || ["provider_clearing", "client_credit", "deferred_revenue"].map(|one| studio.holds(one));
    assert_eq!(held(), [3_000, 0, -3_000]);
    assert!(shop.till.act(FLO, &CancelBooking { booking_id }).is_ok());
    shop.waits(minutes(2));
    assert_eq!(held(), [0, 0, 0]);
    let states = "SELECT count(*) AS n FROM refunds WHERE state = 'succeeded'";
    assert_eq!(studio.count(states), 1);
}

#[test]
fn a_deposit_needs_its_amount_and_nothing_else_has_one() {
    let private = Private::open();
    let good = plan(&private, 3_000, DepositKept::Never);
    let wrong = [
        OptionPlan {
            deposit: None,
            ..good.clone()
        },
        plan(&private, 0, DepositKept::Never),
        OptionPlan {
            paid: PaidWhen::After,
            ..good
        },
    ];
    for plan in wrong {
        let fields = super::office::wrong(private.change(plan));
        assert_eq!(fields[0].0, "option.deposit");
    }
}

#[test]
fn who_was_missing_pays_no_more_than_the_deposit() {
    for (kept, is_paid, earned) in [
        (DepositKept::Never, true, 0),
        (DepositKept::Never, false, 0),
        (DepositKept::LateOrNoShow, true, -3_000),
    ] {
        let mut room = booked(kept);
        if is_paid {
            room.pays();
        }
        room.at(DURING);
        room.is_missing();
        room.comes_to(NEXT_DAY);
        assert_eq!((room.owes(), room.books()), (vec![], [0, 0, earned]));
    }
}

#[test]
fn undoing_a_check_in_asks_for_the_deposit_again() {
    let mut room = booked(DepositKept::LateOrNoShow);
    room.comes();
    assert_eq!(room.owes(), [9_000]);
    room.was_not_there();
    assert_eq!(
        (room.owes(), room.books()),
        (vec![3_000], [3_000, -3_000, 0])
    );
    room.comes();
    assert_eq!(room.owes(), [9_000]);
}

#[test]
fn who_was_missing_and_came_after_all_pays_all_of_it() {
    for is_paid in [false, true] {
        let mut room = booked(DepositKept::Never);
        if is_paid {
            room.pays();
        }
        room.at(DURING);
        room.is_missing();
        assert_eq!(room.owes(), Vec::<i64>::new());
        room.comes();
        room.comes_to(NEXT_DAY);
        assert_eq!(
            (room.owes(), room.books()),
            (vec![9_000], [9_000, 0, -9_000])
        );
    }
}

#[test]
fn a_late_cancel_is_billed_if_nobody_was_asked_for_a_deposit() {
    let mut room = Room::booked(FLO, (PaidWhen::After, None));
    let with_deposit = plan(&room.private, 3_000, DepositKept::Never);
    assert!(room.private.change(with_deposit).is_ok());
    room.cancels_late();
    assert_eq!(room.owes(), [9_000]);
}

#[test]
fn a_session_with_a_deposit_can_be_moved() {
    let room = booked(DepositKept::LateOrNoShow);
    room.pays();
    room.act(&MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: room.booking.clone(),
        starts_at: ELEVEN.parse().unwrap(),
        instructor_id: None,
        version: None,
    });
    assert_eq!(room.payment(FLO), Payment::Deposit);
}

#[test]
fn a_deposit_that_staff_paid_back_leaves_the_rest_to_pay() {
    let mut room = booked(DepositKept::LateOrNoShow);
    let bill = room.bills(FLO).remove(0);
    room.pays();
    let asked = format!("order_id={}", bill.order_id);
    let order: OrderInfo = read(room.office().ask::<GetOrder>(ANA, pairs(&asked)));
    room.act(&RefundOrder {
        order_id: bill.order_id,
        order_line_id: Some(order.lines[0].order_line_id.clone()),
        payment_id: order.payments[0].payment_id.clone(),
        amount: cents(3_000),
        back_to: BackTo::Original,
        after: AfterRefund::Keeps,
        reason: "A gift".into(),
    });
    room.comes();
    assert_eq!(room.owes(), [6_000]);
}

#[test]
fn whoever_loses_a_deposit_pays_no_fee_besides() {
    for (kept, earned) in [(DepositKept::LateOrNoShow, -3_000), (DepositKept::Never, 0)] {
        let mut room = booked(kept);
        let rules = BookingPolicy {
            late_cancel: LateRule::Fee,
            late_fee: cents(2_500),
            fee_for: FeeFor::Everyone,
            ..BookingPolicy::default()
        };
        assert!(room.private.desk.rules(rules).is_ok());
        room.pays();
        room.cancels_late();
        room.comes_to(LATER);
        assert_eq!((room.owes(), room.books()), (vec![], [0, 0, earned]));
    }
}
