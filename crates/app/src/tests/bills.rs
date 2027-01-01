//! Bills for private sessions: who gets one, what it says, and what the books say then.

use std::num::NonZeroU16;

use openmind_contract::appointments::OptionPlan;
use openmind_contract::bookings::{BookingMade, CancelBooking, ForgiveBooking, Payment, UsePass};
use openmind_contract::card_readers::{
    AtReader, CheckReader, PayAtReader, PlaceCardReader, ReaderPlace,
};
use openmind_contract::checkout::{CheckCheckout, Checkout};
use openmind_contract::payment_box::BoxNow;
use openmind_contract::sales::{
    Bills, DeskPayment, DeskTender, LetBillGo, ListMyBills, OrderInfo, PaySale,
};
use openmind_contract::saved_cards::PayMyBill;
use openmind_core::appointment::PaidWhen;
use openmind_core::booking::policy::{BookingPolicy, FeeFor, LateRule, MissedRule};
use openmind_core::id::{Booking, Order};
use openmind_core::order::OrderState;
use openmind_ports::messages::OutgoingMessage;
use openmind_testkit::stripe::GOOD_CARD;

use super::booking::{EVE, FLO, GUS};
use super::cards::boxed::{Frame, at_box, on_page};
use super::cards::buying::{Shop, minutes};
use super::office::{ANA, CY, Office, on_website};
use super::private::{NINE, Private};
use super::products::cents;
use super::schedule::pairs;
use super::second_factor::read;
use super::telling::{give_addresses, mail_at};
use super::*;

/// A day after the session, in the morning of New York.
pub const NEXT_DAY: &str = "2027-01-09T16:00:00Z";
pub const LATER: &str = "2027-01-09T18:00:00Z";

pub struct Room {
    pub private: Private,
    pub booking: Id<Booking>,
}

fn after() -> OptionTerms {
    (PaidWhen::After, None)
}

type OptionTerms = (PaidWhen, Option<NonZeroU16>);

impl Room {
    /// Someone without a pass had an hour at nine on Friday. It costs $90.
    fn after_a_session(person: u8, terms: OptionTerms) -> Self {
        let room = Self::booked(person, terms);
        room.comes_to(NEXT_DAY);
        room
    }

    pub fn booked(person: u8, (paid, pay_days): OptionTerms) -> Self {
        let private = Private::open();
        give_addresses(&private.desk.classes.office);
        let plan = OptionPlan {
            paid,
            pay_days,
            ..private.plan.clone()
        };
        assert!(private.change(plan).is_ok());
        let made: BookingMade = read(private.book(person, NINE));
        Self::of(private, made)
    }

    pub fn of(private: Private, made: BookingMade) -> Self {
        let booking = made.booking_id;
        let _ = mail_at(&private.desk.classes.office, "2027-01-05T15:00:00Z");
        Self { private, booking }
    }

    pub fn office(&self) -> &Office {
        &self.private.desk.classes.office
    }

    /// Emails that came by then. The jobs run twice, because one waits for what another did.
    pub fn comes_to(&self, now: &str) -> Vec<OutgoingMessage> {
        let mut mail = Vec::new();
        for _ in 0..2 {
            self.office().studio.script("UPDATE jobs SET next_at = 0;");
            mail.extend(mail_at(self.office(), now));
        }
        mail
    }

    pub fn bills(&self, person: u8) -> Vec<OrderInfo> {
        {
            let bills: Bills = read(self.office().ask::<ListMyBills>(person, pairs("")));
            bills.items.into_iter().map(|bill| bill.order).collect()
        }
    }

    pub fn payment(&self, person: u8) -> Payment {
        let bookings = self.private.desk.bookings(person);
        let all = bookings.coming.into_iter().chain(bookings.past);
        let mut all = all.filter(|one| one.booking_id == self.booking);
        all.next().unwrap().payment
    }

    /// What is owed, what is still to be given, and what is earned.
    pub fn books(&self) -> [i64; 3] {
        ["receivable", "deferred_revenue", "revenue_classes"]
            .map(|account| self.office().studio.holds(account))
    }
}

