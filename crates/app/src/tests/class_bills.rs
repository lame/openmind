//! Bills for classes: someone came, and never paid.

use openmind_contract::bookings::{
    BookForClient, BookingMade, CancelBooking, ChangeClass, CheckIn, ClassChanged, ForgiveBooking,
    MarkNoShow, Payment, UsePass,
};
use openmind_contract::memberships::ListOwed;
use openmind_contract::products::{CoverageLine, CreateProduct};
use openmind_contract::sales::{
    Bills, DeskPayment, DeskTender, LetBillGo, ListClientOrders, ListMyBills, OrderInfo, Orders,
    PaySale, SaleLine, StartSale,
};
use openmind_core::booking::policy::{
    BookingPolicy, FeeFor, LateRule, MissedRule, UnpaidClass, WithoutPass,
};
use openmind_core::id::{Booking, Person, Session, Studio as StudioKind};
use openmind_core::order::Fulfilment;
use openmind_core::product::{Lasts, ProductTerms, StartsOn, Validity};
use openmind_ports::messages::OutgoingMessage;

use super::booking::{Desk, EVE, FLO, GUS};
use super::courses::Course;
use super::office::{ANA, CY};
use super::products::{cents, on_sale};
use super::schedule::pairs;
use super::second_factor::read;
use super::telling::{give_addresses, mail_at};
use super::*;

/// When the class has begun, and a day after its end.
const AT_CLASS: &str = "2027-01-05T23:10:00Z";
const NEXT_DAY: &str = "2027-01-07T16:00:00Z";

/// One visit to any class, for $25.
const ONE_CLASS: &str = r#"INSERT INTO products
             VALUES ('prd_00000000020000000000000000', 'mer_00000000010000000000000000', 'drop_in',
               '{"en":{"name":"One class"}}',
               '{"type":"drop_in","valid":{"starts":"purchase","lasts":{"type":"days","count":30}}}',
               'none', NULL, NULL, 1, 1, NULL);
             INSERT INTO product_coverage (product_id, line)
             VALUES ('prd_00000000020000000000000000', 1);
             INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
             VALUES ('prc_00000000010000000000000000', 'prd_00000000020000000000000000', 2500,
               'everyone', 0);"#;

/// A studio where clients book and pay when they come. One class costs $25.
struct Studio {
    desk: Desk,
    class: Id<Session>,
}

fn rules() -> BookingPolicy {
    BookingPolicy {
        without_pass: WithoutPass::AtDesk,
        ..BookingPolicy::default()
    }
}

impl Studio {
    fn open() -> Self {
        let desk = Desk::open();
        give_addresses(&desk.classes.office);
        desk.classes.office.studio.script(ONE_CLASS);
        assert!(desk.rules(rules()).is_ok());
        let class = desk.class("2027-01-05", 5);
        Self { desk, class }
    }

    fn script(&self, sql: &'static str) {
        self.desk.classes.office.studio.script(sql);
    }

    fn books(&self, person: u8) -> Id<Booking> {
        let made: BookingMade = read(self.desk.book(person, &self.class));
        made.booking_id
    }

    fn comes(&mut self, person: u8) -> Id<Booking> {
        let booking_id = self.books(person);
        self.desk.at(AT_CLASS);
        let check_in = CheckIn {
            studio_id: id(1),
            booking_id: booking_id.clone(),
        };
        assert!(self.desk.act(CY, &check_in).is_ok());
        booking_id
    }

    /// The bills that were sent by then. The jobs run twice, because one waits for another.
    fn mail_by(&self, now: &str) -> Vec<OutgoingMessage> {
        let mut mail = Vec::new();
        for _ in 0..2 {
            self.script("UPDATE jobs SET next_at = 0;");
            mail.extend(mail_at(&self.desk.classes.office, now));
        }
        mail.retain(|one| one.subject.contains("bill"));
        mail
    }

    fn bills(&self, person: u8) -> Vec<OrderInfo> {
        let office = &self.desk.classes.office;
        let bills: Bills = read(office.ask::<ListMyBills>(person, pairs("")));
        bills.items.into_iter().map(|bill| bill.order).collect()
    }

