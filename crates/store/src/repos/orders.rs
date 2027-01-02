//! Orders, what was paid for them and what went back.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Booking, Id, Order, Pass, Person, Studio};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::orders::{
    BookingPart, GivenBack, Moved, OrderLineRow, OrderRepo, OrderRow, PaidVisit, PaymentRow,
    RefundRow, SettledDispute, SoldLine, Span, Wanted,
};
use serde::Deserialize;

use super::SqlRepos;
use super::back_there::paid_back_there;
use super::directory::range;
use crate::columns::{
    as_json, at, cents, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed,
    saved, time, word,
};

/// The largest number that every database here takes as it is.
const ABOVE_ALL: i64 = (1 << 53) - 1;

macro_rules! orders {
    ($rest:literal) => {
        concat!(
            "SELECT order_id, number, merchant_id, studio_id, buyer_id, sold_by, channel, state,
               currency, subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents,
               expires_at, pay_by_on, created_at, paid_at, version FROM orders ",
            $rest
        )
    };
}

fn order(row: &dyn Row) -> Result<OrderRow, DbFault> {
    Ok(OrderRow {
        id: parsed(row, "order_id")?,
        number: row.int("number")?,
        merchant: parsed(row, "merchant_id")?,
        studio: parsed(row, "studio_id")?,
        buyer: maybe_parsed(row, "buyer_id")?,
        sold_by: maybe_parsed(row, "sold_by")?,
        through: chosen(row, "channel")?,
        state: chosen(row, "state")?,
        currency: parsed(row, "currency")?,
        subtotal: cents(row, "subtotal_cents")?,
        discount: cents(row, "discount_cents")?,
        tax: cents(row, "tax_cents")?,
        tip: cents(row, "tip_cents")?,
        total: cents(row, "total_cents")?,
        expires_at: maybe_time(row, "expires_at")?,
        pay_by: maybe_parsed(row, "pay_by_on")?,
        created_at: time(row, "created_at")?,
        paid_at: maybe_time(row, "paid_at")?,
        version: number(row, "version")?,
    })
}

fn moved(row: &dyn Row) -> Result<Moved, DbFault> {
    Ok(Moved {
        at: time(row, "at")?,
        currency: parsed(row, "currency")?,
        amount: cents(row, "amount_cents")?,
    })
}

/// The part of a product's text that a receipt needs.
#[derive(Deserialize)]
struct Copy {
    name: String,
}

fn sold_line(row: &dyn Row) -> Result<SoldLine, DbFault> {
    let copy: BTreeMap<String, Copy> = json(row, "copy_json")?;
    Ok(SoldLine {
        line: OrderLineRow {
            id: parsed(row, "order_line_id")?,
            product: parsed(row, "product_id")?,
            price: maybe_parsed(row, "price_id")?,
            for_person: maybe_parsed(row, "for_person_id")?,
            quantity: number(row, "quantity")?,
            unit: cents(row, "unit_cents")?,
            discount: cents(row, "discount_cents")?,
            tax: cents(row, "tax_cents")?,
            total: cents(row, "total_cents")?,
            gives: json(row, "fulfil_json")?,
        },
        name: copy
            .into_iter()
            .map(|(language, copy)| (language, copy.name))
            .collect(),
        pass: maybe_parsed(row, "entitlement_id")?,
        refunded: cents(row, "refunded")?,
        tax_refunded: cents(row, "tax_refunded")?,
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    fn add_line(&self, order: &Id<Order>, line: &OrderLineRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO order_lines (order_line_id, order_id, product_id, price_id, for_person_id,
               quantity, unit_cents, discount_cents, tax_cents, total_cents, fulfil_json)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                line.id.as_str().into(),
                order.as_str().into(),
                line.product.as_str().into(),
                line.price.as_ref().map(Id::as_str).into(),
                line.for_person.as_ref().map(Id::as_str).into(),
                i64::from(line.quantity).into(),
                line.unit.get().into(),
                line.discount.get().into(),
                line.tax.get().into(),
                line.total.get().into(),
                as_json(&line.gives)?,
            ],
        )?;
        Ok(())
    }

    fn sum(&self, sql: &'static str, order: &Id<Order>) -> Result<Cents, DbFault> {
        let id = order.as_str().into();
        let sums = self.0.rows(sql, &[id], |row| cents(row, "sum"))?;
        Ok(first(sums).unwrap_or(Cents::ZERO))
    }
}

