//! A course bought with a card. Its places may be gone by the time the money is there.

use openmind_contract::checkout::Checkout;
use openmind_contract::sales::{DeskPayment, DeskTender, OrderInfo, PaySale, SaleLine};
use openmind_core::id::Order;
use openmind_core::payment::PaymentFailure;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::booking::EVE;
use super::super::courses::{Course, another, joining};
use super::super::sales::counted::{COUNTED, bo_sees_a_test, booked};
use super::buying::{PAID, Shop, minutes, over, stands};
use super::*;

const PLACES: &str = "SELECT count(*) AS n FROM bookings WHERE state = 'booked'";
const BY_THE_BUYER: &str =
    "SELECT count(*) AS n FROM bookings WHERE source = 'client' AND booked_by = person_id";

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
    assert_eq!(shop.till.office.studio.count(BY_THE_BUYER), 4);
}

/// The page is closed, and the job hears of the money first.
#[test]
fn the_buyer_is_the_one_who_booked_whoever_hears_of_the_money() {
    let shop = sells(Course::open());
    shop.starts();
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.waits(minutes(3));
    assert_eq!(shop.till.office.studio.count(BY_THE_BUYER), 4);
}

/// Four classes, but one decision, and the same whoever hears of the money.
#[test]
fn a_course_counts_once_in_a_test_on_a_flag() {
    for page_is_open in [true, false] {
        let shop = sells(Course::open());
        // Bo teaches here, and staff do not count.
        let no_role = "DELETE FROM role_grants WHERE person_id = 'per_00000000020000000000000000'";
        shop.till.office.studio.script(no_role);
        bo_sees_a_test(&shop.till.office, &booked());
        let order = shop.starts();
        shop.till.works();
        assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
        if page_is_open {
            assert_eq!(stands(&shop.checks(&order)), PAID);
        } else {
            shop.waits(minutes(3));
        }
        assert_eq!(shop.till.office.studio.count(PLACES), 4);
        assert_eq!(shop.till.office.studio.count(COUNTED), 1, "{page_is_open}");
    }
}

#[test]
fn who_pays_after_the_last_place_went_has_the_money_back() {
    let course = Course::with(|wanted| wanted.places = 1.into());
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
fn courses_that_are_at_one_time_by_now_give_the_money_back() {
    let course = Course::open();
    let product_id = another(&course, &["2027-01-20"]);
    let shop = sells(course);
    let mut wants = shop.wants();
    wants.lines.push(SaleLine {
        product_id,
        quantity: 1,
        for_person_id: None,
        amount: None,
    });
    let checkout: Checkout = read(shop.till.act(BO, &wants));
    let order = checkout.order.order_id;
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.till.office.studio.script(
        "UPDATE sessions SET (starts_at, ends_at) = (SELECT starts_at, ends_at FROM sessions
           WHERE local_on = '2027-01-19') WHERE local_on = '2027-01-20'",
    );
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::SentBack));
    shop.waits(minutes(3));
    assert_eq!(shop.till.stripe.refunded(), 17_000);
    assert_eq!(shop.till.office.studio.count(PLACES), 0);
    assert_eq!((shop.passes(), shop.holds("deferred_revenue")), (0, 0));
}
