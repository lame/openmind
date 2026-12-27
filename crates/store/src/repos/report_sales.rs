//! What reports count of the money.
//!
//! In the statements about orders `?1` are the studios with their days, as moments of their clocks.
//! What was brought over from another system was sold there.

use jiff::Timestamp;
use openmind_core::id::Id;
use openmind_core::report::SalesBehind;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::report_sales::{
    OpenFor, OrderBehindRow, OrdersBehind, OrdersPaid, ReportSalesRepo, SoldRow, WorthRow,
};
use openmind_ports::repos::reports::Asked;

use super::SqlRepos;
use crate::columns::{as_json, at, cents, first, maybe_parsed, number, parsed, time};

macro_rules! spans {
    () => {
        "WITH span AS MATERIALIZED (
           SELECT value ->> '$[0]' AS studio_id, value ->> '$[1]' AS since, value ->> '$[2]' AS before
           FROM json_each(?1)),
         paid AS (
           SELECT o.* FROM span CROSS JOIN orders AS o ON o.studio_id = span.studio_id
             AND o.paid_at >= span.since AND o.paid_at < span.before
           WHERE o.channel <> 'import' AND o.state <> 'void'),
         sold AS (
           SELECT paid.order_id, paid.paid_at AS at, l.product_id, p.kind = 'gift_card' AS is_gift_card,
             l.quantity, l.total_cents - l.tax_cents AS sold_cents, l.discount_cents
           FROM paid JOIN order_lines AS l USING (order_id) JOIN products AS p USING (product_id)),
         back AS (
           SELECT l.order_id, r.created_at AS at, l.product_id, p.kind = 'gift_card' AS is_gift_card,
             t.unearned_cents + t.earned_cents AS back_cents
           FROM refunds AS r JOIN refund_parts AS t USING (refund_id)
             JOIN order_lines AS l USING (order_line_id) JOIN products AS p USING (product_id)
             JOIN orders AS o USING (order_id) JOIN span ON span.studio_id = o.studio_id
           WHERE r.state <> 'failed' AND r.created_at >= (SELECT min(since) FROM span)
             AND r.created_at < (SELECT max(before) FROM span)
             AND r.created_at >= span.since AND r.created_at < span.before) "
    };
}

const PAID: &str = concat!(
    spans!(),
    "SELECT count(*) AS orders, coalesce(sum(tip_cents), 0) AS tips,
       coalesce(sum(tax_cents), 0) AS tax FROM paid"
);

const SOLD: &str = concat!(
    spans!(),
    "SELECT product_id, is_gift_card, sum(quantity) AS quantity, sum(sold_cents) AS sold_cents,
       sum(discount_cents) AS discount_cents, sum(back_cents) AS back_cents
     FROM (
       SELECT product_id, is_gift_card, quantity, sold_cents, discount_cents, 0 AS back_cents
       FROM sold
       UNION ALL SELECT product_id, is_gift_card, 0, 0, 0, back_cents FROM back)
     GROUP BY product_id ORDER BY product_id"
);

/// `?1` are the studios, `?2` to `?3` the days, and `?4` is now. A visit that a pass got back is
/// worth nothing: its value was taken back too. What is paid after a deposit gives no pass, so it is
/// added from its own order.
const WORTH: &str = "
    WITH over AS MATERIALIZED (
      SELECT session_id, service_id, appointment_option_id IS NOT NULL AS is_private FROM sessions
      WHERE studio_id IN (SELECT value FROM json_each(?1)) AND local_on BETWEEN ?2 AND ?3
        AND ends_at <= ?4),
    worth AS (
      SELECT over.session_id, over.service_id, u.value_cents AS cents
      FROM over JOIN bookings USING (session_id) JOIN entitlement_uses AS u USING (booking_id)
      UNION ALL SELECT over.session_id, over.service_id, l.total_cents - l.tax_cents
      FROM over JOIN bookings USING (session_id) JOIN booking_orders AS r USING (booking_id)
        JOIN orders AS o USING (order_id) JOIN order_lines AS l USING (order_id)
      WHERE over.is_private AND r.part = 'rest' AND o.paid_at IS NOT NULL AND o.state <> 'void')
    SELECT service_id, (SELECT t.person_id FROM session_staff AS t
        WHERE t.session_id = worth.session_id AND t.duty = 'lead') AS instructor_id,
      sum(cents) AS worth_cents
    FROM worth GROUP BY service_id, instructor_id HAVING worth_cents <> 0
    ORDER BY service_id, instructor_id";

