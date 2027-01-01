//! The journal, and the months that are closed.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{Account, BalancedEntry, Check, CheckedPart, EntryKind, Line};
use openmind_core::business::{Business, Lines};
use openmind_core::id::{Id, JournalEntry, Merchant, Person, Studio};
use openmind_core::import::plan::SignedOff;
use openmind_core::merchant::MerchantState;
use openmind_core::money::Cents;
use openmind_core::report::Days;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::books::{
    BookRepo, CashCountRow, Checked, EntryRow, JournalAsked, JournalRow, LastEntry, MerchantRow,
    Source, Standing,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, cents, chosen, first, json, maybe_parsed, maybe_time, number, parsed, time, word,
};

/// A line of business, and since when it runs here.
type LineSince = (Business, Option<Timestamp>);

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
    fn lines(&self) -> Result<BTreeMap<Id<Merchant>, Vec<LineSince>>, DbFault> {
        let mut lines: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let found = self.0.rows(
            "SELECT merchant_id, line, live_from_at FROM merchant_lines",
            &[],
            |row| {
                let since = (chosen(row, "line")?, maybe_time(row, "live_from_at")?);
                Ok((parsed(row, "merchant_id")?, since))
            },
        )?;
        for (merchant, since) in found {
            lines.entry(merchant).or_default().push(since);
        }
        Ok(lines)
    }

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

    /// What the books say about a part of them.
    fn written(&self, part: CheckedPart, merchant: &Id<Merchant>) -> Result<Cents, DbFault> {
        let Some(account) = part.account() else {
            return self.unequal(merchant);
        };
        self.one_sum(
            "SELECT coalesce(sum(amount_cents), 0) AS n
             FROM journal_entries JOIN journal_lines USING (entry_id)
             WHERE merchant_id = ? AND account = ?",
            &[merchant.as_str().into(), account.word().into()],
        )
    }

    /// The checks of everything that has an account of its own. All accounts are added up in one go,
    /// because everyone waits while a restore asks this.
    pub(crate) fn compare_accounts(&self, merchant: &Id<Merchant>) -> Result<Vec<Check>, DbFault> {
        let written = self.0.rows(
            "SELECT account, sum(amount_cents) AS n
             FROM journal_lines JOIN journal_entries USING (entry_id)
             WHERE merchant_id = ? GROUP BY account",
            &[merchant.as_str().into()],
            |row| Ok((row.text("account")?, cents(row, "n")?)),
        )?;
        let accounts = COUNTED.iter().filter_map(|(part, sql)| {
            let account = part.account()?;
            Some((*part, account.word(), sql))
        });
        let checks = accounts.map(|(part, account, sql)| {
            let books = written.iter().find(|(name, _)| name == account);
            Ok(Check {
                part,
                books: books.map_or(Cents::ZERO, |(_, sum)| *sum),
                counted: self.one_sum(sql, &[merchant.as_str().into()])?,
            })
        });
        checks.collect()
    }

    /// By how much the sides of entries differ.
    fn unequal(&self, merchant: &Id<Merchant>) -> Result<Cents, DbFault> {
        self.one_sum(
            "SELECT coalesce(sum(abs(off)), 0) AS n FROM
               (SELECT sum(amount_cents) AS off
                FROM journal_entries JOIN journal_lines USING (entry_id)
                WHERE merchant_id = ? GROUP BY entry_id)",
            &[merchant.as_str().into()],
        )
    }

    fn one_sum(&self, sql: &'static str, about: &[SqlValue]) -> Result<Cents, DbFault> {
        let found = self.0.rows(sql, about, |row| cents(row, "n"))?;
        first(found).ok_or(DbFault::Corrupt { column: "n" })
    }
}