#[test]
fn whoever_has_not_paid_a_day_later_gets_a_bill() {
    let room = Room::booked(FLO, after());
    assert_eq!(room.payment(FLO), Payment::Open);
    let mail = room.comes_to(NEXT_DAY);
    let mail: Vec<_> = mail
        .iter()
        .filter(|one| one.subject.contains("bill"))
        .collect();
    assert_eq!(mail.len(), 1);
    assert_eq!(mail[0].to.as_str(), "flo@example.com");
    assert_eq!(mail[0].subject, "Harbour Yoga: Your bill, $90.00");
    let lines = [
        "Hi Flo,\n\nYour bill\n",
        "Number 1, Friday, January 8, 2027\n\nOne hour: $90.00\n\nTotal: $90.00\n\n",
        "Please pay by Saturday, January 9, 2027. You can pay at the studio.\n\n\
         Your account: https://studio.example/account\n",
    ];
    for line in lines {
        assert!(mail[0].text.contains(line), "{}", mail[0].text);
    }
    assert_eq!(room.payment(FLO), Payment::Bill);
    assert_eq!(room.books(), [9_000, 0, -9_000]);
    room.office().books_agree();
    assert_eq!(room.bills(EVE), []);
}

#[test]
fn a_bill_is_paid_at_the_desk_and_then_reminds_nobody() {
    let room = Room::after_a_session(FLO, after());
    let bill = room.bills(FLO).remove(0);
    let starts_at = Some(NINE.parse().unwrap());
    assert_eq!((bill.session_at, bill.at_desk), (starts_at, false));
    let paid = PaySale {
        order_id: bill.order_id,
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: bill.total,
        }],
    };
    assert!(room.office().act(ANA, &paid).is_ok());
    assert_eq!(room.books(), [0, 0, -9_000]);
    assert_eq!(
        (room.payment(FLO), room.bills(FLO)),
        (Payment::Order, vec![])
    );
    let mut mail = room.comes_to("2027-01-10T16:00:00Z");
    mail.extend(room.comes_to("2027-01-20T16:00:00Z"));
    let subjects: Vec<_> = mail.iter().map(|one| one.subject.as_str()).collect();
    assert_eq!(subjects, ["Harbour Yoga: Your receipt, number 1"]);
}

#[test]
fn an_invoice_leaves_days_to_pay_and_two_reminders_come_after_them() {
    let room = Room::after_a_session(FLO, (PaidWhen::Invoice, NonZeroU16::new(14)));
    let last_day = room.bills(FLO)[0].pay_by.unwrap();
    assert_eq!(last_day.to_string(), "2027-01-23");
    let counts = [
        "2027-01-23",
        "2027-01-24",
        "2027-01-30",
        "2027-01-31",
        "2027-02-20",
    ];
    let counts = counts.map(|day| room.comes_to(&format!("{day}T16:00:00Z")).len());
    assert_eq!(counts, [0, 1, 0, 1, 0]);
}

#[test]
fn a_bill_that_is_let_go_is_no_income() {
    let room = Room::after_a_session(FLO, after());
    let order_id = room.bills(FLO).remove(0).order_id;
    let go = LetBillGo { order_id };
    let refused = room.office().act(CY, &go);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(room.office().act(ANA, &go).is_ok());
    assert_eq!(room.books(), [0, 0, 0]);
    room.office().books_agree();
    assert_eq!(
        (room.payment(FLO), room.bills(FLO)),
        (Payment::NotNeeded, vec![])
    );
    let again = room.office().act(ANA, &go);
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
    assert_eq!(room.comes_to("2027-02-20T16:00:00Z"), []);
}

#[test]
fn a_pass_that_comes_later_can_pay_instead() {
    let room = Room::after_a_session(FLO, after());
    room.private.desk.give_pass(FLO, 10);
    let used = UsePass {
        studio_id: id(1),
        booking_id: room.booking.clone(),
        pass_id: None,
    };
    assert!(room.office().act(ANA, &used).is_ok());
    assert_eq!(
        (room.payment(FLO), room.bills(FLO)),
        (Payment::Pass, vec![])
    );
    let [owed, _, earned] = room.books();
    assert_eq!((owed, earned), (0, -1_000));
}

