//! Orders that are paid in the payment box of a website.

use jiff::Timestamp;
use openmind_core::id::{Challenge, Id, Order, Payment, Person};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::payment_box::{BillBox, CardCodeRow, PaymentBoxRepo};

use super::SqlRepos;
use super::site_sessions::{facts, place};
use crate::columns::{at, cents, first, number, parsed, time};

fn card_code(row: &dyn Row) -> Result<CardCodeRow, DbFault> {
    Ok(CardCodeRow {
        id: parsed(row, "challenge_id")?,
        place: place(row)?,
        person: parsed(row, "person_id")?,
        order: parsed(row, "order_id")?,
        facts: facts(row)?,
        opened_hash: row.maybe_text("opened_hash")?,
    })
}

impl<S: Sql> PaymentBoxRepo for SqlRepos<'_, S> {
    fn open_box(&self, order: &Id<Order>, credit: Cents) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO box_orders (order_id, credit_cents) VALUES (?, ?)",
            &[order.as_str().into(), credit.get().into()],
        )?;
        Ok(())
    }

    fn credit_in_box(&self, order: &Id<Order>) -> Result<Option<Cents>, DbFault> {
        let found = self.0.rows(
            "SELECT credit_cents FROM box_orders WHERE order_id = ?",
            &[order.as_str().into()],
            |row| cents(row, "credit_cents"),
        )?;
        Ok(first(found))
    }

    fn open_bill(&self, bill: &BillBox, now: Timestamp) -> Result<(), DbFault> {
        let order = bill.order.as_str();
        self.0.run(
            "INSERT INTO box_orders (order_id, credit_cents) VALUES (?, 0)
             ON CONFLICT (order_id) DO UPDATE SET left_at = NULL",
            &[order.into()],
        )?;
        self.0.run(
            "INSERT INTO box_bills (order_id, site_id, origin, ends_at, tries_before)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (order_id) DO UPDATE SET site_id = excluded.site_id,
               origin = excluded.origin, ends_at = excluded.ends_at,
               tries_before = excluded.tries_before",
            &[
                order.into(),
                bill.place.site.as_str().into(),
                bill.place.origin.as_str().into(),
                at(bill.ends_at),
                i64::from(bill.tries_before).into(),
            ],
        )?;
        self.0.run(
            "UPDATE site_challenges SET attempts_left = 0, opened_hash = NULL,
               expires_at = min(expires_at, ?) WHERE order_id = ?",
            &[at(now), order.into()],
        )?;
        Ok(())
    }

    fn bill_box(&self, order: &Id<Order>) -> Result<Option<BillBox>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM box_bills WHERE order_id = ?",
            &[order.as_str().into()],
            |row| {
                Ok(BillBox {
                    order: parsed(row, "order_id")?,
                    place: place(row)?,
                    ends_at: time(row, "ends_at")?,
                    tries_before: number(row, "tries_before")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn note_left(&self, order: &Id<Order>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE box_orders SET left_at = ? WHERE order_id = ? AND left_at IS NULL",
            &[at(now), order.as_str().into()],
        )?;
        Ok(())
    }

    fn was_left(&self, order: &Id<Order>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM box_orders WHERE order_id = ? AND left_at IS NOT NULL",
            &[order.as_str().into()],
            |row| number::<u32>(row, "n"),
        )?;
        Ok(!found.is_empty())
    }

    fn note_decline(
        &self,
        payment: &Id<Payment>,
        person: &Id<Person>,
        network: &str,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO card_declines (payment_id, at, person_id, network_hash)
             VALUES (?, ?, ?, ?)",
            &[
                payment.as_str().into(),
                at(now),
                person.as_str().into(),
                network.into(),
            ],
        )?;
        Ok(())
    }

    fn declines_of(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT (SELECT count(*) FROM card_declines WHERE person_id = ?1 AND at > ?2)
               + (SELECT count(*) FROM orders JOIN payments USING (order_id)
                    JOIN box_payments USING (payment_id)
                  WHERE orders.buyer_id = ?1 AND payments.created_at > ?2 AND payments.state IN
                    ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain')) AS n",
            &[person.as_str().into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn declines_from(&self, network: &str, since: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT (SELECT count(*) FROM card_declines WHERE network_hash = ?1 AND at > ?2)
               + (SELECT count(*) FROM box_payments JOIN payments USING (payment_id)
                  WHERE network_hash = ?1 AND payments.created_at > ?2 AND payments.state IN
                    ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain')) AS n",
            &[network.into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn add_card_code(
        &self,
        new: &CardCodeRow,
        address_hash: &str,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO site_challenges (challenge_id, site_id, origin, kind, subject_hash,
               person_id, order_id, created_at, attempts_left, expires_at)
             VALUES (?, ?, ?, 'saved_card', ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.place.site.as_str().into(),
                new.place.origin.as_str().into(),
                address_hash.into(),
                new.person.as_str().into(),
                new.order.as_str().into(),
                at(now),
                i64::from(new.facts.tries_left).into(),
                at(new.facts.expires_at),
            ],
        )?;
        Ok(())
    }

    fn card_code(&self, id: &Id<Challenge>) -> Result<Option<CardCodeRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM site_challenges WHERE challenge_id = ? AND kind = 'saved_card'",
            &[id.as_str().into()],
            card_code,
        )?;
        Ok(first(found))
    }

    fn newest_card_code(&self, order: &Id<Order>) -> Result<Option<CardCodeRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM site_challenges WHERE order_id = ?
             ORDER BY created_at DESC, challenge_id DESC LIMIT 1",
            &[order.as_str().into()],
            card_code,
        )?;
        Ok(first(found))
    }

    fn card_codes_for(&self, order: &Id<Order>) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM site_challenges WHERE order_id = ?",
            &[order.as_str().into()],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn card_codes_to(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM site_challenges
             WHERE kind = 'saved_card' AND person_id = ? AND created_at > ?",
            &[person.as_str().into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn open_cards(&self, id: &Id<Challenge>, hash: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE site_challenges SET used_at = ?, opened_hash = ? WHERE challenge_id = ?",
            &[at(now), hash.into(), id.as_str().into()],
        )?;
        Ok(())
    }

    fn forget_networks(&self, before: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM site_challenges WHERE kind = 'saved_card' AND created_at <= ?",
            &[at(before)],
        )?;
        self.0
            .run("DELETE FROM card_declines WHERE at <= ?", &[at(before)])?;
        self.0.run(
            "UPDATE box_payments SET network_hash = NULL WHERE network_hash IS NOT NULL
               AND EXISTS (SELECT 1 FROM payments AS p
                 WHERE p.payment_id = box_payments.payment_id AND p.created_at <= ?)",
            &[at(before)],
        )?;
        Ok(())
    }
}