    fn open_at_desk(&self) -> usize {
        let asked = format!("studio_id={}", id::<StudioKind>(1));
        let owed: Orders = read(self.desk.classes.office.ask::<ListOwed>(ANA, pairs(&asked)));
        owed.items.len()
    }

    fn payment(&self, person: u8) -> Payment {
        let bookings = self.desk.bookings(person);
        let mut all = bookings.coming.into_iter().chain(bookings.past);
        all.next().unwrap().payment
    }

    /// An order is tied to the one booking there is. Its visit went back before they came
    /// after all.
    fn had_paid(&self, person: u8, channel: &'static str, state: &'static str) {
        let gives = serde_json::to_string(&Fulfilment::Pass).unwrap();
        let tied = self.desk.classes.office.studio.store.0.transact(|tx| {
            tx.run(
                "INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state,
                   currency, subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents,
                   created_at, paid_at, version)
                 SELECT 'ord_00000000090000000000000000', 900, merchant_id, studio_id, ?, ?, ?,
                   'USD', 2500, 0, 0, 0, 2500, 1, 1, 1 FROM studios WHERE slug = 'x'",
                &[id::<Person>(person).as_str().into(), channel.into(), state.into()],
            )?;
            tx.run(
                "INSERT INTO order_lines (order_line_id, order_id, product_id, quantity, unit_cents,
                   discount_cents, tax_cents, total_cents, fulfil_json)
                 VALUES ('lin_00000000090000000000000000', 'ord_00000000090000000000000000',
                   'prd_00000000020000000000000000', 1, 2500, 0, 0, 2500, ?)",
                &[gives.as_str().into()],
            )?;
            tx.run(
                "INSERT INTO booking_orders (booking_id, order_id, part)
                 SELECT booking_id, 'ord_00000000090000000000000000', 'whole' FROM bookings",
                &[],
            )
        });
        assert_eq!(tied, Ok(1));
    }

    /// What is owed, what is still to be given, and what is earned.
    fn books_say(&self) -> [i64; 3] {
        let studio = &self.desk.classes.office.studio;
        self.desk.classes.office.books_agree();
        ["receivable", "deferred_revenue", "revenue_classes"].map(|account| studio.holds(account))
    }
}

#[test]
fn whoever_came_to_a_class_and_did_not_pay_gets_a_bill_a_day_later() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    assert_eq!(studio.mail_by("2027-01-06T20:00:00Z"), []);
    let mail = studio.mail_by(NEXT_DAY);
    assert_eq!(mail.len(), 1);
    assert_eq!(mail[0].to.as_str(), "flo@example.com");
    assert_eq!(mail[0].subject, "Harbour Yoga: Your bill, $25.00");
    let says = "Tuesday, January 5, 2027\n\nMorning flow\nOne class: $25.00\n\nTotal: $25.00\n";
    assert!(mail[0].text.contains(says), "{}", mail[0].text);
}

#[test]
fn a_bill_for_a_class_is_open_once_until_it_is_paid() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    assert_eq!(studio.mail_by(NEXT_DAY).len(), 1);
    assert_eq!(studio.payment(FLO), Payment::Bill);
    assert_eq!((studio.bills(FLO).len(), studio.open_at_desk()), (1, 1));
    assert_eq!(studio.books_say(), [2_500, 0, -2_500]);
    assert_eq!(
        studio.mail_by("2027-01-08T16:00:00Z").len(),
        1,
        "a reminder"
    );
    assert_eq!(studio.bills(FLO).len(), 1, "once");
}