impl<S: Sql> OrderRepo for SqlRepos<'_, S> {
    fn next_number(&self) -> Result<i64, DbFault> {
        let last = "SELECT coalesce(max(number), 0) + 1 AS number FROM orders";
        let next = self.0.rows(last, &[], |row| row.int("number"))?;
        Ok(first(next).unwrap_or(1))
    }

    fn add(&self, order: &OrderRow, lines: &[OrderLineRow]) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, sold_by,
               channel, state, currency, subtotal_cents, discount_cents, tax_cents, tip_cents,
               total_cents, expires_at, pay_by_on, created_at, paid_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                order.id.as_str().into(),
                order.number.into(),
                order.merchant.as_str().into(),
                order.studio.as_str().into(),
                order.buyer.as_ref().map(Id::as_str).into(),
                order.sold_by.as_ref().map(Id::as_str).into(),
                word(&order.through)?,
                word(&order.state)?,
                order.currency.to_string().as_str().into(),
                order.subtotal.get().into(),
                order.discount.get().into(),
                order.tax.get().into(),
                order.tip.get().into(),
                order.total.get().into(),
                maybe_at(order.expires_at),
                order.pay_by.map(|day| day.to_string()).as_deref().into(),
                at(order.created_at),
                maybe_at(order.paid_at),
                i64::from(order.version).into(),
            ],
        )?;
        lines
            .iter()
            .try_for_each(|line| self.add_line(&order.id, line))
    }

    fn get(&self, id: &Id<Order>) -> Result<Option<OrderRow>, DbFault> {
        let sql = orders!("WHERE order_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], order)?))
    }

    fn lines(&self, order: &Id<Order>) -> Result<Vec<SoldLine>, DbFault> {
        self.0.rows(
            "SELECT l.*, p.copy_json, e.entitlement_id,
               coalesce(sum(r.amount_cents), 0) AS refunded,
               coalesce(sum(t.tax_cents), 0) AS tax_refunded
             FROM order_lines AS l JOIN products AS p USING (product_id)
             LEFT JOIN entitlements AS e ON e.source = 'order' AND e.source_id = l.order_line_id
             LEFT JOIN refund_parts AS t ON t.order_line_id = l.order_line_id
               AND EXISTS (SELECT 1 FROM refunds WHERE refund_id = t.refund_id AND state <> 'failed')
             LEFT JOIN refunds AS r ON r.refund_id = t.refund_id
             WHERE l.order_id = ? GROUP BY l.order_line_id ORDER BY l.rowid",
            &[order.as_str().into()],
            sold_line,
        )
    }

    fn payments(&self, order: &Id<Order>) -> Result<Vec<PaymentRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT payment_id, tender, amount_cents,
               (SELECT coalesce(sum(amount_cents), 0) FROM refunds AS r
                WHERE r.payment_id = p.payment_id AND r.state <> 'failed') AS refunded,
               (SELECT CASE WHEN sum(amount_cents) < 0 THEN -sum(amount_cents) ELSE 0 END FROM balance_lines AS l
                WHERE l.payment_id = p.payment_id AND l.kind = 'dispute') AS taken_back, ",
                paid_back_there!("p"),
                " AS paid_back_there,
               EXISTS (SELECT 1 FROM stopped_payments AS s
                WHERE s.payment_id = p.payment_id) AS stopped
             FROM payments AS p WHERE order_id = ? AND state = 'succeeded' ORDER BY p.rowid"
            ),
            &[order.as_str().into()],
            |row| {
                Ok(PaymentRow {
                    id: parsed(row, "payment_id")?,
                    tender: chosen(row, "tender")?,
                    amount: cents(row, "amount_cents")?,
                    refunded: cents(row, "refunded")?,
                    taken_back: cents(row, "taken_back")?,
                    paid_back_there: cents(row, "paid_back_there")?,
                    stopped: row.int("stopped")? == 1,
                })
            },
        )
    }

    fn still_booked(&self, order: &Id<Order>, now: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "WITH bought AS (
               SELECT entitlement_id FROM entitlements WHERE source = 'order' AND source_id IN (
                 SELECT order_line_id FROM order_lines WHERE order_id = ?1)
               UNION SELECT entitlement_id FROM entitlements
               WHERE source = 'membership' AND source_id IN (
                 SELECT b.membership_id || '/' || b.number FROM order_lines
                 JOIN billing_periods AS b USING (order_line_id) WHERE order_id = ?1))
             SELECT count(DISTINCT b.booking_id) AS n FROM bought
               JOIN entitlement_uses USING (entitlement_id) JOIN bookings AS b USING (booking_id)
               JOIN sessions AS s USING (session_id)
             WHERE b.state = 'booked' AND s.starts_at > ?2",
            &[order.as_str().into(), at(now)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn settle_dispute(&self, settled: &SettledDispute, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO settled_disputes (payment_id, ever_taken_cents, reason, by_person_id, at)
             SELECT payment_id, -sum(min(amount_cents, 0)), ?2, ?3, ?4 FROM balance_lines
             WHERE payment_id = ?1 AND kind = 'dispute' GROUP BY payment_id",
            &[
                settled.payment.as_str().into(),
                settled.reason.as_str().into(),
                settled.by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn refunds(&self, order: &Id<Order>) -> Result<Vec<GivenBack>, DbFault> {
        self.0.rows(
            "SELECT r.refund_id, r.payment_id, t.order_line_id, r.amount_cents, r.destination,
               r.state, r.created_at
             FROM payments AS p JOIN refunds AS r USING (payment_id)
             JOIN refund_parts AS t USING (refund_id)
             WHERE p.order_id = ? ORDER BY r.rowid",
            &[order.as_str().into()],
            |row| {
                Ok(GivenBack {
                    id: parsed(row, "refund_id")?,
                    payment: parsed(row, "payment_id")?,
                    line: maybe_parsed(row, "order_line_id")?,
                    amount: cents(row, "amount_cents")?,
                    back_to: chosen(row, "destination")?,
                    state: chosen(row, "state")?,
                    at: time(row, "created_at")?,
                })
            },
        )
    }

    fn tip_refunded(&self, order: &Id<Order>) -> Result<Cents, DbFault> {
        self.sum(
            "SELECT coalesce(sum(r.amount_cents), 0) AS sum FROM payments AS p
             JOIN refunds AS r USING (payment_id) JOIN refund_parts AS t USING (refund_id)
             WHERE p.order_id = ? AND r.state <> 'failed' AND t.order_line_id IS NULL",
            order,
        )
    }

    fn change(&self, order: &OrderRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE orders SET state = ?, paid_at = ?, version = version + 1
             WHERE order_id = ? AND version = ?",
            &[
                word(&order.state)?,
                maybe_at(order.paid_at),
                order.id.as_str().into(),
                i64::from(order.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn note_given(&self, order: &Id<Order>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE order_lines SET fulfilled_at = ? WHERE order_id = ? AND fulfilled_at IS NULL",
            &[at(now), order.as_str().into()],
        )?;
        Ok(())
    }

    fn add_payment(
        &self,
        order: &OrderRow,
        payment: &PaymentRow,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        // Openmind Cloud has no share of money that never passed through it.
        self.0.run(
            "INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
               fee_cents, platform_fee_base_cents, platform_fee_cents, state, attempt,
               idempotency_key, created_at, settled_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 0, 'succeeded', 1, ?1, ?6, ?6)",
            &[
                payment.id.as_str().into(),
                order.id.as_str().into(),
                order.merchant.as_str().into(),
                word(&payment.tender)?,
                payment.amount.get().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn add_refund(&self, refund: &RefundRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO refunds (refund_id, payment_id, amount_cents, destination, state, reason,
               idempotency_key, by_person_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?8, ?5, ?1, ?6, ?7)",
            &[
                refund.id.as_str().into(),
                refund.payment.as_str().into(),
                refund.amount.get().into(),
                word(&refund.back_to)?,
                refund.reason.as_str().into(),
                refund.by.as_ref().map(Id::as_str).into(),
                at(now),
                word(&refund.state)?,
            ],
        )?;
        let parts = refund.parts.as_ref();
        let part = |of: Option<Cents>| of.unwrap_or(Cents::ZERO).get().into();
        self.0.run(
            "INSERT INTO refund_parts (refund_id, order_line_id, tax_cents, unearned_cents,
               earned_cents) VALUES (?, ?, ?, ?, ?)",
            &[
                refund.id.as_str().into(),
                refund.line.as_ref().map(Id::as_str).into(),
                part(parts.map(|parts| parts.tax)),
                part(parts.map(|parts| parts.unearned)),
                part(parts.map(|parts| parts.earned)),
            ],
        )?;
        Ok(())
    }

    fn drop_old(&self, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE orders SET state = 'void', version = version + 1
             WHERE state = 'open' AND channel = 'desk' AND expires_at <= ?",
            &[at(now)],
        )?;
        // At the desk, another way to pay can follow a card that was not taken.
        self.0.run(
            "UPDATE orders SET state = 'void', version = version + 1
             WHERE state = 'awaiting_payment' AND channel = 'desk' AND expires_at <= ?
               AND order_id NOT IN (SELECT order_id FROM payments WHERE state IN
                 ('starting','needs_client','processing','cancelling','uncertain'))",
            &[at(now)],
        )?;
        // In the payment box nobody has to begin to pay. Any other order of the web is over with
        // its payment.
        self.0.run(
            "UPDATE orders SET state = 'void', version = version + 1
             WHERE state = 'awaiting_payment' AND channel = 'web' AND expires_at <= ?
               AND order_id IN (SELECT order_id FROM box_orders)
               AND order_id NOT IN (SELECT order_id FROM payments WHERE state IN
                 ('starting','needs_client','processing','cancelling','uncertain'))",
            &[at(now)],
        )?;
        Ok(())
    }

    fn was_known(&self, person: &Id<Person>, before: Timestamp) -> Result<bool, DbFault> {
        let known = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM orders AS o WHERE o.buyer_id = ?1 AND o.paid_at IS NOT NULL
                 AND NOT EXISTS (SELECT 1 FROM booking_orders AS f
                   WHERE f.order_id = o.order_id AND f.part = 'fee'))
               OR EXISTS (SELECT 1 FROM entitlements WHERE person_id = ?1 AND source <> 'courtesy')
               OR EXISTS (SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
                 WHERE b.person_id = ?1 AND b.state = 'attended' AND s.starts_at < ?2)
               OR EXISTS (SELECT 1 FROM past_visits WHERE person_id = ?1
                 AND outcome IN ('attended', 'unknown'))
               OR EXISTS (SELECT 1 FROM past_sales WHERE person_id = ?1)
               AS known",
            &[person.as_str().into(), at(before)],
            |row| Ok(row.int("known")? != 0),
        )?;
        Ok(first(known).unwrap_or(false))
    }

    fn welcomed(&self, order: &Id<Order>) -> Result<Vec<Id<Person>>, DbFault> {
        self.0.rows(
            "SELECT for_person_id AS person_id FROM order_lines JOIN prices USING (price_id)
             WHERE order_id = ?1 AND audience = 'new_clients' AND for_person_id IS NOT NULL
             UNION
             SELECT for_person_id FROM order_lines JOIN referrals USING (order_id)
             WHERE order_id = ?1 AND for_person_id IS NOT NULL
             UNION
             SELECT friend_id FROM referrals WHERE order_id = ?1",
            &[order.as_str().into()],
            |row| parsed(row, "person_id"),
        )
    }

    fn of_person(
        &self,
        person: &Id<Person>,
        studios: &[Id<Studio>],
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE paid_at IS NOT NULL AND order_id IN
               (SELECT order_id FROM orders WHERE buyer_id = ?1
                UNION SELECT order_id FROM order_lines WHERE for_person_id = ?1)
               AND studio_id IN (SELECT value FROM json_each(?2))
             ORDER BY number DESC LIMIT ?3"
        );
        let values = [
            person.as_str().into(),
            as_json(&studios)?,
            i64::from(most).into(),
        ];
        self.0.rows(sql, &values, order)
    }

    fn bought_by(&self, person: &Id<Person>, most: u32) -> Result<Vec<OrderRow>, DbFault> {
        let sql =
            orders!("WHERE buyer_id = ? AND paid_at IS NOT NULL ORDER BY number DESC LIMIT ?");
        let values = [person.as_str().into(), i64::from(most).into()];
        self.0.rows(sql, &values, order)
    }

    fn tie(
        &self,
        order: &Id<Order>,
        booking: &Id<Booking>,
        part: BookingPart,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO booking_orders (booking_id, order_id, part) VALUES (?, ?, ?)",
            &[booking.as_str().into(), order.as_str().into(), word(&part)?],
        )?;
        Ok(())
    }

    fn visit_of(&self, order: &Id<Order>) -> Result<Option<PaidVisit>, DbFault> {
        let found = self.0.rows(
            "SELECT booking_id, part, starts_at FROM booking_orders JOIN bookings USING (booking_id)
             JOIN sessions USING (session_id) WHERE order_id = ?",
            &[order.as_str().into()],
            |row| {
                Ok(PaidVisit {
                    booking: parsed(row, "booking_id")?,
                    part: chosen(row, "part")?,
                    starts_at: time(row, "starts_at")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn untie(&self, order: &Id<Order>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM booking_orders WHERE order_id = ?",
            &[order.as_str().into()],
        )?;
        Ok(())
    }

    fn of_booking(&self, booking: &Id<Booking>) -> Result<Vec<(BookingPart, OrderRow)>, DbFault> {
        let parts = self.0.rows(
            "SELECT part, order_id FROM booking_orders WHERE booking_id = ? ORDER BY order_id",
            &[booking.as_str().into()],
            |row| Ok((chosen(row, "part")?, parsed(row, "order_id")?)),
        )?;
        let mut all = Vec::with_capacity(parts.len());
        for (part, id) in parts {
            let id: Id<Order> = id;
            all.extend(self.get(&id)?.map(|order| (part, order)));
        }
        Ok(all)
    }

    fn open_bill_of(&self, pass: &Id<Pass>) -> Result<Option<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE state = 'awaiting_payment' AND channel = 'billing' AND order_id =
               (SELECT order_id FROM entitlements JOIN order_lines ON order_line_id = source_id
                WHERE entitlement_id = ? AND source = 'order')"
        );
        Ok(first(self.0.rows(sql, &[pass.as_str().into()], order)?))
    }

    fn open_bills(&self, buyer: &Id<Person>, most: u32) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE buyer_id = ? AND state = 'awaiting_payment' AND channel = 'billing'
               AND EXISTS (SELECT 1 FROM booking_orders AS b WHERE b.order_id = orders.order_id)
             ORDER BY created_at LIMIT ?"
        );
        let values = [buyer.as_str().into(), i64::from(most).into()];
        self.0.rows(sql, &values, order)
    }

    fn owed_for(&self, person: &Id<Person>, most: u32) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE state = 'awaiting_payment' AND channel = 'billing' AND order_id IN
               (SELECT order_id FROM orders WHERE buyer_id = ?1
                UNION SELECT order_id FROM order_lines WHERE for_person_id = ?1)
             ORDER BY number LIMIT ?2"
        );
        let values = [person.as_str().into(), i64::from(most).into()];
        self.0.rows(sql, &values, order)
    }

    fn owed_to(
        &self,
        studio: &Id<Studio>,
        above: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE studio_id = ? AND state = 'awaiting_payment' AND channel = 'billing'
               AND number > ? ORDER BY number LIMIT ?"
        );
        let above = above.unwrap_or(0);
        let values = [studio.as_str().into(), above.into(), i64::from(most).into()];
        self.0.rows(sql, &values, order)
    }

    fn unfinished(
        &self,
        studio: &Id<Studio>,
        now: Timestamp,
        since: Timestamp,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE order_id IN (
               SELECT order_id FROM orders
               WHERE state = 'open' AND channel = 'desk' AND studio_id = ?1 AND expires_at > ?2
               UNION SELECT order_id FROM orders AS o
               WHERE state = 'awaiting_payment' AND channel = 'desk' AND studio_id = ?1
                 AND created_at >= ?4 AND (expires_at > ?2 OR EXISTS (SELECT 1 FROM payments AS p
                   WHERE p.order_id = o.order_id AND p.state IN
                     ('starting','needs_client','processing','cancelling','uncertain'))))
             ORDER BY number DESC LIMIT ?3"
        );
        let values = [
            studio.as_str().into(),
            at(now),
            i64::from(most).into(),
            at(since),
        ];
        self.0.rows(sql, &values, order)
    }

    fn paid_within(
        &self,
        studio: &Id<Studio>,
        within: Span,
        after: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE studio_id = ?1 AND paid_at >= ?2 AND paid_at < ?3 AND
               (paid_at, number) < (coalesce((SELECT paid_at FROM orders WHERE number = ?4), ?3), ?4)
             ORDER BY paid_at DESC, number DESC LIMIT ?5"
        );
        let values = [
            studio.as_str().into(),
            at(within.since),
            at(within.before),
            after.unwrap_or(ABOVE_ALL).min(ABOVE_ALL).into(),
            i64::from(most).into(),
        ];
        self.0.rows(sql, &values, order)
    }

    fn found(
        &self,
        studio: &Id<Studio>,
        wanted: &Wanted,
        below: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault> {
        let below = below.unwrap_or(ABOVE_ALL).min(ABOVE_ALL);
        match wanted {
            Wanted::Number(number) => {
                let sql = orders!(
                    "WHERE number = ? AND studio_id = ? AND paid_at IS NOT NULL AND number < ?"
                );
                let number = (*number).min(ABOVE_ALL);
                let values = [number.into(), studio.as_str().into(), below.into()];
                self.0.rows(sql, &values, order)
            }
            Wanted::Buyer(starts) if starts.is_empty() => Ok(Vec::new()),
            Wanted::Buyer(starts) => {
                // Nothing of `studio_id` and `number` is looked up, so that it reads the sales of these
                // people and not all of the studio.
                let sql = orders!(
                    "WHERE buyer_id IN (
                       SELECT person_id FROM person_words AS w
                       WHERE word >= ?1 AND word < ?2
                         AND EXISTS (SELECT 1 FROM person_words
                           WHERE person_id = w.person_id AND word >= ?3 AND word < ?4)
                         AND EXISTS (SELECT 1 FROM person_words
                           WHERE person_id = w.person_id AND word >= ?5 AND word < ?6)
                         AND EXISTS (SELECT 1 FROM person_words
                           WHERE person_id = w.person_id AND word >= ?7 AND word < ?8))
                       AND studio_id || '' = ?9 AND number + 0 < ?10 AND paid_at IS NOT NULL
                     ORDER BY number + 0 DESC LIMIT ?11"
                );
                // Each word begins with nothing, so a start that is not given fits everyone.
                let nothing = String::new();
                let starts = (0..4_usize)
                    .flat_map(|place| range(Some(starts.get(place).unwrap_or(&nothing))));
                let rest = [studio.as_str().into(), below.into(), i64::from(most).into()];
                let values: Vec<SqlValue> = starts.chain(rest).collect();
                self.0.rows(sql, &values, order)
            }
        }
    }

    fn taken(&self, studio: &Id<Studio>, within: Span) -> Result<Vec<Moved>, DbFault> {
        self.0.rows(
            "SELECT paid_at AS at, currency, total_cents AS amount_cents FROM orders
             WHERE studio_id = ? AND paid_at >= ? AND paid_at < ?",
            &[studio.as_str().into(), at(within.since), at(within.before)],
            moved,
        )
    }

    /// Money that came too late was never counted as sold, so its way back does not count either.
    fn given_back(&self, studio: &Id<Studio>, within: Span) -> Result<Vec<Moved>, DbFault> {
        self.0.rows(
            "SELECT r.created_at AS at, o.currency, r.amount_cents
             FROM refunds AS r JOIN payments AS p USING (payment_id)
             JOIN orders AS o USING (order_id)
             WHERE r.created_at >= ? AND r.created_at < ? AND r.state <> 'failed'
               AND (p.failure IS NULL OR p.failure <> 'sent_back') AND o.studio_id = ?",
            &[at(within.since), at(within.before), studio.as_str().into()],
            moved,
        )
    }

    fn of_studio(
        &self,
        studio: &Id<Studio>,
        below: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault> {
        let sql = orders!(
            "WHERE studio_id = ? AND paid_at IS NOT NULL AND number < ?
             ORDER BY number DESC LIMIT ?"
        );
        let below = below.unwrap_or(ABOVE_ALL).min(ABOVE_ALL);
        let values = [studio.as_str().into(), below.into(), i64::from(most).into()];
        self.0.rows(sql, &values, order)
    }
}
