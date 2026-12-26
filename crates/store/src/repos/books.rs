//! The journal, and the months that are closed.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{Account, BalancedEntry, EntryKind, Line};
use openmind_core::id::{Id, JournalEntry, Merchant, Person, Studio};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::books::{
    BookRepo, CashCountRow, EntryRow, LastEntry, MerchantRow, Source, Standing,
};

use super::SqlRepos;
use crate::columns::{
    at, cents, chosen, first, maybe_parsed, maybe_time, number, parsed, time, word,
};

fn day(day: Date) -> SqlValue {
    day.to_string().as_str().into()
}

fn line(row: &dyn Row) -> Result<Line, DbFault> {
    let other = maybe_parsed(row, "other_merchant_id")?;
    let account = Account::read(&row.text("account")?, other);
    Ok(Line {
        account: account.ok_or(DbFault::Corrupt { column: "account" })?,
        amount: cents(row, "amount_cents")?,
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    fn entry(&self, id: &str, kind: EntryKind) -> Result<BalancedEntry, DbFault> {
        let lines = self.0.rows(
            "SELECT account, amount_cents, other_merchant_id FROM journal_lines
             WHERE entry_id = ? ORDER BY line",
            &[id.into()],
            line,
        )?;
        let entry = BalancedEntry::new(kind, lines).ok().flatten();
        entry.ok_or(DbFault::Corrupt {
            column: "amount_cents",
        })
    }
}

/// An entry without its lines.
type Head = (EntryRow, Standing);

fn head(row: &dyn Row, source: &Source, entry: BalancedEntry) -> Result<Head, DbFault> {
    let standing = match row.int("taken_back")? {
        0 => Standing::Counts,
        _ => Standing::TakenBack,
    };
    let row = EntryRow {
        id: parsed(row, "entry_id")?,
        merchant: parsed(row, "merchant_id")?,
        studio: maybe_parsed(row, "studio_id")?,
        on_day: parsed(row, "on_day")?,
        source: source.clone(),
        revision: number(row, "revision")?,
        reverses: maybe_parsed(row, "reverses")?,
        entry,
    };
    Ok((row, standing))
}

impl<S: Sql> BookRepo for SqlRepos<'_, S> {
    fn merchants(&self) -> Result<Vec<MerchantRow>, DbFault> {
        self.0.rows(
            "SELECT merchant_id, name, currency, time_zone, tax_mode, state, live_from_at FROM merchants
             ORDER BY created_at, merchant_id",
            &[],
            |row| {
                Ok(MerchantRow {
                    id: parsed(row, "merchant_id")?,
                    name: row.text("name")?,
                    currency: parsed(row, "currency")?,
                    zone: parsed(row, "time_zone")?,
                    tax_mode: chosen(row, "tax_mode")?,
                    state: chosen(row, "state")?,
                    live_from: maybe_time(row, "live_from_at")?,
                })
            },
        )
    }

    fn cash_in(&self, studio: &Id<Studio>) -> Result<Cents, DbFault> {
        let found = self.0.rows(
            "SELECT coalesce(sum(amount_cents), 0) AS amount_cents
             FROM journal_lines JOIN journal_entries USING (entry_id)
             WHERE account = 'cash_on_hand' AND studio_id = ?",
            &[studio.as_str().into()],
            |row| cents(row, "amount_cents"),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn add_cash_count(&self, row: &CashCountRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO cash_counts (cash_count_id, merchant_id, studio_id, counted_by,
               counted_cents, expected_cents, note, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.studio.as_str().into(),
                row.by.as_str().into(),
                row.counted.get().into(),
                row.expected.get().into(),
                row.note.as_deref().into(),
                at(row.at),
            ],
        )?;
        if row.banked > Cents::ZERO {
            self.0.run(
                "INSERT INTO cash_banked (cash_count_id, banked_cents) VALUES (?, ?)",
                &[row.id.as_str().into(), row.banked.get().into()],
            )?;
        }
        Ok(())
    }

    fn cash_counts(
        &self,
        studio: &Id<Studio>,
        most: u32,
    ) -> Result<Vec<(CashCountRow, String)>, DbFault> {
        self.0.rows(
            "SELECT c.*, coalesce(b.banked_cents, 0) AS banked_cents,
               trim(p.given_name || ' ' || p.family_name) AS name
             FROM cash_counts AS c JOIN people AS p ON p.person_id = c.counted_by
             LEFT JOIN cash_banked AS b USING (cash_count_id)
             WHERE c.studio_id = ? ORDER BY c.at DESC, c.cash_count_id DESC LIMIT ?",
            &[studio.as_str().into(), i64::from(most).into()],
            |row| {
                let count = CashCountRow {
                    id: parsed(row, "cash_count_id")?,
                    merchant: parsed(row, "merchant_id")?,
                    studio: parsed(row, "studio_id")?,
                    by: parsed(row, "counted_by")?,
                    expected: cents(row, "expected_cents")?,
                    counted: cents(row, "counted_cents")?,
                    banked: cents(row, "banked_cents")?,
                    note: row.maybe_text("note")?,
                    at: time(row, "at")?,
                };
                Ok((count, row.text("name")?))
            },
        )
    }

    fn go_live(&self, merchant: &Id<Merchant>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE merchants SET state = 'live', live_from_at = ? WHERE merchant_id = ?",
            &[at(now), merchant.as_str().into()],
        )?;
        Ok(())
    }

    fn closed_through(&self, merchant: &Id<Merchant>) -> Result<Option<Date>, DbFault> {
        let found = self.0.rows(
            "SELECT max(through_on) AS through_on FROM book_closings WHERE merchant_id = ?",
            &[merchant.as_str().into()],
            |row| maybe_parsed(row, "through_on"),
        )?;
        Ok(first(found).flatten())
    }

    fn close(
        &self,
        merchant: &Id<Merchant>,
        through: Date,
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO book_closings (merchant_id, through_on, closed_by, closed_at)
             VALUES (?, ?, ?, ?)",
            &[
                merchant.as_str().into(),
                day(through),
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn write(&self, row: &EntryRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind,
               source_kind, source_id, revision, reverses, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.studio.as_ref().map(Id::as_str).into(),
                day(row.on_day),
                word(&row.entry.kind())?,
                word(&row.source.kind)?,
                row.source.id.as_str().into(),
                i64::from(row.revision).into(),
                row.reverses.as_ref().map(Id::as_str).into(),
                at(now),
            ],
        )?;
        for (place, line) in (1_i64..).zip(row.entry.lines()) {
            self.0.run(
                "INSERT INTO journal_lines (entry_id, line, account, amount_cents, other_merchant_id)
                 VALUES (?, ?, ?, ?, ?)",
                &[
                    row.id.as_str().into(),
                    place.into(),
                    line.account.word().into(),
                    line.amount.get().into(),
                    line.account.other_merchant().map(Id::as_str).into(),
                ],
            )?;
        }
        Ok(())
    }

    fn last(&self, kind: EntryKind, source: &Source) -> Result<Option<LastEntry>, DbFault> {
        let key = [word(&kind)?, word(&source.kind)?, source.id.as_str().into()];
        let found: Vec<Id<JournalEntry>> = self.0.rows(
            "SELECT entry_id FROM journal_entries
             WHERE kind = ? AND source_kind = ? AND source_id = ?
             ORDER BY revision DESC LIMIT 1",
            &key,
            |row| parsed(row, "entry_id"),
        )?;
        let Some(id) = first(found) else {
            return Ok(None);
        };
        let entry = self.entry(id.as_str(), kind)?;
        let found = self.0.rows(
            "SELECT entry_id, merchant_id, studio_id, on_day, revision, reverses,
               EXISTS (SELECT 1 FROM journal_entries b WHERE b.reverses = a.entry_id) AS taken_back
             FROM journal_entries a WHERE entry_id = ?",
            &[id.as_str().into()],
            |row| head(row, source, entry.clone()),
        )?;
        Ok(first(found).map(|(row, standing)| LastEntry { row, standing }))
    }

    fn totals(
        &self,
        merchant: &Id<Merchant>,
        from: Option<Date>,
        until: Date,
    ) -> Result<Vec<Line>, DbFault> {
        let from = from.map(|from| from.to_string());
        self.0.rows(
            "SELECT account, other_merchant_id, sum(amount_cents) AS amount_cents
             FROM journal_entries JOIN journal_lines USING (entry_id)
             WHERE merchant_id = ? AND on_day >= coalesce(?, '') AND on_day <= ?
             GROUP BY account, other_merchant_id HAVING sum(amount_cents) <> 0
             ORDER BY account, other_merchant_id",
            &[merchant.as_str().into(), from.as_deref().into(), day(until)],
            line,
        )
    }
}
