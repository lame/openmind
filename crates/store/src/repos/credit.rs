//! Money that a merchant owes a client.

use openmind_core::id::{Id, Merchant, Person};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::credit::{CreditMoveRow, CreditRepo};

use super::SqlRepos;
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
    fn left(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault> {
        let found = self.0.rows(
            "SELECT coalesce(sum(amount_cents), 0) AS left FROM credit_moves
             WHERE person_id = ? AND merchant_id = ?",
            &[person.as_str().into(), merchant.as_str().into()],
            |row| cents(row, "left"),
        )?;
        Ok(first(found).unwrap_or(Cents::ZERO))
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