#[test]
fn a_bill_for_a_class_is_paid_at_the_desk_or_let_go() {
    for is_paid in [true, false] {
        let mut studio = Studio::open();
        studio.comes(FLO);
        studio.mail_by(NEXT_DAY);
        studio.desk.at(NEXT_DAY);
        let bill = studio.bills(FLO).remove(0);
        let order_id = bill.order_id;
        let (done, earned, payment) = if is_paid {
            let payments = vec![DeskPayment {
                with: DeskTender::Cash,
                amount: bill.total,
            }];
            let pay = PaySale { order_id, payments };
            (studio.desk.act(ANA, &pay), -2_500, Payment::Order)
        } else {
            let go = LetBillGo { order_id };
            (studio.desk.act(ANA, &go), 0, Payment::NotNeeded)
        };
        assert!(done.is_ok());
        assert_eq!(studio.books_say(), [0, 0, earned]);
        assert_eq!(studio.payment(FLO), payment);
        assert_eq!((studio.bills(FLO).len(), studio.open_at_desk()), (0, 0));
        assert_eq!(studio.mail_by("2027-02-20T16:00:00Z"), []);
    }
}

#[test]
fn a_studio_can_keep_the_bill_to_its_own_list() {
    let mut studio = Studio::open();
    let quiet = BookingPolicy {
        unpaid_class: UnpaidClass::ListBill,
        ..rules()
    };
    assert!(studio.desk.rules(quiet).is_ok());
    studio.comes(FLO);
    assert_eq!(studio.mail_by(NEXT_DAY), []);
    assert_eq!(studio.mail_by("2027-02-20T16:00:00Z"), []);
    assert_eq!((studio.bills(FLO).len(), studio.open_at_desk()), (1, 1));
}

#[test]
fn a_pass_that_came_since_pays_for_the_class() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    studio.desk.give_pass(FLO, 10);
    assert_eq!(studio.mail_by(NEXT_DAY), []);
    assert_eq!(studio.payment(FLO), Payment::Pass);
    assert_eq!((studio.desk.left(FLO), studio.open_at_desk()), (Some(9), 0));
}

#[test]
fn who_did_not_come_or_was_let_off_owes_nothing_for_a_class() {
    for is_forgiven in [false, true] {
        let mut studio = Studio::open();
        let booking_id = studio.books(FLO);
        studio.desk.at(AT_CLASS);
        let studio_id = id(1);
        let missing = MarkNoShow {
            studio_id,
            booking_id: booking_id.clone(),
        };
        if is_forgiven {
            assert!(studio.desk.act(CY, &missing).is_ok());
            let studio_id = id(1);
            let forgive = ForgiveBooking {
                studio_id,
                booking_id,
            };
            assert!(studio.desk.act(CY, &forgive).is_ok());
        }
        assert_eq!(studio.mail_by(NEXT_DAY), []);
        assert_eq!((studio.open_at_desk(), studio.books_say()), (0, [0, 0, 0]));
    }
}

#[test]
fn where_nobody_is_checked_in_whoever_booked_gets_the_bill() {
    let studio = Studio::open();
    let unmarked = BookingPolicy {
        no_show: MissedRule::DoNotMark,
        ..rules()
    };
    assert!(studio.desk.rules(unmarked).is_ok());
    studio.books(FLO);
    assert_eq!(studio.mail_by(NEXT_DAY).len(), 1);
}

#[test]
fn the_cheapest_visit_that_was_sold_for_it_counts_at_the_price_of_that_day() {
    let mut studio = Studio::open();
    studio.script(
        "INSERT INTO products
         SELECT 'prd_00000000030000000000000000', merchant_id, kind, copy_json, terms_json, digital,
           client_level_id, tax_rate_id, on_sale, version, archived_at
         FROM products WHERE product_id = 'prd_00000000020000000000000000';
         INSERT INTO product_coverage (product_id, line)
         VALUES ('prd_00000000030000000000000000', 1);
         INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
         VALUES ('prc_00000000020000000000000000', 'prd_00000000030000000000000000', 1800,
           'everyone', 0);",
    );
    studio.comes(FLO);
    // From the day after, all of it costs more.
    studio.script(
        "INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
         SELECT 'prc_0000000009000000000000000' || substr(product_id, 14, 1), product_id, 9900,
           'everyone', 1799200000000 FROM products WHERE kind = 'drop_in';",
    );
    studio.mail_by(NEXT_DAY);
    assert_eq!(studio.bills(FLO)[0].total, cents(1_800));
    assert_eq!(studio.books_say(), [1_800, 0, -1_800]);
}