/// One page of orders, from a statement with an amount for each. `?2` is the product, `?3` the number
/// of the last order of the page before, and `?4` how many.
macro_rules! orders {
    ($amount:literal, $from:literal, $which:literal) => {
        concat!(
            spans!(),
            "SELECT o.order_id, o.number, o.studio_id, p.person_id, p.given_name, p.family_name,
               x.amount_cents, x.at
             FROM (SELECT order_id, sum(",
            $amount,
            ") AS amount_cents, max(at) AS at FROM ",
            $from,
            " WHERE ",
            $which,
            " AND (?2 IS NULL OR product_id = ?2) GROUP BY order_id) AS x
               JOIN orders AS o USING (order_id) LEFT JOIN people AS p ON p.person_id = o.buyer_id
             WHERE x.amount_cents <> 0 AND (?3 IS NULL OR o.number < ?3)
             ORDER BY o.number DESC LIMIT ?4"
        )
    };
}

fn statement(number: SalesBehind) -> &'static str {
    match number {
        SalesBehind::Sold => orders!("sold_cents", "sold", "NOT is_gift_card"),
        SalesBehind::Discounts => orders!("discount_cents", "sold", "1"),
        SalesBehind::GiftCards => orders!("sold_cents", "sold", "is_gift_card"),
        SalesBehind::Tips => orders!(
            "tip_cents",
            "(SELECT order_id, tip_cents, paid_at AS at, NULL AS product_id FROM paid)",
            "1"
        ),
        SalesBehind::Refunded => orders!("back_cents", "back", "NOT is_gift_card"),
    }
}

fn spans(spans: &[OpenFor]) -> Result<SqlValue, DbFault> {
    let ms = Timestamp::as_millisecond;
    let spans = spans.iter();
    let spans = spans.map(|one| (one.studio.as_str(), ms(one.since), ms(one.before)));
    as_json(&spans.collect::<Vec<_>>())
}

fn sold(row: &dyn Row) -> Result<SoldRow, DbFault> {
    Ok(SoldRow {
        product: parsed(row, "product_id")?,
        is_gift_card: row.int("is_gift_card")? != 0,
        count: number(row, "quantity")?,
        sold: cents(row, "sold_cents")?,
        discounts: cents(row, "discount_cents")?,
        refunded: cents(row, "back_cents")?,
    })
}

fn order(row: &dyn Row) -> Result<OrderBehindRow, DbFault> {
    let buyer = match row.maybe_text("person_id")? {
        Some(_) => Some(PersonName {
            given: row.text("given_name")?,
            family: row.text("family_name")?,
        }),
        None => None,
    };
    Ok(OrderBehindRow {
        order: parsed(row, "order_id")?,
        number: number(row, "number")?,
        studio: parsed(row, "studio_id")?,
        buyer,
        amount: cents(row, "amount_cents")?,
        at: time(row, "at")?,
    })
}

impl<S: Sql> ReportSalesRepo for SqlRepos<'_, S> {
    fn paid(&self, asked: &[OpenFor]) -> Result<OrdersPaid, DbFault> {
        let found = self.0.rows(PAID, &[spans(asked)?], |row| {
            Ok(OrdersPaid {
                orders: number(row, "orders")?,
                tips: cents(row, "tips")?,
                tax: cents(row, "tax")?,
            })
        })?;
        Ok(first(found).unwrap_or_default())
    }

    fn sold(&self, asked: &[OpenFor]) -> Result<Vec<SoldRow>, DbFault> {
        self.0.rows(SOLD, &[spans(asked)?], sold)
    }

    fn worth(&self, asked: Asked<'_>) -> Result<Vec<WorthRow>, DbFault> {
        let given = [
            as_json(asked.studios)?,
            SqlValue::Text(asked.days.from().to_string()),
            SqlValue::Text(asked.days.until().to_string()),
            at(asked.now),
        ];
        self.0.rows(WORTH, &given, |row| {
            Ok(WorthRow {
                service: parsed(row, "service_id")?,
                instructor: maybe_parsed(row, "instructor_id")?,
                worth: cents(row, "worth_cents")?,
            })
        })
    }

    fn orders_behind(
        &self,
        asked: &[OpenFor],
        behind: OrdersBehind<'_>,
    ) -> Result<Vec<OrderBehindRow>, DbFault> {
        let given = [
            spans(asked)?,
            behind.product.map(Id::as_str).into(),
            behind.below.map(i64::from).into(),
            i64::from(behind.most).into(),
        ];
        self.0.rows(statement(behind.number), &given, order)
    }
}