#[test]
fn a_late_cancel_costs_the_session_unless_the_desk_lets_it_pass() {
    for forgiven in [false, true] {
        let mut room = Room::booked(FLO, after());
        // An hour before.
        room.private.desk.classes.office.now = "2027-01-08T13:00:00Z".parse().unwrap();
        let booking_id = room.booking.clone();
        assert!(
            room.office()
                .act(FLO, &CancelBooking { booking_id })
                .is_ok()
        );
        assert_eq!(room.books(), [9_000, 0, -9_000]);
        let forgive = ForgiveBooking {
            studio_id: id(1),
            booking_id: room.booking.clone(),
        };
        if forgiven {
            assert!(room.office().act(ANA, &forgive).is_ok());
            assert_eq!(room.books(), [0, 0, 0]);
        }
        let mail = room.comes_to(LATER);
        let bills = mail.iter().filter(|one| one.subject.contains("Your bill"));
        assert_eq!(bills.count(), usize::from(!forgiven));
        assert_eq!(room.bills(FLO).len(), usize::from(!forgiven));
    }
}

#[test]
fn who_pays_for_a_child_gets_the_bill() {
    let room = Room::booked(GUS, after());
    let mail = room.comes_to(NEXT_DAY);
    let bill = mail.iter().find(|one| one.subject.contains("Your bill"));
    let bill = bill.unwrap();
    assert_eq!(bill.to.as_str(), "eve@example.com");
    assert!(
        bill.text.contains("Your bill\nFor Gus Hill\n"),
        "{}",
        bill.text
    );
    assert_eq!((room.bills(EVE).len(), room.bills(GUS).len()), (1, 0));
}

#[test]
fn nobody_is_billed_for_a_missed_session_that_costs_nothing() {
    let room = Room::booked(FLO, after());
    let rules = BookingPolicy {
        no_show: MissedRule::GiveBack,
        ..BookingPolicy::default()
    };
    assert!(room.private.desk.rules(rules).is_ok());
    room.comes_to(NEXT_DAY);
    assert_eq!((room.bills(FLO), room.books()), (vec![], [0, 0, 0]));
}

#[test]
fn nobody_is_billed_for_a_session_without_a_price() {
    let room = Room::booked(FLO, after());
    let free = "UPDATE prices SET amount_cents = 0;";
    room.office().studio.script(free);
    room.comes_to(NEXT_DAY);
    assert_eq!((room.bills(FLO), room.books()), (vec![], [0, 0, 0]));
}

#[test]
fn a_bill_can_be_paid_by_card() {
    let room = Room::booked(FLO, after());
    room.comes_to(NEXT_DAY);
    let order_id = room.bills(FLO).remove(0).order_id;
    let mut office = room.private.desk.classes.office;
    office.now = LATER.parse().unwrap();
    let shop = Shop::of(office, id(2));
    let pay = PayMyBill {
        order_id: order_id.clone(),
    };
    assert_eq!(code(shop.till.act(EVE, &pay)), Some(ProblemCode::NotFound));
    assert!(shop.till.act(FLO, &pay).is_ok());
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let paid: Checkout = read(shop.till.act(FLO, &CheckCheckout { order_id }));
    assert_eq!(paid.order.state, OrderState::Paid);
    let studio = &shop.till.office.studio;
    let owed = ["receivable", "revenue_classes"].map(|account| studio.holds(account));
    assert_eq!((owed, paid.order.total), ([0, -9_000], cents(9_000)));
    let passes = "SELECT count(*) AS n FROM entitlements";
    assert_eq!(studio.count(passes), 1);
}

/// Whoever paid on our pages can see it there.
#[test]
fn the_receipt_of_what_was_paid_by_card_leads_to_it() {
    let room = Room::booked(FLO, after());
    room.comes_to(NEXT_DAY);
    let order_id = room.bills(FLO).remove(0).order_id;
    let mut office = room.private.desk.classes.office;
    office.now = LATER.parse().unwrap();
    let shop = Shop::of(office, id(2));
    let page = format!("\nThis purchase: https://studio.example/pay/{order_id}\n");
    let pay = PayMyBill {
        order_id: order_id.clone(),
    };
    assert!(shop.till.act(FLO, &pay).is_ok());
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    assert!(shop.till.act(FLO, &CheckCheckout { order_id }).is_ok());
    shop.till.works();
    let mail = shop.till.mail.sent.borrow();
    let receipt = mail.iter().find(|one| one.text.contains("Your receipt"));
    let text = &receipt.unwrap().text;
    assert!(text.contains(&page), "{text}");
}

