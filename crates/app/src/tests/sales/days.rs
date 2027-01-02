//! The sales of a day, what each day brought in, and looking for one of them.

use openmind_contract::sales::{GetSalesDays, ListUnfinishedSales, SalesDays};

use super::rules::SECOND;
use super::*;

const HERE: &str = "studio_id=stu_00000000010000000000000000";
const NONE: [i64; 0] = [];

impl Till {
    fn listed(&self, more: &str) -> Vec<i64> {
        let asked = format!("{HERE}{more}");
        let orders: Orders = read(self.office.ask::<ListSales>(ANA, pairs(&asked)));
        orders.items.into_iter().map(|order| order.number).collect()
    }

    fn unfinished(&self) -> Vec<i64> {
        let orders = self.office.ask::<ListUnfinishedSales>(ANA, pairs(HERE));
        let orders: Orders = read(orders);
        orders.items.into_iter().map(|order| order.number).collect()
    }

    fn days(&self, from: &str, to: &str) -> Vec<(String, u32, i64, i64)> {
        let asked = format!("{HERE}&from={from}&to={to}");
        let days: SalesDays = read(self.office.ask::<GetSalesDays>(ANA, pairs(&asked)));
        let days = days.items.into_iter();
        days.map(|one| {
            assert_eq!(one.currency, "USD");
            (
                one.day.to_string(),
                one.sales,
                one.total.get(),
                one.paid_back.get(),
            )
        })
        .collect()
    }
}

/// What the directory keeps of Cy, whose phone is in the area 305.
const WORDS: &str = "
    INSERT INTO person_words (word, person_id) VALUES
      ('bo', 'per_00000000020000000000000000'), ('eng', 'per_00000000020000000000000000'),
      ('cy', 'per_00000000030000000000000000'), ('fox', 'per_00000000030000000000000000'),
      ('13055550104', 'per_00000000030000000000000000'),
      ('3055550104', 'per_00000000030000000000000000'),
      ('5550104', 'per_00000000030000000000000000'), ('0104', 'per_00000000030000000000000000');";

/// Sale 1 a minute before midnight of 4 January in New York, sale 2 a minute after it, and sale 3 at noon
/// of the 5th. Sale 2 was paid last, as a bill may be.
const PAID: &str = "
    UPDATE orders SET paid_at = unixepoch('2027-01-05 04:59:00') * 1000 WHERE number = 1;
    UPDATE orders SET paid_at = unixepoch('2027-01-05 22:00:00') * 1000 WHERE number = 2;
    UPDATE orders SET paid_at = unixepoch('2027-01-05 05:01:00') * 1000 WHERE number = 3;";

fn three_sales() -> Till {
    let till = Till::open();
    for quantity in 1..=3 {
        till.sells(vec![line(&till.mat, quantity)]);
    }
    till.office.studio.script(PAID);
    till
}

#[test]
fn a_day_begins_at_midnight_of_the_studio_and_shows_what_was_paid_last_first() {
    let till = three_sales();
    assert_eq!(till.listed("&on=2027-01-05"), [2, 3]);
    assert_eq!(till.listed("&on=2027-01-05&below=2"), [3]);
    assert_eq!(till.listed("&on=2027-01-05&below=3"), NONE);
    assert_eq!(till.listed("&on=2027-01-04"), [1]);
    assert_eq!(till.listed("&on=2027-01-06"), NONE);
}

