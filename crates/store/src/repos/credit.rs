//! Money that a merchant owes a client.

use openmind_core::credit::{Moved, standing_still};
use openmind_core::id::{Id, Merchant, Person};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::credit::{CreditMoveRow, CreditRepo};

use super::SqlRepos;
use super::back_there::paid_back_there;
use crate::columns::{at, cents, chosen, first, maybe_parsed, parsed, time, word};

fn moved(row: &dyn Row) -> Result<CreditMoveRow, DbFault> {
    Ok(CreditMoveRow {
        id: parsed(row, "move_id")?,
        merchant: parsed(row, "merchant_id")?,
        person: parsed(row, "person_id")?,
        amount: cents(row, "amount_cents")?,
        reason: chosen(row, "reason")?,
        payment: maybe_parsed(row, "payment_id")?,
        note: row.maybe_text("note")?,
        by: maybe_parsed(row, "by_person_id")?,
        at: time(row, "at")?,
    })
}

impl<S: Sql> CreditRepo for SqlRepos<'_, S> {
    fn owed(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault> {
        let found = self.0.rows(
            "SELECT coalesce(sum(amount_cents), 0) AS owed FROM credit_moves
             WHERE person_id = ? AND merchant_id = ?",
            &[person.as_str().into(), merchant.as_str().into()],
            |row| cents(row, "owed"),
        )?;
        Ok(first(found).unwrap_or(Cents::ZERO))
    }

    fn stopped(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault> {
        // Of a refund that became credit, only what the client then had back twice.
        let moves = self.0.rows(
            concat!(
                "WITH twice AS (
               SELECT s.payment_id, max(0, s.taken_cents - s.amount_cents
                 + (SELECT coalesce(sum(r.amount_cents), 0) FROM refunds AS r
                    WHERE r.payment_id = s.payment_id AND r.state <> 'failed')
                 + ",
                paid_back_there!("s"),
                ") AS twice_cents
               FROM stopped_payments AS s)
             SELECT c.amount_cents, c.reason, CASE c.reason
                 WHEN 'refund' THEN coalesce((SELECT min(c.amount_cents, max(0, t.twice_cents
                     - (SELECT coalesce(sum(b.amount_cents), 0) FROM credit_moves AS b
                        WHERE b.person_id = c.person_id AND b.merchant_id = c.merchant_id
                          AND b.payment_id = c.payment_id AND b.reason = 'refund'
                          AND b.rowid < c.rowid)))
                   FROM twice AS t WHERE t.payment_id = c.payment_id), 0)
                 WHEN 'gift_card' THEN coalesce((SELECT min(c.amount_cents, sum(p.taken_cents))
                   FROM stopped_payments AS p JOIN order_lines USING (order_id)
                     JOIN gift_cards AS g USING (order_line_id)
                   WHERE g.state = 'used' AND g.used_by_person_id = c.person_id
                     AND g.merchant_id = c.merchant_id AND g.closed_at = c.at
                     AND g.amount_cents = c.amount_cents), 0)
                 ELSE 0 END AS doubtful_cents
             FROM credit_moves AS c WHERE c.person_id = ? AND c.merchant_id = ? ORDER BY c.rowid"
            ),
            &[person.as_str().into(), merchant.as_str().into()],
            |row| {
                Ok(Moved {
                    amount: cents(row, "amount_cents")?,
                    reason: chosen(row, "reason")?,
                    doubtful: cents(row, "doubtful_cents")?,
                })
            },
        )?;
        standing_still(&moves).map_err(|_| DbFault::TooLarge)
    }

    fn left(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault> {
        let owed = self.owed(person, merchant)?;
        let left = owed.minus(self.stopped(person, merchant)?);
        left.map_err(|_| DbFault::TooLarge)
    }

    fn moves(
        &self,
        person: &Id<Person>,
        merchant: &Id<Merchant>,
        most: u32,
    ) -> Result<Vec<CreditMoveRow>, DbFault> {
        self.0.rows(
            "SELECT move_id, merchant_id, person_id, amount_cents, reason, payment_id, note,
               by_person_id, at
             FROM credit_moves WHERE person_id = ? AND merchant_id = ? ORDER BY rowid DESC LIMIT ?",
            &[
                person.as_str().into(),
                merchant.as_str().into(),
                i64::from(most).into(),
            ],
            moved,
        )
    }

    fn add(&self, row: &CreditMoveRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason,
               payment_id, note, by_person_id, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.person.as_str().into(),
                row.amount.get().into(),
                word(&row.reason)?,
                row.payment.as_ref().map(Id::as_str).into(),
                row.note.as_deref().into(),
                row.by.as_ref().map(Id::as_str).into(),
                at(row.at),
            ],
        )?;
        Ok(())
    }
}