#[test]
fn a_bill_for_a_session_is_paid_in_the_box_and_keeps_no_card() {
    let room = Room::booked(FLO, after());
    room.comes_to(NEXT_DAY);
    let order_id = room.bills(FLO).remove(0).order_id;
    let mut office = room.private.desk.classes.office;
    office.now = LATER.parse().unwrap();
    office.lists_the_website();
    let shop = Shop::of(office, id(2));
    let (actor, page) = on_website(FLO);
    let pay = PayMyBill {
        order_id: order_id.clone(),
    };
    let begun: Checkout = read(on_page(&shop, (&actor, &page), &pay));
    let frame = Frame {
        at_box: at_box(&begun),
        order: order_id.clone(),
        shop,
    };
    let shown = frame.shows();
    assert!(shown.is_bill && !shown.keeps_card);
    assert_eq!((shown.now, shown.repeats), (BoxNow::Ready, None));
    assert!(frame.pays_with("ctoken_good", None).is_ok());
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Paid);
    assert_eq!(frame.shop.till.stripe.cards(), 0);
    let check = CheckCheckout { order_id };
    let paid: Checkout = read(frame.shop.till.act(FLO, &check));
    assert_eq!(paid.order.state, OrderState::Paid);
}

/// A bill whose card the reader on the counter asks for.
struct AtCounter {
    shop: Shop,
    reader: String,
    order_id: Id<Order>,
}

impl AtCounter {
    fn asks() -> Self {
        let room = Room::booked(FLO, after());
        room.comes_to(NEXT_DAY);
        let order_id = room.bills(FLO).remove(0).order_id;
        let mut office = room.private.desk.classes.office;
        office.now = LATER.parse().unwrap();
        let shop = Shop::of(office, id(2));
        let reader = shop.till.stripe.sets_up_reader("Front desk");
        let place = PlaceCardReader {
            merchant_id: id(1),
            known_as: reader.clone(),
            studio_id: id(1),
        };
        let placed: ReaderPlace = read(shop.till.act(ANA, &place));
        let send = PayAtReader {
            order_id: order_id.clone(),
            reader_id: placed.reader_id,
        };
        assert!(shop.till.act(ANA, &send).is_ok());
        shop.till.works();
        assert!(shop.till.stripe.on_reader(&reader).is_some());
        Self {
            shop,
            reader,
            order_id,
        }
    }
}

#[test]
fn a_bill_can_be_paid_at_the_reader_on_the_counter() {
    let AtCounter {
        shop,
        reader,
        order_id,
    } = AtCounter::asks();
    // Meanwhile the client does not pay it a second time on their phone.
    let pay = PayMyBill {
        order_id: order_id.clone(),
    };
    let twice = shop.till.act(FLO, &pay);
    assert_eq!(code(twice), Some(ProblemCode::WrongMoment));
    assert!(shop.till.stripe.taps(&reader, GOOD_CARD));
    let paid: AtReader = read(shop.till.act(ANA, &CheckReader { order_id }));
    assert_eq!(paid.order.state, OrderState::Paid);
    assert_eq!(shop.till.office.studio.holds("receivable"), 0);
    assert_eq!(shop.till.stripe.cards(), 0);
}

#[test]
fn a_bill_that_is_let_go_is_taken_off_the_reader() {
    let AtCounter {
        shop,
        reader,
        order_id,
    } = AtCounter::asks();
    assert!(shop.till.act(ANA, &LetBillGo { order_id }).is_ok());
    shop.till.works();
    assert_eq!(shop.till.stripe.on_reader(&reader), None);
    assert_eq!(shop.till.stripe.open(), 0);
    assert_eq!(shop.till.office.studio.holds("receivable"), 0);
}

#[test]
fn an_invoice_needs_its_days_and_nothing_else_has_them() {
    let private = Private::open();
    let days = NonZeroU16::new(14);
    let wrong = [
        (PaidWhen::Invoice, None),
        (PaidWhen::Invoice, NonZeroU16::new(91)),
        (PaidWhen::After, days),
    ];
    for (paid, pay_days) in wrong {
        let plan = OptionPlan {
            paid,
            pay_days,
            ..private.plan.clone()
        };
        let fields = super::office::wrong(private.change(plan));
        assert_eq!(fields[0].0, "option.pay_days");
    }
}

