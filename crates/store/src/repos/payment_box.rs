//! Orders that are paid in the payment box of a website.

use jiff::Timestamp;
use openmind_core::id::{Id, Order, Payment, Person};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::payment_box::PaymentBoxRepo;

use super::SqlRepos;
use crate::columns::{at, cents, first, number};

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
            "SELECT count(*) AS n FROM card_declines WHERE person_id = ? AND at > ?",
            &[person.as_str().into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn declines_from(&self, network: &str, since: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM card_declines WHERE network_hash = ? AND at > ?",
            &[network.into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn forget_networks(&self, before: Timestamp) -> Result<(), DbFault> {
        self.0
            .run("DELETE FROM card_declines WHERE at <= ?", &[at(before)])?;
        self.0.run(
            "UPDATE box_payments SET network_hash = NULL WHERE network_hash IS NOT NULL
               AND payment_id IN (SELECT payment_id FROM payments WHERE created_at <= ?)",
            &[at(before)],
        )?;
        Ok(())
    }
}