#[test]
fn each_day_says_what_it_brought_in_and_what_went_back() {
    let till = three_sales();
    let first = "2027-01-04".to_owned();
    assert_eq!(
        till.days("2027-01-01", "2027-01-31"),
        [
            ("2027-01-05".to_owned(), 2, 16_500, 0),
            (first.clone(), 1, 3_300, 0)
        ]
    );
    assert_eq!(
        till.days("2027-01-04", "2027-01-04"),
        [(first, 1, 3_300, 0)]
    );

    // What goes back counts on its own day, also where nothing was sold, and not if it failed.
    let order = till.sells(vec![line(&till.mat, 1)]);
    till.refunds(&back(&order, 0, 1_000));
    till.refunds(&back(&order, 0, 500));
    till.office.studio.script(
        "UPDATE refunds SET created_at = unixepoch('2027-02-02 12:00:00') * 1000;
         UPDATE refunds SET state = 'failed' WHERE amount_cents = 500;",
    );
    let february = till.days("2027-02-01", "2027-02-28");
    assert_eq!(february, [("2027-02-02".to_owned(), 0, 0, 1_000)]);
}

#[test]
fn more_than_a_month_at_once_is_refused() {
    let till = Till::open();
    let asked = format!("{HERE}&from=2027-01-01&to=2027-02-01");
    let refused = till.office.ask::<GetSalesDays>(ANA, pairs(&asked));
    assert_eq!(wrong(refused), [("to".to_owned(), FieldCode::WrongForm)]);
    for asked in ["&on=2027-13-01", "&on=2027-01-05&search=bo"] {
        let refused = till
            .office
            .ask::<ListSales>(ANA, pairs(&format!("{HERE}{asked}")));
        assert_eq!(wrong(refused), [("on".to_owned(), FieldCode::WrongForm)]);
    }
}

#[test]
fn a_sale_is_found_by_its_number_or_by_who_bought_it() {
    let till = three_sales();
    let for_cy = StartSale {
        buyer_id: Some(id(CY)),
        ..cart(vec![line(&till.mat, 1)])
    };
    let order = till.starts(&for_cy);
    till.starts(&for_cy);
    assert!(till.pays(&order.order_id, vec![cash(3_300)]).is_ok());
    till.office.studio.script(WORDS);
    for (typed, found) in [
        // Cy's other sale is not paid.
        ("Fox", &[4][..]),
        ("bo en", &[3, 2, 1]),
        ("bo fox", &[]),
        ("bo&below=3", &[2, 1]),
        ("2", &[2]),
        ("%23 2", &[2]),
        ("5", &[]),
        ("x", &[]),
        ("", &[]),
    ] {
        assert_eq!(till.listed(&format!("&search={typed}")), found, "{typed}");
    }
}

#[test]
fn a_short_number_is_that_of_a_sale_and_a_long_one_a_phone_number() {
    let till = three_sales();
    till.office.studio.script(WORDS);
    till.office.studio.script(
        "UPDATE orders SET buyer_id = 'per_00000000030000000000000000' WHERE number = 3;
         UPDATE orders SET number = 305 WHERE number = 1;",
    );
    assert_eq!(till.listed("&search=305"), [305], "and nobody from there");
    for phone in ["3055550104", "(305) 555-0104", "555-0104"] {
        assert_eq!(till.listed(&format!("&search={phone}")), [3], "{phone}");
    }
    for number in ["%233055550104", "%2399999999999999999999", "%23", "0104"] {
        assert_eq!(till.listed(&format!("&search={number}")), NONE, "{number}");
    }
    assert_eq!(till.listed("&search=305&below=305"), NONE);
}

#[test]
fn nothing_of_another_studio_is_listed_found_or_counted() {
    let till = three_sales();
    till.office.studio.script(SECOND);
    till.office.studio.script(WORDS);
    till.office
        .studio
        .script("UPDATE orders SET studio_id = 'stu_00000000020000000000000000' WHERE number = 2;");
    assert_eq!(till.listed("&on=2027-01-05"), [3]);
    assert_eq!(till.listed("&search=bo"), [3, 1]);
    assert_eq!(till.listed("&search=2"), NONE);
    assert_eq!(
        till.days("2027-01-05", "2027-01-05"),
        [("2027-01-05".to_owned(), 1, 9_900, 0)]
    );
}

