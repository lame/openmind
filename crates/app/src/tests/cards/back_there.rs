//! Staff pay money back in Stripe's own pages. It counts on the sale like what goes back here.

use std::collections::BTreeMap;

use openmind_core::import::ImportPart;
use openmind_core::money::Cents;
use openmind_core::order::BackTo;

use super::super::exports::{begins, field_names, list};
use super::super::office::{CY, wrong};
use super::super::products::cents;
use super::buying::{Shop, minutes};
use super::*;

const WAYS: [BackTo; 3] = [BackTo::Original, BackTo::Cash, BackTo::Credit];

impl Shop {
    fn refunded_at_stripe(&self) {
        self.till.stripe.refunds_by_hand("pi_000");
        let _ = self.reads();
    }

    /// The rows of a list to take along, with what its columns say.
    fn takes_along(&self, part: ImportPart) -> Vec<BTreeMap<String, String>> {
        let office = &self.till.office;
        let all = list(office, &begins(office), part);
        let names = field_names(&all);
        let rows = all.rows.into_iter();
        rows.map(|row| names.iter().cloned().zip(row).collect())
            .collect()
    }

    fn amounts(&self, part: ImportPart) -> Vec<String> {
        let rows = self.takes_along(part).into_iter();
        rows.map(|mut row| row.remove("amount").unwrap()).collect()
    }
}

#[test]
fn what_was_paid_back_at_stripe_is_not_paid_back_here_again() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    assert!(shop.pays_back(&order, 3_000, BackTo::Original).is_ok());
    shop.waits(minutes(2));
    shop.refunded_at_stripe();
    let payment = shop.payment(&order);
    assert_eq!(
        (payment.refunded, payment.paid_back_there),
        (cents(3_000), cents(7_000))
    );
    for way in WAYS {
        assert_eq!(wrong(shop.pays_back(&order, 1, way))[0].0, "amount");
    }
}

#[test]
fn our_own_refund_does_not_count_twice() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    assert!(shop.pays_back(&order, 3_000, BackTo::Original).is_ok());
    shop.waits(minutes(2));
    let _ = shop.reads();
    let payment = shop.payment(&order);
    assert_eq!(
        (payment.refunded, payment.paid_back_there),
        (cents(3_000), Cents::ZERO)
    );
    assert!(shop.pays_back(&order, 7_000, BackTo::Cash).is_ok());
}

#[test]
fn news_of_a_refund_has_the_balance_read_as_soon_as_it_can_be() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let _ = shop.reads();
    shop.till.stripe.refunds_by_hand("pi_000");
    let account = shop.till.account().unwrap().connection_id;
    let (signature, body) = shop.till.stripe.tells_of_refund("pi_000");
    shop.hears(account.as_str(), (&signature, &body));
    shop.waits(minutes(13));
    assert_eq!(shop.payment(&order).paid_back_there, cents(10_000));
}

#[test]
fn a_gift_card_that_was_paid_back_at_stripe_gives_no_credit() {
    let shop = Shop::open(&[]);
    let order = shop.buys_gift_card();
    let card = order.lines[0].gift_card.clone().unwrap();
    let gift = shop.till.office.shows_code(BO, &card);
    assert_eq!(shop.amounts(ImportPart::GiftCards), ["50.00"]);
    shop.refunded_at_stripe();
    let refused = shop.till.act(CY, &gift);
    assert_eq!(code(refused), Some(ProblemCode::GiftCardOver));
    assert_eq!(shop.amounts(ImportPart::GiftCards), Vec::<String>::new());
}

#[test]
fn credit_stands_still_for_what_went_back_at_stripe_and_was_taken_too() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    assert!(shop.pays_back(&order, 4_000, BackTo::Credit).is_ok());
    shop.till.stripe.refunds_by_hand("pi_000");
    shop.bank_moves(-1_000);
    // Stripe knows nothing of the credit, so it sent back all 10,000.
    assert_eq!(shop.credit_of(BO), (0, 4_000));
}

#[test]
fn the_lists_to_take_along_have_only_what_is_good() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let passes = || shop.takes_along(ImportPart::Passes).len();
    assert_eq!(passes(), 1);
    assert!(shop.pays_back(&order, 4_000, BackTo::Credit).is_ok());
    assert_eq!(shop.amounts(ImportPart::Credit), ["40.00"]);
    shop.bank_moves(-7_000);
    assert_eq!(shop.amounts(ImportPart::Credit), ["30.00"]);
    assert_eq!(passes(), 0);
    shop.bank_moves(-3_000);
    assert_eq!(shop.amounts(ImportPart::Credit), Vec::<String>::new());
    shop.bank_moves(10_000);
    assert_eq!(passes(), 1);
    assert_eq!(shop.amounts(ImportPart::Credit), ["40.00"]);
}
