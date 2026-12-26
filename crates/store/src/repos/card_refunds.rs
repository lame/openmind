//! Refunds that a provider carries out. They stand in one table with those that staff only noted.

use openmind_core::id::{Id, Merchant, Payment, Person, Refund, Studio};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::payments::ProviderRefund;
use openmind_ports::repos::card_refunds::{CardRefundRepo, CardRefundRow, UnusedMoney};

use super::SqlRepos;
use crate::columns::{at, cents, chosen, first, maybe_parsed, parsed, time, word};

macro_rules! refunds {
    ($rest:literal) => {
        concat!(
            "SELECT r.refund_id, r.payment_id, r.amount_cents, r.state, r.provider_ref,
               r.created_at, t.order_line_id, coalesce(t.unearned_cents, 0) AS unearned_cents,
               coalesce(t.earned_cents, 0) AS earned_cents, t.refund_id IS NULL AS is_unused
             FROM refunds AS r LEFT JOIN refund_parts AS t USING (refund_id)
             JOIN payments AS p USING (payment_id)
             WHERE p.tender = 'card' AND r.destination = 'original' AND ",
            $rest
        )
    };
}

fn refund(row: &dyn Row) -> Result<CardRefundRow, DbFault> {
    Ok(CardRefundRow {
        id: parsed(row, "refund_id")?,
        payment: parsed(row, "payment_id")?,
        is_unused: row.int("is_unused")? != 0,
        line: maybe_parsed(row, "order_line_id")?,
        amount: cents(row, "amount_cents")?,
        unearned: cents(row, "unearned_cents")?,
        earned: cents(row, "earned_cents")?,
        state: chosen(row, "state")?,
        provider: maybe_parsed(row, "provider_ref")?,
        created_at: time(row, "created_at")?,
    })
}

impl<S: Sql> CardRefundRepo for SqlRepos<'_, S> {
    fn get(&self, id: &Id<Refund>) -> Result<Option<CardRefundRow>, DbFault> {
        let sql = refunds!("r.refund_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], refund)?))
    }

    fn of_payment(&self, payment: &Id<Payment>) -> Result<Vec<CardRefundRow>, DbFault> {
        let sql = refunds!("r.payment_id = ? ORDER BY r.rowid");
        self.0.rows(sql, &[payment.as_str().into()], refund)
    }

    fn change(&self, row: &CardRefundRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE refunds SET state = ?, provider_ref = ? WHERE refund_id = ?",
            &[
                word(&row.state)?,
                row.provider.as_ref().map(ProviderRefund::as_str).into(),
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn open_of(&self, merchant: &Id<Merchant>) -> Result<Vec<CardRefundRow>, DbFault> {
        // The states of the index `refunds_open`, so that only open refunds are read.
        let sql =
            refunds!("r.state IN ('starting','processing','uncertain') AND p.merchant_id = ?");
        self.0.rows(sql, &[merchant.as_str().into()], refund)
    }

    fn add_unused(
        &self,
        row: &CardRefundRow,
        reason: &str,
        by: Option<&Id<Person>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO refunds (refund_id, payment_id, amount_cents, destination, state, reason,
               idempotency_key, by_person_id, created_at)
             VALUES (?1, ?2, ?3, 'original', ?4, ?5, ?1, ?6, ?7)",
            &[
                row.id.as_str().into(),
                row.payment.as_str().into(),
                row.amount.get().into(),
                word(&row.state)?,
                reason.into(),
                by.map(Id::as_str).into(),
                at(row.created_at),
            ],
        )?;
        Ok(())
    }

    fn given_up(&self, merchant: &Id<Merchant>) -> Result<Vec<Id<Payment>>, DbFault> {
        self.0.rows(
            "SELECT p.payment_id FROM payments AS p JOIN refunds AS r ON r.rowid =
               (SELECT max(rowid) FROM refunds WHERE payment_id = p.payment_id)
             WHERE p.failure = 'sent_back' AND p.merchant_id = ? AND r.state = 'failed'",
            &[merchant.as_str().into()],
            |row| parsed(row, "payment_id"),
        )
    }

    fn unused_money(&self, studio: &Id<Studio>, most: u32) -> Result<Vec<UnusedMoney>, DbFault> {
        self.0.rows(
            "SELECT p.payment_id, p.order_id, p.amount_cents, r.state, p.settled_at
             FROM payments AS p JOIN orders AS o USING (order_id)
             JOIN refunds AS r ON r.rowid =
               (SELECT max(rowid) FROM refunds WHERE payment_id = p.payment_id)
             WHERE p.failure = 'sent_back' AND o.studio_id = ? AND r.state <> 'succeeded'
             ORDER BY p.settled_at LIMIT ?",
            &[studio.as_str().into(), i64::from(most).into()],
            |row| {
                Ok(UnusedMoney {
                    payment: parsed(row, "payment_id")?,
                    order: parsed(row, "order_id")?,
                    amount: cents(row, "amount_cents")?,
                    state: chosen(row, "state")?,
                    since: time(row, "settled_at")?,
                })
            },
        )
    }
}
