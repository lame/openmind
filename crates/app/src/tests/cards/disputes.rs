//! The bank of a client takes a payment back: what it paid for stands still, and no money goes back
//! a second time.

use openmind_contract::bookings::{ListMyPasses, PassInfo, Passes};
use openmind_contract::checkout::{Checkout, StartCheckout};
use openmind_contract::sales::{
    DeskPayment, DeskTender, GetOrder, OrderInfo, PaySale, PaymentInfo, RefundOrder, SaleLine,
    SettleDispute, StartSale,
};
use openmind_core::gift_card::GiftCardState;
use openmind_core::money::Cents;
use openmind_core::order::{AfterRefund, BackTo};
use openmind_core::pass::PassState;
use openmind_core::product::Lasts;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::gift_cards::gift_card;
use super::super::office::{CY, wrong};
use super::super::products::cents;
use super::super::sales::back;
use super::super::schedule::pairs;
use super::buying::{PAID, Shop, membership, minutes, stands};
use super::*;

impl Shop {
    /// The bank takes this much of the payment, or gives it back above zero.
    pub(super) fn bank_moves(&self, amount: i64) {
        self.till.stripe.disputes("pi_000", amount);
        let _ = self.reads();
    }

    pub(super) fn payment(&self, order: &OrderInfo) -> PaymentInfo {
        let asked = format!("order_id={}", order.order_id);
        let now: OrderInfo = read(self.till.asks::<GetOrder>(ANA, &asked));
        now.payments[0].clone()
    }

    fn pass(&self) -> PassInfo {
        let mine = self.till.office.ask::<ListMyPasses>(BO, pairs(""));
        read::<Passes>(mine).items.remove(0)
    }

    pub(super) fn pays_back(&self, order: &OrderInfo, amount: i64, back_to: BackTo) -> Outcome {
        let wanted = RefundOrder {
            back_to,
            ..back(order, 0, amount)
        };
        self.till.act(ANA, &wanted)
    }

    pub(super) fn buys_gift_card(&self) -> OrderInfo {
        let wants = StartCheckout {
            lines: vec![SaleLine {
                product_id: self.till.office.sells(&gift_card(Lasts::Forever)),
                quantity: 1,
                for_person_id: None,
                amount: Some(cents(5_000)),
            }],
            ..self.wants()
        };
        let begun: Checkout = read(self.till.act(BO, &wants));
        self.till.works();
        assert!(self.till.stripe.fills_in("pi_000", GOOD_CARD));
        let paid = self.checks(&begun.order.order_id);
        assert_eq!(stands(&paid), PAID);
        paid.order
    }

    /// What Bo can spend, and what stands still.
    pub(super) fn credit_of(&self, person: u8) -> (i64, i64) {
        let all = self.till.office.credit(person);
        let sum = |of: fn(&openmind_contract::credit::CreditInfo) -> Cents| {
            all.iter().map(|one| of(one).get()).sum()
        };
        (sum(|one| one.left), sum(|one| one.stopped))
    }
}

fn settles(order: &OrderInfo) -> SettleDispute {
    SettleDispute {
        order_id: order.order_id.clone(),
        payment_id: order.payments[0].payment_id.clone(),
        reason: "Paid in cash".into(),
    }
}

#[test]
fn a_pass_stands_still_until_the_bank_gives_the_money_back() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    assert_eq!(
        (shop.pass().state, shop.pass().stopped),
        (PassState::Active, false)
    );
    shop.bank_moves(-10_000);
    assert_eq!(
        (shop.pass().state, shop.pass().stopped),
        (PassState::Paused, true)
    );
    let payment = shop.payment(&order);
    assert_eq!((payment.taken_back, payment.stopped), (cents(10_000), true));
    shop.bank_moves(10_000);
    assert_eq!(
        (shop.pass().state, shop.pass().stopped),
        (PassState::Active, false)
    );
    let payment = shop.payment(&order);
    assert_eq!((payment.taken_back, payment.stopped), (Cents::ZERO, false));
}

