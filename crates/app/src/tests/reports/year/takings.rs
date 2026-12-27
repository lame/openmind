//! The money of the year, for a second count.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::reports::{GetSalesReport, ListReportSales, ReportSales, SalesReport};
use openmind_core::id::{Order, OrderLine, Payment, Product, Refund};
use openmind_core::money::Cents;

use super::*;

/// The last one is a gift card.
const PRODUCTS: [u8; 3] = [10, 21, 22];
const GIFT: u8 = 22;

struct Bought {
    product: u8,
    count: i64,
    /// With tax.
    total: i64,
    tax: i64,
    discount: i64,
    back: Option<Back>,
}

struct Back {
    when: (Date, i8),
    /// Of what was still to come, and of what was earned.
    parts: (i64, i64),
    has_failed: bool,
}

pub struct Sale {
    studio: u8,
    when: (Date, i8),
    lines: Vec<Bought>,
    tip: i64,
    channel: &'static str,
    state: &'static str,
}

fn moment((day, hour): (Date, i8)) -> Timestamp {
    let zone: openmind_core::zone::Zone = "America/New_York".parse().unwrap();
    zone.end_at(day, jiff::civil::time(hour, 30, 0, 0)).unwrap()
}

fn amount(dice: &mut Dice, most: u64) -> i64 {
    i64::try_from(dice.below(most)).unwrap()
}

/// Close to midnight, a day in Greenwich is another one.
fn when(dice: &mut Dice) -> (Date, i8) {
    (dice.day(), dice.pick([0, 12, 23]))
}

fn bought(dice: &mut Dice, product: u8) -> Bought {
    let tax = amount(dice, 300);
    Bought {
        product,
        count: amount(dice, 3).saturating_add(1),
        total: amount(dice, 9_000).saturating_add(tax),
        tax,
        discount: dice.pick([0, 0, 500]),
        back: (dice.below(4) == 0).then(|| Back {
            when: when(dice),
            parts: (amount(dice, 100), amount(dice, 100)),
            has_failed: dice.below(4) == 0,
        }),
    }
}

pub fn made_up_sales(dice: &mut Dice) -> Vec<Sale> {
    let sales = (0..400).map(|_| Sale {
        studio: dice.pick(STUDIOS),
        when: when(dice),
        lines: PRODUCTS
            .into_iter()
            .filter(|_| dice.below(2) == 0)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|product| bought(dice, product))
            .collect(),
        tip: dice.pick([0, 0, 200]),
        channel: dice.pick(["desk", "web", "billing", "import"]),
        state: dice.pick(["paid", "paid", "part_refunded", "void"]),
    });
    sales.collect()
}

fn write_sale(tx: &impl Sql, number: u64, sale: &Sale) -> Result<(), DbFault> {
    let (order, payment) = (numbered::<Order>(number), numbered::<Payment>(number));
    tx.run(
        "INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
           subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, paid_at, version)
         VALUES (?, ?, 'mer_00000000010000000000000000', ?, ?, ?, ?, 'USD', 0, 0, ?, ?, 0, 0, ?, 1)",
        &[
            text(order.as_str()),
            i64::try_from(number).unwrap().into(),
            text(id::<openmind_core::id::Studio>(sale.studio).as_str()),
            text(numbered::<Person>(CLIENTS_FROM).as_str()),
            text(sale.channel),
            text(sale.state),
            sale.lines.iter().map(|line| line.tax).sum::<i64>().into(),
            sale.tip.into(),
            moment(sale.when).as_millisecond().into(),
        ],
    )?;
    tx.run(
        "INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
           platform_fee_base_cents, state, attempt, idempotency_key, created_at)
         VALUES (?1, ?2, 'mer_00000000010000000000000000', 'cash', 1000000, 0, 'succeeded', 1, ?1, 0)",
        &[text(payment.as_str()), text(order.as_str())],
    )?;
    for (place, line) in (0..).zip(&sale.lines) {
        let id = number.saturating_mul(10).saturating_add(place);
        tx.run(
            "INSERT INTO order_lines (order_line_id, order_id, product_id, quantity, unit_cents,
               discount_cents, tax_cents, total_cents, fulfil_json) VALUES (?, ?, ?, ?, 0, ?, ?, ?, '{}')",
            &[
                text(numbered::<OrderLine>(id).as_str()),
                text(order.as_str()),
                text(self::id::<Product>(line.product).as_str()),
                line.count.into(),
                line.discount.into(),
                line.tax.into(),
                line.total.into(),
            ],
        )?;
        if let Some(back) = &line.back {
            write_back(tx, id, &payment, back)?;
        }
    }
    Ok(())
}

