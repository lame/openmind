//! Buying on the web with credit, and with a card for the rest.

use openmind_contract::checkout::{Checkout, StartCheckout};
use openmind_core::order::OrderState;
use openmind_core::payment::PaymentFailure;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::office::wrong;
use super::buying::{PAID, Shop, membership, minutes, over, stands};
use super::*;

fn with_credit(shop: &Shop) -> Checkout {
    let wanted = StartCheckout {
        use_credit: true,
        ..shop.wants()
    };
    read(shop.till.act(BO, &wanted))
}

fn open(credit: i64) -> Shop {
    let shop = Shop::open(&[]);
    assert!(shop.till.office.gives_credit(BO, credit).is_ok());
    shop
}

#[test]
fn credit_that_is_enough_needs_no_card() {
    let shop = open(12_000);
    let done = with_credit(&shop);
    assert_eq!((done.order.state, done.payment), (OrderState::Paid, None));
    assert_eq!((shop.passes(), shop.taken()), (1, 0));
    assert_eq!(shop.till.office.credit_left(BO), 2_000);
    assert_eq!(shop.holds("receivable"), 0);
}

#[test]
fn the_card_pays_what_credit_does_not() {
    let shop = open(4_000);
    let begun = with_credit(&shop);
    let order = &begun.order.order_id;
    assert_eq!(shop.form(order).by_card.get(), 6_000);
    // It is only taken when the card has paid.
    assert_eq!(shop.till.office.credit_left(BO), 4_000);
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let paid = shop.checks(order);
    assert_eq!(stands(&paid), PAID);
    assert_eq!(paid.order.payments.len(), 2);
    assert_eq!((shop.passes(), shop.taken()), (1, 6_000));
    assert_eq!(shop.till.office.credit_left(BO), 0);
    assert_eq!(shop.holds("receivable"), 0);
}

#[test]
fn credit_that_was_spent_meanwhile_sends_the_card_money_back() {
    let shop = open(4_000);
    let begun = with_credit(&shop);
    shop.till.works();
    assert!(shop.till.office.gives_credit(BO, -1).is_ok());
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let late = shop.checks(&begun.order.order_id);
    assert_eq!(stands(&late), over(PaymentFailure::SentBack));
    shop.waits(minutes(6));
    assert_eq!((shop.passes(), shop.taken()), (0, 0));
    assert_eq!(shop.till.office.credit_left(BO), 3_999);
}

#[test]
fn a_membership_is_not_paid_with_credit() {
    let shop = open(50_000);
    let mut wanted = StartCheckout {
        use_credit: true,
        ..shop.wants()
    };
    wanted.lines[0].product_id = shop.till.office.sells(&membership());
    let refused = wrong(shop.till.act(BO, &wanted));
    assert_eq!(refused[0].0, "use_credit");
}

#[test]
fn credit_buys_also_where_no_cards_are_taken() {
    let shop = open(12_000);
    let gone = "UPDATE connections SET state = 'needs_sign_in';";
    shop.till.office.studio.script(gone);
    let refused = shop.till.act(BO, &shop.wants());
    assert_eq!(code(refused), Some(ProblemCode::NoCards));
    assert_eq!(with_credit(&shop).order.state, OrderState::Paid);
}
