//! What a client has to spend, and what the books say about it.

use openmind_contract::credit::{
    ChangeCredit, CreditInfo, Credits, ListClientCredit, ListMyCredit,
};
use openmind_contract::sales::{
    DeskPayment, DeskTender, OrderInfo, PaySale, RefundOrder, SaleLine, StartSale,
};
use openmind_core::credit::CreditReason;
use openmind_core::id::Product;
use openmind_core::money::Cents;
use openmind_core::order::{AfterRefund, BackTo, OrderState};

use super::office::{ANA, BO, CY, Office, wrong};
use super::products::{cents, on_sale, shop};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

impl Office {
    pub fn gives_credit(&self, person: u8, amount: i64) -> Outcome {
        let wanted = ChangeCredit {
            studio_id: id(1),
            person_id: id(person),
            amount: cents(amount),
            note: "A cold day".to_owned(),
        };
        self.act(ANA, &wanted)
    }

    pub fn credit(&self, person: u8) -> Vec<CreditInfo> {
        let person_id: Id<openmind_core::id::Person> = id(person);
        let asked = format!("person_id={person_id}");
        read::<Credits>(self.ask::<ListClientCredit>(ANA, pairs(&asked))).items
    }

    /// By the list and by the books, which must say the same.
    pub fn credit_left(&self, person: u8) -> i64 {
        let left: i64 = self.credit(person).iter().map(|one| one.left.get()).sum();
        let owed = self.studio.holds("client_credit");
        assert_eq!(owed.checked_neg(), Some(left));
        left
    }
}

/// Bo at the desk of a shop with a pack for $100.
struct Desk {
    office: Office,
    pack: Id<Product>,
}

impl Desk {
    fn open() -> Self {
        let office = shop();
        let pack = office.sells(&on_sale(10_000));
        Self { office, pack }
    }

    fn starts(&self, buyer: Option<u8>) -> OrderInfo {
        let line = SaleLine {
            product_id: self.pack.clone(),
            quantity: 1,
            for_person_id: Some(id(BO)),
            amount: None,
        };
        read(self.office.act(
            ANA,
            &StartSale {
                studio_id: id(1),
                buyer_id: buyer.map(id),
                lines: vec![line],
                discount: None,
                tip: Cents::ZERO,
            },
        ))
    }

    fn pays(&self, order: &OrderInfo, parts: &[(DeskTender, i64)]) -> Outcome {
        let payments = parts.iter().map(|&(with, amount)| DeskPayment {
            with,
            amount: cents(amount),
        });
        let paid = PaySale {
            order_id: order.order_id.clone(),
            payments: payments.collect(),
        };
        self.office.act(ANA, &paid)
    }

    fn pays_back(&self, order: &OrderInfo, what: (usize, i64), to: BackTo) -> Outcome {
        self.office.act(ANA, &refund(order, what, to))
    }
}

fn refund(order: &OrderInfo, (payment, amount): (usize, i64), to: BackTo) -> RefundOrder {
    RefundOrder {
        order_id: order.order_id.clone(),
        order_line_id: Some(order.lines[0].order_line_id.clone()),
        payment_id: order.payments[payment].payment_id.clone(),
        amount: cents(amount),
        back_to: to,
        after: AfterRefund::Keeps,
        reason: "Was ill".to_owned(),
    }
}

#[test]
fn credit_is_given_and_taken_back_but_never_below_zero() {
    let office = shop();
    assert_eq!(office.credit(BO), Vec::new());
    assert!(office.gives_credit(BO, 2_000).is_ok());
    assert!(office.gives_credit(BO, -500).is_ok());
    assert_eq!(office.credit_left(BO), 1_500);
    assert_eq!(office.studio.holds("other_expense"), 1_500);
    let refused = office.gives_credit(BO, -1_501);
    assert_eq!(wrong(refused)[0].0, "amount");
    assert_eq!(wrong(office.gives_credit(BO, 0))[0].0, "amount");
    let moves = &office.credit(BO)[0].moves;
    assert_eq!(moves.len(), 2);
    let last = (moves[0].amount, moves[0].reason, moves[0].note.as_deref());
    let expected = (cents(-500), CreditReason::Given, Some("A cold day"));
    assert_eq!(last, expected);
}

#[test]
fn a_client_does_not_see_what_staff_wrote_about_credit() {
    let office = shop();
    assert!(office.gives_credit(BO, 1_500).is_ok());
    let own: Credits = read(office.look::<ListMyCredit>(BO));
    assert_eq!(
        (own.items[0].left, &own.items[0].moves[0].note),
        (cents(1_500), &None)
    );
    let others: Credits = read(office.look::<ListMyCredit>(CY));
    assert_eq!(others.items, []);
}