#[test]
fn what_a_bank_took_back_is_not_paid_back_in_another_way() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.bank_moves(-6_000);
    for way in [BackTo::Original, BackTo::Cash, BackTo::Credit] {
        assert_eq!(wrong(shop.pays_back(&order, 4_001, way))[0].0, "amount");
    }
    assert!(shop.pays_back(&order, 4_000, BackTo::Cash).is_ok());
    assert_eq!(
        wrong(shop.pays_back(&order, 1, BackTo::Cash))[0].0,
        "amount"
    );
}

#[test]
fn a_gift_card_that_was_taken_back_gives_no_credit() {
    let shop = Shop::open(&[]);
    let order = shop.buys_gift_card();
    let card = order.lines[0].gift_card.clone().unwrap();
    let gift = shop.till.office.shows_code(BO, &card);
    shop.bank_moves(-5_000);
    let refused = shop.till.act(CY, &gift);
    assert_eq!(code(refused), Some(ProblemCode::GiftCardOver));
    let asked = format!("order_id={}", order.order_id);
    let now: OrderInfo = read(shop.till.asks::<GetOrder>(ANA, &asked));
    let state = now.lines[0].gift_card.as_ref().unwrap().state;
    assert_eq!(state, GiftCardState::Void);
    assert!(now.lines[0].gift_card.as_ref().unwrap().stopped);
    shop.bank_moves(5_000);
    assert!(shop.till.act(CY, &gift).is_ok());
}

#[test]
fn credit_from_a_gift_card_that_was_taken_back_cannot_be_spent() {
    let shop = Shop::open(&[]);
    let order = shop.buys_gift_card();
    let card = order.lines[0].gift_card.clone().unwrap();
    let gift = shop.till.office.shows_code(BO, &card);
    assert!(shop.till.act(CY, &gift).is_ok());
    assert!(shop.till.office.gives_credit(CY, 700).is_ok());
    assert_eq!(shop.credit_of(CY), (5_700, 0));
    shop.bank_moves(-5_000);
    assert_eq!(shop.credit_of(CY), (700, 5_000));
    // It can be written off, also what stands still.
    assert!(shop.till.office.gives_credit(CY, -5_700).is_ok());
    assert_eq!(shop.credit_of(CY), (0, 0));
    assert_eq!(shop.holds("client_credit"), 0);
    // Then it is over, and what comes later is good.
    assert!(shop.till.office.gives_credit(CY, 2_000).is_ok());
    assert_eq!(shop.credit_of(CY), (2_000, 0));
}

#[test]
fn credit_that_was_spent_before_stops_none_that_comes_later() {
    let shop = Shop::open(&[]);
    let order = shop.buys_gift_card();
    let card = order.lines[0].gift_card.clone().unwrap();
    let gift = shop.till.office.shows_code(BO, &card);
    assert!(shop.till.act(CY, &gift).is_ok());
    let sale = StartSale {
        studio_id: id(1),
        buyer_id: Some(id(CY)),
        lines: shop.wants().lines,
        discount: None,
        tip: Cents::ZERO,
    };
    let sale: OrderInfo = read(shop.till.act(ANA, &sale));
    let half = |with| DeskPayment {
        with,
        amount: cents(5_000),
    };
    let paid = PaySale {
        order_id: sale.order_id,
        payments: vec![half(DeskTender::Credit), half(DeskTender::Cash)],
    };
    assert!(shop.till.act(ANA, &paid).is_ok());
    shop.bank_moves(-5_000);
    assert!(shop.till.office.gives_credit(CY, 3_000).is_ok());
    assert_eq!(shop.credit_of(CY), (3_000, 0));
}

#[test]
fn of_a_gift_card_only_as_much_as_was_taken_stands_still() {
    let shop = Shop::open(&[]);
    let order = shop.buys_gift_card();
    let card = order.lines[0].gift_card.clone().unwrap();
    let gift = shop.till.office.shows_code(BO, &card);
    assert!(shop.till.act(CY, &gift).is_ok());
    shop.bank_moves(-100);
    assert_eq!(shop.credit_of(CY), (4_900, 100));
}