#[test]
fn two_sales_of_the_same_moment_are_each_on_one_page() {
    let till = three_sales();
    till.office
        .studio
        .script("UPDATE orders SET paid_at = unixepoch('2027-01-05 12:00:00') * 1000;");
    assert_eq!(till.listed("&on=2027-01-05"), [3, 2, 1]);
    assert_eq!(till.listed("&on=2027-01-05&below=3"), [2, 1]);
    assert_eq!(till.listed("&on=2027-01-05&below=2"), [1]);
}

#[test]
fn the_day_on_which_the_clock_changes_ends_at_its_own_midnight() {
    let till = three_sales();
    till.office.studio.script(
        "UPDATE orders SET paid_at = unixepoch('2027-03-14 05:00:00') * 1000 WHERE number = 1;
         UPDATE orders SET paid_at = unixepoch('2027-03-15 03:59:00') * 1000 WHERE number = 2;
         UPDATE orders SET paid_at = unixepoch('2027-03-15 04:00:00') * 1000 WHERE number = 3;",
    );
    assert_eq!(till.listed("&on=2027-03-14"), [2, 1]);
    assert_eq!(till.listed("&on=2027-03-15"), [3]);
}

#[test]
fn money_that_came_too_late_and_went_back_is_no_refund_of_a_sale() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.mat, 1)]);
    till.refunds(&back(&order, 0, 1_000));
    till.office.studio.script(
        "UPDATE refunds SET created_at = unixepoch('2027-02-02 12:00:00') * 1000;
         UPDATE payments SET failure = 'sent_back';",
    );
    assert_eq!(till.days("2027-02-01", "2027-02-28").len(), 0);
    till.office
        .studio
        .script("UPDATE payments SET failure = NULL;");
}

#[test]
fn what_was_begun_at_the_desk_waits_to_be_paid_for_half_an_hour() {
    let till = Till::open();
    let cart = cart(vec![line(&till.mat, 1)]);
    let [first, second, third] = [(); 3].map(|()| till.starts(&cart));
    assert_eq!(
        till.unfinished(),
        [third.number, second.number, first.number]
    );
    assert!(till.pays(&first.order_id, vec![cash(3_300)]).is_ok());
    let order_id = second.order_id;
    assert!(till.office.act(ANA, &DropSale { order_id }).is_ok());
    assert_eq!(till.unfinished(), [third.number]);
    // A card that was not taken can be followed by cash.
    till.office
        .studio
        .script("UPDATE orders SET state = 'awaiting_payment' WHERE number = 3;");
    assert_eq!(till.unfinished(), [third.number]);
    till.office
        .studio
        .script("UPDATE orders SET expires_at = 0 WHERE number = 3;");
    assert_eq!(till.unfinished(), NONE);
    // While a card may still go through, nobody should take the money twice.
    till.office.studio.script(
        "INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents, fee_cents,
           platform_fee_base_cents, platform_fee_cents, state, attempt, idempotency_key, created_at)
         SELECT 'pay_00000000090000000000000000', order_id, merchant_id, 'card', total_cents, 0, 0, 0,
           'processing', 1, 'k', 0 FROM orders WHERE number = 3;",
    );
    assert_eq!(till.unfinished(), [third.number]);
    // No card payment takes so long, so something else is wrong with this one.
    till.office
        .studio
        .script("UPDATE orders SET created_at = created_at - 32 * 86400000 WHERE number = 3;");
    assert_eq!(till.unfinished(), NONE);
    till.office
        .studio
        .script("UPDATE orders SET created_at = created_at + 32 * 86400000 WHERE number = 3;");
    // A bill is no sale that someone left.
    till.office
        .studio
        .script("UPDATE orders SET channel = 'billing' WHERE number = 3;");
    assert_eq!(till.unfinished(), NONE);
    // The books are counted at the end, and know of no bill.
    till.office
        .studio
        .script("UPDATE orders SET channel = 'desk' WHERE number = 3;");
}
