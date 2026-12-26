//! Gift cards bought on the web.

use openmind_contract::checkout::{Checkout, StartCheckout};
use openmind_contract::gift_cards::GiftCardInfo;
use openmind_contract::sales::{GetOrder, OrderInfo, SaleLine};
use openmind_core::gift_card::GiftCardState;
use openmind_core::product::Lasts;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::gift_cards::gift_card;
use super::super::office::{CY, wrong};
use super::super::products::cents;
use super::super::sales::back;
use super::buying::{PAID, Shop, minutes, stands};
use super::*;

fn wants(shop: &Shop, amount: Option<i64>) -> StartCheckout {
    let line = SaleLine {
        product_id: shop.till.office.sells(&gift_card(Lasts::Forever)),
        quantity: 1,
        for_person_id: None,
        amount: amount.map(cents),
    };
    StartCheckout {
        lines: vec![line],
        ..shop.wants()
    }
}

fn card(order: &OrderInfo) -> GiftCardInfo {
    order.lines[0].gift_card.clone().unwrap()
}

fn bought(shop: &Shop) -> OrderInfo {
    let begun: Checkout = read(shop.till.act(BO, &wants(shop, Some(5_000))));
    assert_eq!(begun.order.lines[0].gift_card, None);
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let paid = shop.checks(&begun.order.order_id);
    assert_eq!(stands(&paid), PAID);
    paid.order
}

#[test]
fn a_client_buys_one_and_someone_else_uses_it() {
    let shop = Shop::open(&[]);
    let refused = shop.till.act(BO, &wants(&shop, None));
    assert_eq!(wrong(refused)[0].0, "lines.amount");
    let order = bought(&shop);
    assert_eq!(shop.holds("gift_card_liability"), -5_000);
    let office = &shop.till.office;
    // The desk did not sell it, so it does not need the code.
    let hidden = code(office.code_of(ANA, &card(&order)));
    assert_eq!(hidden, Some(ProblemCode::NotFound));
    let gift = office.shows_code(BO, &card(&order));
    assert!(shop.till.act(CY, &gift).is_ok());
    assert_eq!(office.credit_left(CY), 5_000);
}

#[test]
fn a_website_sells_none_for_credit() {
    let shop = Shop::open(&[]);
    let office = &shop.till.office;
    office.lists_the_website();
    assert!(office.gives_credit(BO, 10_000).is_ok());
    let wanted = StartCheckout {
        use_credit: true,
        ..wants(&shop, Some(5_000))
    };
    let refused = office.act_on_site(BO, &wanted);
    assert_eq!(code(refused), Some(ProblemCode::OnOurPagesOnly));
    assert_eq!(office.credit_left(BO), 10_000);
    assert!(shop.till.act(BO, &wanted).is_ok());
}

#[test]
fn a_card_is_good_again_when_its_money_does_not_arrive() {
    let shop = Shop::open(&[]);
    let order = bought(&shop);
    let state = || {
        let asked = format!("order_id={}", order.order_id);
        card(&read(shop.till.asks::<GetOrder>(ANA, &asked))).state
    };
    shop.till.stripe.takes_time();
    assert!(shop.till.act(ANA, &back(&order, 0, 5_000)).is_ok());
    assert_eq!(state(), GiftCardState::Void);
    shop.waits(minutes(5));
    shop.till.stripe.settles("failed");
    shop.waits(minutes(20));
    assert_eq!(state(), GiftCardState::Active);
    assert_eq!(shop.holds("gift_card_liability"), -5_000);
}