#[test]
fn a_refund_as_credit_stands_still_only_for_what_came_back_twice() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    assert!(shop.pays_back(&order, 4_000, BackTo::Credit).is_ok());
    shop.bank_moves(-6_000);
    assert_eq!(shop.credit_of(BO), (4_000, 0));
    shop.bank_moves(-4_000);
    assert_eq!(shop.credit_of(BO), (0, 4_000));
}

#[test]
fn only_the_period_that_was_taken_back_stands_still() {
    let shop = Shop::open(&[]);
    let member = shop.till.office.sells(&membership());
    shop.buys(Some(member));
    let good = || {
        let mine = shop.till.office.ask::<ListMyPasses>(BO, pairs(""));
        let items = read::<Passes>(mine).items.into_iter();
        items.map(|pass| !pass.stopped).collect::<Vec<_>>()
    };
    let before = good();
    assert!(before.iter().all(|is_good| *is_good));
    shop.bank_moves(-12_000);
    let stopped = good().iter().filter(|is_good| !**is_good).count();
    assert_eq!(stopped, 1);
}

#[test]
fn staff_settle_it_and_more_stops_it_again() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let early = shop.till.act(ANA, &settles(&order));
    assert_eq!(code(early), Some(ProblemCode::WrongMoment));
    shop.bank_moves(-4_000);
    let office = &shop.till.office;
    assert!(office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    let refused = shop.till.act(CY, &settles(&order));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let settled: OrderInfo = read(shop.till.act(ANA, &settles(&order)));
    assert!(!settled.payments[0].stopped);
    assert!(!shop.pass().stopped);
    // The money is gone all the same.
    let refused = shop.pays_back(&order, 6_001, BackTo::Cash);
    assert_eq!(wrong(refused)[0].0, "amount");
    let events = "SELECT count(*) AS n FROM events WHERE kind = 'DisputeSettled'";
    assert_eq!(shop.till.office.studio.count(events), 1);
    shop.bank_moves(-1_000);
    assert!(shop.pass().stopped);
}

#[test]
fn a_bank_that_takes_the_same_again_after_it_was_settled_stops_it_again() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.bank_moves(-4_000);
    assert!(shop.till.act(ANA, &settles(&order)).is_ok());
    shop.bank_moves(4_000);
    assert!(!shop.pass().stopped);
    shop.bank_moves(-4_000);
    assert!(shop.pass().stopped);
    assert!(shop.till.act(ANA, &settles(&order)).is_ok());
    assert!(!shop.pass().stopped);
}

#[test]
fn nobody_settles_what_they_bought_themselves() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.bank_moves(-10_000);
    let office = &shop.till.office;
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let refused = shop.till.act(BO, &settles(&order));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_pass_that_ends_while_it_stands_still_leaves_the_books_right() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.bank_moves(-6_000);
    let ends = RefundOrder {
        after: AfterRefund::Ends,
        back_to: BackTo::Cash,
        ..back(&order, 0, 4_000)
    };
    assert!(shop.till.act(ANA, &ends).is_ok());
    assert_eq!(shop.passes(), 0);
    assert_eq!(shop.holds("deferred_revenue"), 0);
    assert_eq!(shop.holds("dispute_loss"), 6_000);
}

#[test]
fn news_of_a_dispute_has_the_balance_read_as_soon_as_it_can_be() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    let _ = shop.reads();
    shop.till.stripe.disputes("pi_000", -10_000);
    let account = shop.till.account().unwrap().connection_id;
    let (signature, body) = shop.till.stripe.tells_of_dispute("pi_000");
    shop.hears(account.as_str(), (&signature, &body));
    shop.waits(minutes(9));
    assert!(!shop.pass().stopped);
    shop.waits(minutes(4));
    assert!(shop.pass().stopped);
}