fn write_back(
    tx: &impl Sql,
    number: u64,
    payment: &Id<Payment>,
    back: &Back,
) -> Result<(), DbFault> {
    let refund = numbered::<Refund>(number);
    let state = if back.has_failed {
        "failed"
    } else {
        "succeeded"
    };
    tx.run(
        "INSERT INTO refunds (refund_id, payment_id, amount_cents, destination, state, reason,
           idempotency_key, created_at) VALUES (?1, ?2, 1, 'cash', ?3, '', ?1, ?4)",
        &[
            text(refund.as_str()),
            text(payment.as_str()),
            text(state),
            moment(back.when).as_millisecond().into(),
        ],
    )?;
    tx.run(
        "INSERT INTO refund_parts VALUES (?, ?, 7, ?, ?)",
        &[
            text(refund.as_str()),
            text(numbered::<OrderLine>(number).as_str()),
            back.parts.0.into(),
            back.parts.1.into(),
        ],
    )?;
    Ok(())
}

pub fn write_sales(tx: &impl Sql, year: &Year) -> Result<(), DbFault> {
    for (number, kind) in [(21, "retail"), (GIFT, "gift_card")] {
        tx.run(
            "INSERT INTO products VALUES (?, 'mer_00000000010000000000000000', ?, '{}', '{}', 'none',
               NULL, NULL, 1, 1, NULL)",
            &[text(id::<Product>(number).as_str()), text(kind)],
        )?;
    }
    for (number, sale) in (1_u64..).zip(&year.sales) {
        write_sale(tx, number, sale)?;
    }
    Ok(())
}

/// What a page of orders shows, by the kind of number.
#[derive(Default, PartialEq, Eq, Debug)]
struct Money {
    orders: i64,
    sold: i64,
    discounts: i64,
    gift_cards: i64,
    refunded: i64,
    tips: i64,
    tax: i64,
    worth: i64,
}

fn add(sum: &mut i64, more: i64) {
    *sum = sum.checked_add(more).unwrap();
}

impl Money {
    fn sells(&mut self, sale: &Sale) {
        add(&mut self.orders, 1);
        add(&mut self.tips, sale.tip);
        for line in &sale.lines {
            let price = line.total.checked_sub(line.tax).unwrap();
            let is_gift = line.product == GIFT;
            add(
                if is_gift {
                    &mut self.gift_cards
                } else {
                    &mut self.sold
                },
                price,
            );
            add(&mut self.discounts, line.discount);
            add(&mut self.tax, line.tax);
        }
    }

    fn pays_back(&mut self, sale: &Sale, days: Days) {
        for line in sale.lines.iter().filter(|line| line.product != GIFT) {
            let back = line.back.iter();
            for back in back.filter(|back| has(days, back.when.0) && !back.has_failed) {
                add(&mut self.refunded, back.parts.0);
                add(&mut self.refunded, back.parts.1);
            }
        }
    }

    fn of(year: &Year, studios: &[u8], days: Days) -> Self {
        let mut money = Self::default();
        let sales = year.sales.iter();
        for sale in sales.filter(|sale| studios.contains(&sale.studio)) {
            if has(days, sale.when.0) && sale.channel != "import" && sale.state != "void" {
                money.sells(sale);
            }
            money.pays_back(sale, days);
        }
        for (number, pack) in (1_u64..).zip(&year.packs) {
            let lessons = pack.used.iter().map(|(lesson, _)| &year.lessons[*lesson]);
            let there =
                lessons.filter(|lesson| studios.contains(&lesson.studio) && has(days, lesson.day));
            for _ in there {
                add(&mut money.worth, worth(number));
            }
        }
        money
    }
}