/// What each part of the books should say. A pass that is over has nothing left but the visits that
/// are not final yet. The price of a membership is with its periods. A gift card that several
/// payments paid is void once the first of them goes back, and the rest is still owed.
///
/// What the old system still keeps while a studio changes over one line at a time, is not in our
/// books yet.
const COUNTED: [(CheckedPart, &str); 6] = [
    (CheckedPart::Entries, "SELECT 0 AS n WHERE ?1 IS NOT NULL"),
    (
        CheckedPart::Receivable,
        "SELECT coalesce(sum(total_cents), 0) AS n FROM orders
         WHERE merchant_id = ?1 AND state = 'awaiting_payment' AND channel = 'billing'",
    ),
    (
        CheckedPart::DeferredRevenue,
        "WITH used AS (
           SELECT entitlement_id, sum(u.uses) AS uses, sum(u.value_cents) AS value_cents,
             sum(iif(earned_uses.use_id IS NULL, u.value_cents, 0)) AS waiting_cents
           FROM entitlements JOIN entitlement_uses u USING (entitlement_id)
             LEFT JOIN earned_uses USING (use_id)
           WHERE merchant_id = ?1 AND source <> 'membership' GROUP BY entitlement_id)
         SELECT (SELECT coalesce(sum(earned_cents - amount_cents), 0)
             FROM billing_periods JOIN memberships USING (membership_id) WHERE merchant_id = ?1
               AND NOT EXISTS (SELECT 1 FROM followed WHERE our_id = membership_id))
           - (SELECT coalesce(sum(coalesce(used.waiting_cents, 0)
               + iif(state IN ('expired', 'void') OR coalesce(used.uses, 0) >= uses_granted, 0,
                   e.value_cents - coalesce(used.value_cents, 0))), 0)
             FROM entitlements e LEFT JOIN used USING (entitlement_id)
             WHERE merchant_id = ?1 AND source <> 'membership'
               AND NOT EXISTS (SELECT 1 FROM followed WHERE our_id = e.entitlement_id)) AS n",
    ),
    (
        CheckedPart::GiftCardLiability,
        "SELECT -coalesce(sum(amount_cents - iif(state = 'void', (
             SELECT coalesce(sum(r.amount_cents), 0)
             FROM refund_parts JOIN refunds r USING (refund_id)
             WHERE order_line_id = c.order_line_id AND r.state <> 'failed'), 0)), 0) AS n
         FROM gift_cards c WHERE merchant_id = ?1 AND state IN ('active', 'void')
           AND NOT EXISTS (SELECT 1 FROM followed WHERE our_id = gift_card_id)",
    ),
    (
        CheckedPart::ClientCredit,
        "SELECT -coalesce(sum(amount_cents), 0) AS n FROM credit_moves WHERE merchant_id = ?1
           AND NOT EXISTS (SELECT 1 FROM followed WHERE our_id = move_id)",
    ),
    (
        CheckedPart::InstructorPayable,
        "SELECT coalesce(sum(iif(paid_on IS NULL, 0, to_pay_cents) - total_cents), 0) AS n
         FROM pay_statements JOIN studios USING (studio_id) WHERE merchant_id = ?1",
    ),
];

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
        let lines = self.lines()?;
        self.0.rows(
            "SELECT merchant_id, name, currency, time_zone, tax_mode, state, live_from_at FROM merchants
             ORDER BY created_at, merchant_id",
            &[],
            |row| {
                let id = parsed(row, "merchant_id")?;
                Ok(MerchantRow {
                    lines: Lines::new(lines.get(&id).cloned().unwrap_or_default()),
                    id,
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

    fn compare(&self, merchant: &Id<Merchant>) -> Result<Vec<Check>, DbFault> {
        let checks = COUNTED.iter().map(|(part, sql)| {
            Ok(Check {
                part: *part,
                books: self.written(*part, merchant)?,
                counted: self.one_sum(sql, &[merchant.as_str().into()])?,
            })
        });
        checks.collect()
    }

    fn keep_check(&self, merchant: &Id<Merchant>, checked: &Checked) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR REPLACE INTO book_checks (merchant_id, at, off_json) VALUES (?, ?, ?)",
            &[
                merchant.as_str().into(),
                at(checked.at),
                as_json(&checked.off)?,
            ],
        )?;
        Ok(())
    }

    fn last_check(&self, merchant: &Id<Merchant>) -> Result<Option<Checked>, DbFault> {
        let found = self.0.rows(
            "SELECT at, off_json FROM book_checks WHERE merchant_id = ?",
            &[merchant.as_str().into()],
            |row| {
                Ok(Checked {
                    at: time(row, "at")?,
                    off: json(row, "off_json")?,
                })
            },
        )?;
        Ok(first(found))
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

    fn begin_lines(&self, merchant: &Id<Merchant>) -> Result<(), DbFault> {
        for line in Business::ALL {
            self.0.run(
                "INSERT INTO merchant_lines (merchant_id, line) VALUES (?, ?)",
                &[merchant.as_str().into(), word(&line)?],
            )?;
        }
        Ok(())
    }

    fn start_line(
        &self,
        merchant: &Id<Merchant>,
        line: Business,
        signed: &SignedOff,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE merchant_lines SET live_from_at = ?, signed_json = ?
             WHERE merchant_id = ? AND line = ? AND live_from_at IS NULL",
            &[
                at(now),
                as_json(signed)?,
                merchant.as_str().into(),
                word(&line)?,
            ],
        )?;
        Ok(())
    }

    fn set_state(&self, merchant: &Id<Merchant>, state: MerchantState) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE merchants SET state = ? WHERE merchant_id = ?",
            &[word(&state)?, merchant.as_str().into()],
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

    fn journal(&self, asked: JournalAsked<'_>) -> Result<Vec<JournalRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT e.*, l.account, l.amount_cents, l.other_merchant_id, s.name AS studio, x.payee
             FROM (SELECT * FROM journal_entries
                   WHERE merchant_id = ?1 AND on_day BETWEEN ?2 AND ?3 AND (?4 IS NULL
                     OR (on_day, entry_id) > (SELECT on_day, entry_id FROM journal_entries
                                              WHERE entry_id = ?4))
                   ORDER BY on_day, entry_id LIMIT ?5) AS e
               JOIN journal_lines AS l USING (entry_id)
               LEFT JOIN studios AS s USING (studio_id)
               LEFT JOIN journal_entries AS wrong ON wrong.entry_id = e.reverses
               LEFT JOIN expenses AS x ON x.expense_id = coalesce(wrong.source_id, e.source_id)
             ORDER BY e.on_day, e.entry_id, l.line",
            &[
                asked.merchant.as_str().into(),
                day(asked.from),
                day(asked.until),
                asked.after.map(Id::as_str).into(),
                i64::from(asked.most).into(),
            ],
            |row| {
                Ok(JournalRow {
                    id: parsed(row, "entry_id")?,
                    on_day: parsed(row, "on_day")?,
                    kind: chosen(row, "kind")?,
                    source: Source {
                        kind: chosen(row, "source_kind")?,
                        id: row.text("source_id")?,
                    },
                    studio: row.maybe_text("studio")?,
                    payee: row.maybe_text("payee")?,
                    lines: vec![line(row)?],
                })
            },
        )?;
        let mut entries: Vec<JournalRow> = Vec::new();
        for row in rows {
            match entries.last_mut() {
                Some(last) if last.id == row.id => last.lines.extend(row.lines),
                Some(_) | None => entries.push(row),
            }
        }
        Ok(entries)
    }

    fn has_entries(
        &self,
        merchant: &Id<Merchant>,
        from: Date,
        until: Date,
    ) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM journal_entries
             WHERE merchant_id = ? AND on_day >= ? AND on_day <= ? LIMIT 1",
            &[merchant.as_str().into(), day(from), day(until)],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn first_and_last(&self, merchant: &Id<Merchant>) -> Result<Option<(Date, Date)>, DbFault> {
        // One question for each end, because only then the index answers it at once.
        let found = self.0.rows(
            "SELECT (SELECT min(on_day) FROM journal_entries WHERE merchant_id = ?1) AS first,
               (SELECT max(on_day) FROM journal_entries WHERE merchant_id = ?1) AS last",
            &[merchant.as_str().into()],
            |row| Ok(maybe_parsed(row, "first")?.zip(maybe_parsed(row, "last")?)),
        )?;
        Ok(first(found).flatten())
    }

    fn busy_days(
        &self,
        merchant: &Id<Merchant>,
        days: Days,
    ) -> Result<BTreeMap<Date, u32>, DbFault> {
        let found = self.0.rows(
            "SELECT on_day, count(*) AS size FROM journal_entries
             WHERE merchant_id = ? AND on_day BETWEEN ? AND ? GROUP BY on_day",
            &[
                merchant.as_str().into(),
                day(days.from()),
                day(days.until()),
            ],
            |row| Ok((parsed(row, "on_day")?, number(row, "size")?)),
        )?;
        Ok(found.into_iter().collect())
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