#[test]
fn the_first_class_has_the_price_for_new_clients_and_the_second_does_not() {
    let mut studio = Studio::open();
    studio.script(
        "INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
         VALUES ('prc_00000000020000000000000000', 'prd_00000000020000000000000000', 1000,
           'new_clients', 0);",
    );
    let first = studio.class.clone();
    let second = studio.desk.class("2027-01-06", 5);
    studio.comes(FLO);
    studio.class = second;
    let booking_id = studio.books(FLO);
    studio.desk.at("2027-01-06T23:10:00Z");
    let studio_id = id(1);
    let check_in = CheckIn {
        studio_id,
        booking_id,
    };
    assert!(studio.desk.act(CY, &check_in).is_ok());
    assert_ne!(first, studio.class);
    studio.mail_by("2027-01-08T16:00:00Z");
    let owed: Vec<_> = studio.bills(FLO).iter().map(|bill| bill.total).collect();
    assert_eq!(owed, [cents(1_000), cents(2_500)]);
}

#[test]
fn nobody_is_billed_where_the_price_or_the_debt_is_not_known() {
    let unknown = [
        // Sold no more, or free.
        "UPDATE products SET on_sale = 0;",
        "UPDATE prices SET amount_cents = 0;",
        // Only for another class.
        "DELETE FROM product_coverage WHERE product_id LIKE 'prd_0000000002%';",
        // The old system may have been paid.
        "UPDATE bookings SET source = 'import';",
    ];
    for sql in unknown {
        let mut studio = Studio::open();
        studio.comes(FLO);
        studio.script(sql);
        assert_eq!(studio.mail_by(NEXT_DAY), []);
        assert_eq!((studio.open_at_desk(), studio.books_say()), (0, [0, 0, 0]));
        assert_eq!(studio.payment(FLO), Payment::Open, "the desk still sees it");
    }
}

#[test]
fn a_class_from_the_old_system_stays_unbilled_once_it_is_changed() {
    for has_pass in [false, true] {
        let mut studio = Studio::open();
        let booking_id = studio.books(FLO);
        studio.script("UPDATE bookings SET source = 'import';");
        if has_pass {
            studio.desk.give_pass(FLO, 10);
        }
        let change = ChangeClass {
            booking_id,
            session_id: studio.desk.class("2027-01-06", 5),
            ..ChangeClass::example()
        };
        let changed: ClassChanged = read(studio.desk.act(FLO, &change));
        studio.desk.at("2027-01-06T23:10:00Z");
        let check_in = CheckIn {
            studio_id: id(1),
            booking_id: changed.booking_id,
        };
        assert!(studio.desk.act(CY, &check_in).is_ok());
        assert_eq!(studio.mail_by("2027-01-08T16:00:00Z"), []);
        assert_eq!(studio.open_at_desk(), 0);
        if has_pass {
            assert_eq!(studio.desk.left(FLO), Some(10), "nobody asked for a visit");
        }
    }
}

#[test]
fn who_only_paid_a_fee_is_still_new() {
    let mut studio = Studio::open();
    studio.script(
        "INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
         VALUES ('prc_00000000020000000000000000', 'prd_00000000020000000000000000', 1000,
           'new_clients', 0);",
    );
    let fee = BookingPolicy {
        late_cancel: LateRule::Fee,
        late_fee: cents(1_500),
        fee_for: FeeFor::Everyone,
        ..rules()
    };
    assert!(studio.desk.rules(fee).is_ok());
    let booking_id = studio.books(FLO);
    studio.desk.at("2027-01-05T20:00:00Z");
    assert!(studio.desk.act(FLO, &CancelBooking { booking_id }).is_ok());
    studio.mail_by(NEXT_DAY);
    studio.desk.at(NEXT_DAY);
    let bill = studio.bills(FLO).remove(0);
    let payments = vec![DeskPayment {
        with: DeskTender::Cash,
        amount: bill.total,
    }];
    let pay = PaySale {
        order_id: bill.order_id,
        payments,
    };
    assert!(studio.desk.act(ANA, &pay).is_ok());
    let class = studio.desk.class("2027-01-08", 5);
    studio.class = class;
    let booking_id = studio.books(FLO);
    studio.desk.at("2027-01-08T23:10:00Z");
    let check_in = CheckIn {
        studio_id: id(1),
        booking_id,
    };
    assert!(studio.desk.act(CY, &check_in).is_ok());
    studio.mail_by("2027-01-10T16:00:00Z");
    let owed: Vec<_> = studio.bills(FLO).iter().map(|bill| bill.total).collect();
    assert_eq!(owed, [cents(1_000)]);
}