/// The orders behind a number, page by page, and what they come to.
fn listed(office: &Office, number: &str, days: &str) -> i64 {
    let mut sum = 0;
    let mut below = String::new();
    loop {
        let asked = format!("number={number}&{days}{below}");
        let page: ReportSales = read(office.ask::<ListReportSales>(ANA, pairs(&asked)));
        for line in &page.items {
            add(&mut sum, line.amount.get());
        }
        match page.items.last().filter(|_| page.has_more) {
            Some(last) => below = format!("&below={}", last.number),
            None => return sum,
        }
    }
}

/// What the visits to each instructor's sessions were worth.
fn by_instructor(year: &Year, studios: &[u8], days: Days) -> BTreeMap<String, i64> {
    let mut worths = BTreeMap::new();
    for (number, pack) in (1_u64..).zip(&year.packs) {
        for lesson in pack.used.iter().map(|(lesson, _)| &year.lessons[*lesson]) {
            let is_asked = studios.contains(&lesson.studio) && has(days, lesson.day);
            if let Some(who) = lesson.instructor.filter(|_| is_asked) {
                let who = id::<Person>(who).to_string();
                add(worths.entry(who).or_default(), worth(number));
            }
        }
    }
    worths.retain(|_, worth| *worth != 0);
    worths
}

/// How many of each product, and what was taken off their price.
fn by_product(year: &Year, studios: &[u8], days: Days) -> BTreeMap<String, (i64, i64)> {
    let mut found = BTreeMap::new();
    let sales = year.sales.iter().filter(|sale| {
        let counts = sale.channel != "import" && sale.state != "void";
        counts && studios.contains(&sale.studio) && has(days, sale.when.0)
    });
    for line in sales.flat_map(|sale| &sale.lines) {
        let of: &mut (i64, i64) = found
            .entry(id::<Product>(line.product).to_string())
            .or_default();
        add(&mut of.0, line.count);
        add(&mut of.1, line.discount);
    }
    found.remove(id::<Product>(GIFT).as_str());
    found
}

fn all(amounts: impl Iterator<Item = Cents>) -> i64 {
    amounts.map(Cents::get).sum()
}

pub fn check_sales(year: &Year, office: &Office, studios: &[u8], days: Days) {
    let asked = asked_of(studios, days);
    let shown: SalesReport = read(office.ask::<GetSalesReport>(ANA, pairs(&asked)));
    let expected = Money::of(year, studios, days);
    let of = |sum: &openmind_contract::reports::SalesSum| Money {
        orders: i64::from(sum.orders),
        sold: sum.sold.get(),
        discounts: sum.discounts.get(),
        gift_cards: sum.gift_cards.get(),
        refunded: sum.refunded.get(),
        tips: sum.tips.get(),
        tax: sum.tax.get(),
        worth: sum.visits_worth.get(),
    };
    assert_eq!(of(&shown.total), expected, "{asked}");
    let before = Money::of(year, studios, days.before().unwrap());
    assert_eq!(of(&shown.before.sum), before, "before {asked}");
    let lines = &shown.by_product;
    assert_eq!(all(lines.iter().map(|line| line.sold)), expected.sold);
    assert_eq!(
        all(lines.iter().map(|line| line.refunded)),
        expected.refunded
    );
    assert_eq!(
        all(shown.by_service.iter().map(|line| line.worth)),
        expected.worth
    );
    let shown_by = shown.by_instructor.iter();
    let shown_by = shown_by.map(|line| (line.id.clone(), line.worth.get()));
    assert_eq!(
        shown_by.collect::<BTreeMap<_, _>>(),
        by_instructor(year, studios, days)
    );
    let sold = lines.iter().filter(|line| line.count > 0);
    let sold = sold.map(|line| {
        let of = (i64::from(line.count), line.discounts.get());
        (line.product_id.to_string(), of)
    });
    assert_eq!(
        sold.collect::<BTreeMap<_, _>>(),
        by_product(year, studios, days)
    );
    for (number, expected) in [
        ("sold", expected.sold),
        ("discounts", expected.discounts),
        ("gift_cards", expected.gift_cards),
        ("refunded", expected.refunded),
        ("tips", expected.tips),
    ] {
        assert_eq!(listed(office, number, &asked), expected, "{number} {asked}");
    }
}
