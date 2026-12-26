//! A course bought with a card. Its places may be gone by the time the money is there.

use openmind_contract::checkout::Checkout;
use openmind_contract::sales::{DeskPayment, DeskTender, OrderInfo, PaySale, SaleLine};
use openmind_core::id::Order;
use openmind_core::payment::PaymentFailure;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::booking::EVE;
use super::super::courses::{Course, another, joining};
use super::buying::{PAID, Shop, minutes, over, stands};
use super::*;

const PLACES: &str = "SELECT count(*) AS n FROM bookings WHERE state = 'booked'";

fn sells(course: Course) -> Shop {
    Shop::of(course.desk.classes.office, course.product)
}

fn is_over_and_paid_back(shop: &Shop, order: &Id<Order>) {
    shop.waits(minutes(3));
    assert_eq!(stands(&shop.checks(order)), over(PaymentFailure::SentBack));
    assert_eq!(shop.till.stripe.refunded(), 12_000);
    assert_eq!(shop.holds("provider_clearing"), 0);
}

#[test]
fn a_course_is_joined_once_the_card_paid() {
    let shop = sells(Course::open());
    let order = shop.starts();
    shop.till.works();
    assert_eq!(shop.till.office.studio.count(PLACES), 0);
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    assert_eq!(stands(&shop.checks(&order)), PAID);
    assert_eq!(shop.till.office.studio.count(PLACES), 4);
}

#[test]
fn who_pays_after_the_last_place_went_has_the_money_back() {
    let course = Course::with(|wanted| wanted.places = 1);
    let at_the_desk = joining(&course, EVE, &[EVE]);
    let shop = sells(course);
    let order = shop.starts();
    shop.till.works();
    let sale: OrderInfo = read(shop.till.act(ANA, &at_the_desk));
    let by_cash = PaySale {
        order_id: sale.order_id,
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: sale.total,
        }],
    };
    assert!(shop.till.act(ANA, &by_cash).is_ok());
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let late = shop.checks(&order);
    assert_eq!(stands(&late), over(PaymentFailure::SentBack));
    is_over_and_paid_back(&shop, &order);
    assert_eq!(shop.till.office.studio.count(PLACES), 4);
}

/// Each course has a place for Bo, but no longer both.
#[test]
fn what_only_shows_while_it_is_given_gives_the_money_back_too() {
    let course = Course::open();
    let product_id = another(&course, &["2027-01-20"]);
    let shop = sells(course);
    let mut wants = shop.wants();
    wants.lines.push(SaleLine {
        product_id,
        quantity: 1,
        for_person_id: None,
    });
    let checkout: Checkout = read(shop.till.act(BO, &wants));
    let order = checkout.order.order_id;
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.till.office.studio.script(
        "UPDATE sessions SET (starts_at, ends_at) = (SELECT starts_at, ends_at FROM sessions
           WHERE local_on = '2027-01-19') WHERE local_on = '2027-01-20'",
    );
    shop.waits(minutes(3));
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::SentBack));
    assert_eq!(shop.till.stripe.refunded(), 17_000);
    assert_eq!(shop.till.office.studio.count(PLACES), 0);
    assert_eq!((shop.passes(), shop.holds("deferred_revenue")), (0, 0));
}
