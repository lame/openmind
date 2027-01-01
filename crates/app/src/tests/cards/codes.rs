//! Paying less on the web with a code.

use openmind_contract::checkout::{Checkout, StartCheckout};
use openmind_contract::discounts::{CodeOff, DiscountPlan};
use openmind_core::order::OrderState;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::discounts::ten_percent;
use super::super::products::cents;
use super::buying::{Shop, membership, minutes};
use super::*;

fn with_code(shop: &Shop, code: &str) -> Outcome {
    let wanted = StartCheckout {
        code: Some(code.to_owned().into()),
        ..shop.wants()
    };
    shop.till.act(BO, &wanted)
}

#[test]
fn a_client_pays_what_is_left_after_the_code() {
    let shop = Shop::open(&[]);
    let _ = shop.till.office.makes(ten_percent()).unwrap();
    let unknown = refused(with_code(&shop, "WINTER"));
    assert_eq!(unknown, ProblemCode::UnknownDiscount);
    let begun: Checkout = read(with_code(&shop, "summer-10"));
    assert_eq!(begun.order.total.get(), 9_000);
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.waits(minutes(6));
    assert_eq!((shop.taken(), shop.passes()), (9_000, 1));
    // The books know what the pass is worth now.
    assert_eq!(shop.holds("deferred_revenue"), -9_000);
}

#[test]
fn a_code_for_everything_needs_no_card() {
    let shop = Shop::open(&[]);
    let plan = DiscountPlan {
        off: CodeOff::Percent { bps: 10_000.into() },
        most_each: Some(1.into()),
        ..ten_percent()
    };
    let _ = shop.till.office.makes(plan).unwrap();
    let done: Checkout = read(with_code(&shop, "SUMMER-10"));
    assert_eq!((done.order.state, done.payment), (OrderState::Paid, None));
    assert_eq!((shop.passes(), shop.taken()), (1, 0));
    let again = refused(with_code(&shop, "SUMMER-10"));
    assert_eq!(again, ProblemCode::DiscountUsed);
}

#[test]
fn a_code_for_everything_gives_one_thing_and_no_membership() {
    let shop = Shop::open(&[]);
    let member = shop.till.office.sells(&membership());
    let plan = DiscountPlan {
        off: CodeOff::Amount {
            amount: cents(1_000_000),
        },
        most_each: Some(1.into()),
        ..ten_percent()
    };
    let _ = shop.till.office.makes(plan).unwrap();
    let wants = |change: &dyn Fn(&mut StartCheckout)| {
        let mut wanted = StartCheckout {
            code: Some("SUMMER-10".into()),
            ..shop.wants()
        };
        change(&mut wanted);
        shop.till.act(BO, &wanted)
    };
    let two = wants(&|wanted| wanted.lines[0].quantity = 2);
    let lines = wants(&|wanted| wanted.lines.push(wanted.lines[0].clone()));
    let joined = wants(&|wanted| wanted.lines[0].product_id = member.clone());
    for no in [two, lines, joined] {
        assert_eq!(refused(no), ProblemCode::DiscountNotForThis);
    }
    // None of them used the code up.
    let done: Checkout = read(wants(&|_| ()));
    assert_eq!((done.order.state, shop.passes()), (OrderState::Paid, 1));
}