#[test]
fn a_sale_is_paid_with_credit_and_cash() {
    let desk = Desk::open();
    assert!(desk.office.gives_credit(BO, 3_000).is_ok());
    let order = desk.starts(Some(BO));
    let too_much = [(DeskTender::Credit, 3_001), (DeskTender::Cash, 6_999)];
    assert_eq!(wrong(desk.pays(&order, &too_much))[0].0, "payments.amount");
    let twice = [(DeskTender::Credit, 3_000), (DeskTender::Credit, 7_000)];
    assert_eq!(wrong(desk.pays(&order, &twice))[0].0, "payments.amount");
    assert_eq!(desk.office.credit_left(BO), 3_000);
    let parts = [(DeskTender::Credit, 3_000), (DeskTender::Cash, 7_000)];
    let paid: OrderInfo = read(desk.pays(&order, &parts));
    assert_eq!(paid.state, OrderState::Paid);
    assert_eq!(desk.office.credit_left(BO), 0);
    let holds = |account: &str| desk.office.studio.holds(account);
    assert_eq!((holds("cash_on_hand"), holds("receivable")), (7_000, 0));
}

#[test]
fn someone_without_a_name_has_no_credit() {
    let desk = Desk::open();
    let order = desk.starts(None);
    let paid = desk.pays(&order, &[(DeskTender::Credit, 10_000)]);
    assert_eq!(wrong(paid)[0].0, "payments.with");
    let order: OrderInfo = read(desk.pays(&order, &[(DeskTender::Cash, 10_000)]));
    let back = desk.pays_back(&order, (0, 1_000), BackTo::Credit);
    assert_eq!(wrong(back)[0].0, "back_to");
}

#[test]
fn money_can_come_back_as_credit() {
    let desk = Desk::open();
    let order = desk.starts(Some(BO));
    let order: OrderInfo = read(desk.pays(&order, &[(DeskTender::Cash, 10_000)]));
    assert!(desk.pays_back(&order, (0, 4_000), BackTo::Credit).is_ok());
    assert_eq!(desk.office.credit_left(BO), 4_000);
    // The cash stays in the drawer.
    assert_eq!(desk.office.studio.holds("cash_on_hand"), 10_000);
    let next = desk.starts(Some(BO));
    let parts = [(DeskTender::Credit, 4_000), (DeskTender::Check, 6_000)];
    let next: OrderInfo = read(desk.pays(&next, &parts));
    // What was paid with credit goes back to it, and never out in cash.
    assert!(desk.pays_back(&next, (0, 1_500), BackTo::Original).is_ok());
    assert_eq!(desk.office.credit_left(BO), 1_500);
    let refused = desk.pays_back(&next, (0, 2_500), BackTo::Cash);
    assert_eq!(wrong(refused)[0].0, "back_to");
    assert!(desk.pays_back(&next, (0, 2_500), BackTo::Credit).is_ok());
    assert_eq!(desk.office.credit_left(BO), 4_000);
    assert_eq!(desk.office.studio.holds("cash_on_hand"), 10_000);
}

#[test]
fn a_manager_gives_credit_to_others_and_not_to_themselves() {
    let office = shop();
    let give = |to: u8, amount: i64| ChangeCredit {
        studio_id: id(1),
        person_id: id(to),
        amount: cents(amount),
        note: "A cold day".to_owned(),
    };
    assert!(office.give(ANA, CY, Role::Manager, Some(1)).is_ok());
    assert!(office.act(CY, &give(BO, 500)).is_ok());
    let refused = office.act(CY, &give(CY, 500));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    // Whoever they book for is as good as themselves.
    office.studio.script(
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
         SELECT 'per_00000000030000000000000000', 'per_00000000020000000000000000', 1, 0;",
    );
    let refused = office.act(CY, &give(BO, 500));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    // Taking some back is no gift, and an owner may do both.
    assert!(office.act(CY, &give(BO, -500)).is_ok());
    assert!(office.act(ANA, &give(ANA, 500)).is_ok());
}

#[test]
fn a_manager_pays_nothing_back_to_themselves() {
    let desk = Desk::open();
    let order = desk.starts(Some(BO));
    let order: OrderInfo = read(desk.pays(&order, &[(DeskTender::Cash, 10_000)]));
    let office = &desk.office;
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let wanted = refund(&order, (0, 1_000), BackTo::Cash);
    let refused = office.act(BO, &wanted);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, CY, Role::Manager, Some(1)).is_ok());
    assert!(office.act(CY, &wanted).is_ok());
}
