//! What people wrote down as spent.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::expense::ExpenseKind;
use openmind_core::id::{Expense, Id, Merchant, Person};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::expenses::{ExpenseRepo, ExpenseRow, SpentRow};

use super::SqlRepos;
use crate::columns::{at, cents, chosen, first, maybe_parsed, parsed, word};

fn day(day: Date) -> SqlValue {
    day.to_string().as_str().into()
}

fn expense(row: &dyn Row) -> Result<ExpenseRow, DbFault> {
    Ok(ExpenseRow {
        id: parsed(row, "expense_id")?,
        merchant: parsed(row, "merchant_id")?,
        studio: maybe_parsed(row, "studio_id")?,
        day: parsed(row, "on_day")?,
        kind: chosen(row, "kind")?,
        payee: row.text("payee")?,
        amount: cents(row, "amount_cents")?,
        from: chosen(row, "paid_from")?,
        note: row.maybe_text("note")?,
        is_removed: row.maybe_int("removed_at")?.is_some(),
    })
}

/// The entries about expenses on some days. `?1` is the merchant, `?2` to `?3` the days. An entry
/// that takes another back is about the same expense. They are found by what they are about: on most
/// days there are thousands of others, and `|| ''` keeps `SQLite` from going through those. The line
/// with what it was for is the one that is not where the money came from.
macro_rules! spent {
    ($chosen:literal, $rest:literal) => {
        concat!(
            "SELECT ",
            $chosen,
            "
    FROM (
        SELECT entry_id, source_id AS expense_id FROM journal_entries
        WHERE kind = 'expense' AND source_kind = 'expense'
        UNION ALL
        SELECT back.entry_id, own.source_id FROM journal_entries AS own
        JOIN journal_entries AS back ON back.reverses = own.entry_id
        WHERE own.kind = 'expense' AND own.source_kind = 'expense'
      ) AS about
      JOIN journal_entries AS e ON e.entry_id = about.entry_id
      LEFT JOIN journal_entries AS wrong ON wrong.entry_id = e.reverses
      JOIN expenses AS x ON x.expense_id = about.expense_id
      JOIN journal_lines AS l ON l.entry_id = e.entry_id
        AND l.account NOT IN ('bank', 'cash_on_hand')
    WHERE e.merchant_id || '' = ?1 AND e.on_day BETWEEN ?2 AND ?3 ",
            $rest
        )
    };
}

impl<S: Sql> ExpenseRepo for SqlRepos<'_, S> {
    fn add(&self, row: &ExpenseRow, by: &Id<Person>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO expenses (expense_id, merchant_id, studio_id, on_day, kind, payee,
               amount_cents, paid_from, note, added_by, added_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.studio.as_ref().map(Id::as_str).into(),
                day(row.day),
                word(&row.kind)?,
                row.payee.as_str().into(),
                row.amount.get().into(),
                word(&row.from)?,
                row.note.as_deref().into(),
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn remove(
        &self,
        id: &Id<Expense>,
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<Option<ExpenseRow>, DbFault> {
        let found = self.0.rows(
            "UPDATE expenses SET removed_by = ?, removed_at = ?
             WHERE expense_id = ? AND removed_at IS NULL RETURNING *",
            &[by.as_str().into(), at(now), id.as_str().into()],
            expense,
        )?;
        Ok(first(found))
    }

    fn spent(
        &self,
        merchant: &Id<Merchant>,
        (from, until): (Date, Date),
        most: u32,
    ) -> Result<Vec<SpentRow>, DbFault> {
        self.0.rows(
            spent!(
                "x.*, e.on_day AS counts_on, l.amount_cents AS counted_cents",
                "AND (wrong.on_day IS NULL OR wrong.on_day NOT BETWEEN ?2 AND ?3)
                   AND NOT EXISTS (SELECT 1 FROM journal_entries AS back
                     WHERE back.reverses = e.entry_id AND back.on_day BETWEEN ?2 AND ?3)
                 ORDER BY e.on_day DESC, e.entry_id DESC LIMIT ?4"
            ),
            &[
                merchant.as_str().into(),
                day(from),
                day(until),
                i64::from(most).into(),
            ],
            |row| {
                Ok(SpentRow {
                    expense: expense(row)?,
                    counts_on: parsed(row, "counts_on")?,
                    amount: cents(row, "counted_cents")?,
                })
            },
        )
    }

    fn sums(
        &self,
        merchant: &Id<Merchant>,
        (from, until): (Date, Date),
    ) -> Result<Vec<(ExpenseKind, Cents)>, DbFault> {
        self.0.rows(
            spent!(
                "x.kind AS kind, sum(l.amount_cents) AS amount_cents",
                "GROUP BY x.kind"
            ),
            &[merchant.as_str().into(), day(from), day(until)],
            |row| Ok((chosen(row, "kind")?, cents(row, "amount_cents")?)),
        )
    }
}