#[test]
fn who_pays_for_a_child_gets_the_bill_of_the_class() {
    let studio = Studio::open();
    let for_gus = BookForClient {
        session_id: studio.class.clone(),
        person_id: id(GUS),
        ..BookForClient::example()
    };
    let made: BookingMade = read(studio.desk.act(CY, &for_gus));
    let mut studio = studio;
    studio.desk.at(AT_CLASS);
    let check_in = CheckIn {
        studio_id: id(1),
        booking_id: made.booking_id,
    };
    assert!(studio.desk.act(CY, &check_in).is_ok());
    let mail = studio.mail_by(NEXT_DAY);
    assert_eq!(mail.len(), 1);
    assert_eq!(mail[0].to.as_str(), "eve@example.com");
    assert_eq!((studio.bills(EVE).len(), studio.bills(GUS).len()), (1, 0));
    // The desk hears of it with whoever pays. What nobody paid is not among what was bought.
    let office = &studio.desk.classes.office;
    let told = |person: u8, unpaid: bool| {
        let person_id: Id<Person> = id(person);
        let asked = format!("person_id={person_id}&unpaid={unpaid}");
        let orders: Orders = read(office.ask::<ListClientOrders>(ANA, pairs(&asked)));
        orders.items.len()
    };
    assert_eq!(
        [(EVE, true), (EVE, false)].map(|(who, unpaid)| told(who, unpaid)),
        [1, 0]
    );
    assert_eq!(
        [(FLO, true), (GUS, true)].map(|(who, unpaid)| told(who, unpaid)),
        [0, 1]
    );
}

#[test]
fn who_joined_a_course_is_not_billed_for_one_of_its_days() {
    let course = Course::open();
    course.desk.classes.office.studio.script(ONE_CLASS);
    assert!(course.desk.rules(rules()).is_ok());
    course.joins(EVE);
    let class = course.desk.bookings(EVE).coming[0].session_id.clone();
    // Whatever became of the pass of the course.
    course.desk.classes.office.studio.script(
        "UPDATE entitlement_uses SET booking_id = NULL;
         UPDATE bookings SET state = 'attended', checked_in_at = 1;",
    );
    let studio = Studio {
        desk: course.desk,
        class,
    };
    assert_eq!(studio.mail_by("2027-01-14T16:00:00Z"), []);
    assert_eq!(studio.open_at_desk(), 0);
}

/// The desk sells them one class for cash, on the morning after.
fn buys_the_next_morning(studio: &mut Studio, person: u8) {
    studio.desk.at("2027-01-06T15:00:00Z");
    let sale = StartSale {
        buyer_id: Some(id(person)),
        lines: vec![SaleLine {
            product_id: id(2),
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        ..StartSale::example()
    };
    let order: OrderInfo = read(studio.desk.act(ANA, &sale));
    let pay = PaySale {
        order_id: order.order_id,
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: order.total,
        }],
    };
    assert!(studio.desk.act(ANA, &pay).is_ok());
}

