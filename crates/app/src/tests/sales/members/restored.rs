//! A month that was paid back stays paid back after a restore.

use super::*;

fn ends(order: &OrderInfo, amount: i64) -> RefundOrder {
    RefundOrder {
        after: AfterRefund::Ends,
        ..back(order, 0, amount)
    }
}

type Pays = fn(&OrderInfo, i64) -> RefundOrder;

/// The days between the copy and the refund were income, and the copy does not know them.
#[test]
fn a_month_that_was_paid_back_is_worth_what_is_left() {
    let cases: [(i64, Pays); 3] = [
        (11_000, ends),
        (9_900, ends),
        (5_500, |order: &OrderInfo, amount| back(order, 0, amount)),
    ];
    for (amount, refund) in cases {
        let mut club = Club::open(monthly());
        let order = club.till.sells(vec![line(&club.month, 1)]);
        club.on("2027-01-10");
        let copy = club.till.office.studio.copy(club.till.office.now);
        club.on("2027-01-15");
        club.till.refunds(&refund(&order, amount));
        let office = &club.till.office;
        let safety = office.studio.copy(office.now);
        let worth = "SELECT amount_cents AS n FROM billing_periods";
        let now = office.studio.count(worth);
        // As often as it comes back, it is worth the same.
        for _ in 0..3 {
            office.studio.put_back(&copy, office.now);
            office.restored_whole();
        }
        office.studio.put_back(&safety, office.now);
        office.restored_whole();
        assert_eq!(office.studio.count(worth), now);
        let more = club.till.office.act(ANA, &back(&order, 0, 11_001 - amount));
        assert_eq!(wrong(more)[0].0, "amount");
    }
}