impl Room {
    pub fn script(&self, script: &'static str) {
        self.office().studio.script(script);
    }

    pub fn rules(&self, late_cancel: LateRule) {
        let rules = BookingPolicy {
            late_cancel,
            ..BookingPolicy::default()
        };
        assert!(self.private.desk.rules(rules).is_ok());
    }

    /// An hour before it begins.
    pub fn cancels_late(&mut self) {
        self.private.desk.classes.office.now = "2027-01-08T13:00:00Z".parse().unwrap();
        let booking_id = self.booking.clone();
        let cancelled = self.office().act(FLO, &CancelBooking { booking_id });
        assert!(cancelled.is_ok());
    }
}

#[test]
fn a_late_cancel_that_costs_nothing_is_not_billed() {
    let mut room = Room::booked(FLO, after());
    room.rules(LateRule::GiveBack);
    room.cancels_late();
    room.comes_to(LATER);
    assert_eq!((room.bills(FLO), room.books()), (vec![], [0, 0, 0]));
}

#[test]
fn who_books_the_same_time_again_owes_it_once() {
    let mut room = Room::booked(FLO, after());
    room.script(
        "INSERT INTO product_coverage (product_id, line, service_id)
         SELECT product_id, 1, service_id FROM appointment_options;",
    );
    room.cancels_late();
    assert_eq!(room.bills(FLO).len(), 1);
    let made: BookingMade = read(room.office().act(ANA, &room.private.for_client(FLO, NINE)));
    room.booking = made.booking_id;
    assert_eq!(
        (room.payment(FLO), room.bills(FLO)),
        (Payment::Open, vec![])
    );
    assert_eq!(room.books(), [0, 0, 0]);
    room.comes_to(NEXT_DAY);
    assert_eq!(
        (room.payment(FLO), room.bills(FLO).len()),
        (Payment::Bill, 1)
    );
    assert_eq!(room.books(), [9_000, 0, -9_000]);
}

#[test]
fn a_pass_that_came_before_the_bill_is_used_instead_of_it() {
    let room = Room::booked(FLO, after());
    room.private.desk.give_pass(FLO, 10);
    room.comes_to(NEXT_DAY);
    assert_eq!(
        (room.payment(FLO), room.bills(FLO)),
        (Payment::Pass, vec![])
    );
    assert_eq!(room.private.desk.left(FLO), Some(9));
}

#[test]
fn who_came_and_need_not_pay_has_nothing_open() {
    let room = Room::booked(FLO, after());
    room.script("UPDATE bookings SET state = 'attended', checked_in_at = 0;");
    room.comes_to(NEXT_DAY);
    let order_id = room.bills(FLO).remove(0).order_id;
    assert!(room.office().act(ANA, &LetBillGo { order_id }).is_ok());
    assert_eq!(room.payment(FLO), Payment::NotNeeded);
}

#[test]
fn a_pause_of_the_studio_loses_no_bill() {
    let room = Room::booked(FLO, after());
    room.script("UPDATE merchants SET state = 'paused';");
    assert_eq!(room.comes_to(NEXT_DAY), []);
    assert_eq!(
        (room.payment(FLO), room.books()),
        (Payment::Bill, [9_000, 0, -9_000])
    );
}

#[test]
fn a_price_that_came_after_the_booking_is_better_than_none() {
    let room = Room::booked(FLO, after());
    room.script("UPDATE prices SET from_at = 1799300000, amount_cents = 7000;");
    room.comes_to(NEXT_DAY);
    assert_eq!(room.bills(FLO)[0].total, cents(7_000));
}