#[test]
fn who_pays_on_the_next_morning_gets_no_bill() {
    for by_hand in [false, true] {
        let mut studio = Studio::open();
        let booking_id = studio.comes(FLO);
        buys_the_next_morning(&mut studio, FLO);
        if by_hand {
            let used = UsePass {
                studio_id: id(1),
                booking_id,
                pass_id: None,
            };
            assert!(studio.desk.act(CY, &used).is_ok());
        }
        assert_eq!(studio.mail_by(NEXT_DAY), []);
        assert_eq!(studio.open_at_desk(), 0);
        assert_eq!(studio.payment(FLO), Payment::Pass);
        assert_eq!(studio.books_say(), [0, 0, -2_500]);
    }
}

#[test]
fn an_order_that_no_longer_pays_for_the_class_holds_up_no_bill() {
    for state in ["refunded", "paid"] {
        let mut studio = Studio::open();
        studio.comes(FLO);
        studio.had_paid(FLO, "web", state);
        assert_eq!(studio.mail_by(NEXT_DAY).len(), 1, "{state}");
        assert_eq!(studio.payment(FLO), Payment::Bill);
    }
}

#[test]
fn a_visit_that_went_back_is_still_to_be_paid_and_another_pass_can_pay() {
    let mut studio = Studio::open();
    let booking_id = studio.comes(FLO);
    studio.had_paid(FLO, "web", "paid");
    assert_eq!(studio.payment(FLO), Payment::Open);
    studio.desk.give_pass(FLO, 10);
    let used = UsePass {
        studio_id: id(1),
        booking_id,
        pass_id: None,
    };
    assert!(studio.desk.act(CY, &used).is_ok());
    assert_eq!(studio.desk.left(FLO), Some(9));
    // A visit is taken again, so the booking is paid, whichever pass it came from.
    assert_eq!(studio.payment(FLO), Payment::Order);
    assert_eq!(code(studio.desk.act(CY, &used)), Some(ProblemCode::NotOpen));
}

#[test]
fn a_bill_that_was_paid_stays_paid_when_its_visit_went_back() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    studio.had_paid(FLO, "billing", "paid");
    assert_eq!(studio.payment(FLO), Payment::Order);
}

#[test]
fn no_reminder_goes_out_once_the_studio_wants_no_emails() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    assert_eq!(studio.mail_by(NEXT_DAY).len(), 1);
    let quiet = BookingPolicy {
        unpaid_class: UnpaidClass::ListBill,
        ..rules()
    };
    assert!(studio.desk.rules(quiet).is_ok());
    assert_eq!(studio.mail_by("2027-02-20T16:00:00Z"), []);
    assert_eq!(studio.open_at_desk(), 1);
}

#[test]
fn a_single_visit_for_nothing_keeps_a_free_class_free() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    let free = studio.desk.classes.office.sells(&CreateProduct {
        terms: ProductTerms::DropIn {
            valid: Validity {
                starts: StartsOn::FirstUse,
                lasts: Lasts::Forever,
            },
        },
        coverage: vec![CoverageLine {
            service_id: Some(studio.desk.classes.service.clone()),
            ..CoverageLine::default()
        }],
        ..on_sale(0)
    });
    assert_ne!(free, id(2));
    assert_eq!(studio.mail_by(NEXT_DAY), []);
    assert_eq!(studio.open_at_desk(), 0);
}

#[test]
fn the_open_bills_come_page_by_page() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    studio.mail_by(NEXT_DAY);
    let number = studio.bills(FLO)[0].number;
    let page = |above: i64| {
        let asked = format!("studio_id={}&above={above}", id::<StudioKind>(1));
        let office = &studio.desk.classes.office;
        let owed: Orders = read(office.ask::<ListOwed>(ANA, pairs(&asked)));
        owed.items.len()
    };
    let before = number.checked_sub(1).unwrap();
    assert_eq!([before, number].map(page), [1, 0]);
}

#[test]
fn a_gift_of_the_next_day_pays_no_debt() {
    let mut studio = Studio::open();
    studio.comes(FLO);
    studio.desk.give_pass(FLO, 10);
    studio.script(
        "UPDATE entitlements SET source = 'courtesy', value_cents = 0, starts_on = '2027-01-06';",
    );
    assert_eq!(studio.mail_by(NEXT_DAY).len(), 1);
    assert_eq!(studio.open_at_desk(), 1);
}