#[test]
fn an_instructor_has_a_price_of_their_own_and_its_tax_is_no_income() {
    let room = Room::booked(FLO, after());
    room.script(
        "UPDATE merchants SET tax_mode = 'exclusive';
         INSERT INTO tax_rates (tax_rate_id, merchant_id, name, rate_millionths, from_on)
         VALUES ('tax_00000000010000000000000000', 'mer_00000000010000000000000000', 'Sales',
           100000, '2026-01-01');
         INSERT INTO products SELECT 'prd_00000000090000000000000000', merchant_id, kind, copy_json,
           terms_json, 'none', NULL, 'tax_00000000010000000000000000', 1, 1, NULL
         FROM products WHERE product_id = 'prd_00000000020000000000000000';
         INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
         VALUES ('prc_00000000090000000000000000', 'prd_00000000090000000000000000', 12000,
           'everyone', 0);
         UPDATE appointment_staff SET own_product_id = 'prd_00000000090000000000000000';",
    );
    room.comes_to(NEXT_DAY);
    assert_eq!(room.bills(FLO)[0].total, cents(13_200));
    assert_eq!(room.books(), [13_200, 0, -12_000]);
}

#[test]
fn a_guardian_who_is_gone_or_may_not_pay_gets_no_bill() {
    let room = Room::booked(GUS, after());
    room.script("UPDATE guardianships SET can_pay = 0;");
    let mail = room.comes_to(NEXT_DAY);
    assert_eq!((room.bills(EVE).len(), room.bills(GUS).len()), (0, 1));
    let bill = mail.iter().find(|one| one.subject.contains("Your bill"));
    assert!(bill.unwrap().text.contains("You can pay at the studio."));
}

#[test]
fn a_paid_bill_that_is_forgiven_leaves_the_visit_for_another_day() {
    let mut room = Room::booked(FLO, after());
    room.cancels_late();
    let bill = room.bills(FLO).remove(0);
    let paid = PaySale {
        order_id: bill.order_id.clone(),
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: bill.total,
        }],
    };
    assert!(room.office().act(ANA, &paid).is_ok());
    let forgive = ForgiveBooking {
        studio_id: id(1),
        booking_id: room.booking.clone(),
    };
    assert!(room.office().act(ANA, &forgive).is_ok());
    assert_eq!(room.private.desk.left(FLO), Some(1));
    assert_eq!(room.books(), [0, -9_000, 0]);
}

#[test]
fn a_bill_that_is_let_go_closes_the_form_for_the_card() {
    let room = Room::booked(FLO, after());
    room.comes_to(NEXT_DAY);
    let order_id = room.bills(FLO).remove(0).order_id;
    let mut office = room.private.desk.classes.office;
    office.now = LATER.parse().unwrap();
    let shop = Shop::of(office, id(2));
    let pay = PayMyBill {
        order_id: order_id.clone(),
    };
    assert!(shop.till.act(FLO, &pay).is_ok());
    shop.till.works();
    assert!(shop.till.act(ANA, &LetBillGo { order_id }).is_ok());
    shop.waits(minutes(2));
    assert!(!shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let studio = &shop.till.office.studio;
    let books = ["receivable", "revenue_classes"].map(|account| studio.holds(account));
    assert_eq!(books, [0, 0]);
}

#[test]
fn a_private_session_that_was_missed_costs_the_fee_and_no_more() {
    let room = Room::booked(GUS, after());
    let rules = BookingPolicy {
        no_show: MissedRule::Fee,
        no_show_fee: cents(2_500),
        fee_for: FeeFor::Everyone,
        ..BookingPolicy::default()
    };
    assert!(room.private.desk.rules(rules).is_ok());
    room.comes_to(NEXT_DAY);
    let bills = room.bills(EVE);
    let owed: Vec<_> = bills.iter().map(|bill| bill.total.get()).collect();
    assert_eq!((owed, room.bills(GUS).len()), (vec![2_500], 0));
    assert_eq!(room.books(), [2_500, 0, 0]);
}

#[test]
fn a_private_session_without_a_pass_is_billed_whole_where_fees_are_for_passes_without_a_limit() {
    let room = Room::booked(FLO, after());
    let rules = BookingPolicy {
        no_show: MissedRule::Fee,
        no_show_fee: cents(2_500),
        ..BookingPolicy::default()
    };
    assert!(room.private.desk.rules(rules).is_ok());
    room.comes_to(NEXT_DAY);
    let bills = room.bills(FLO);
    let owed: Vec<_> = bills.iter().map(|bill| bill.total.get()).collect();
    assert_eq!(owed, [9_000]);
}
