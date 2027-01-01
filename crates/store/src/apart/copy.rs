//! The copy itself: a database of its own that is told what to hold, and counts.

use std::sync::LazyLock;

use jiff::Timestamp;
use openmind_core::backup::Stock;
use openmind_core::books::Check;
use openmind_core::id::{Id, Merchant};
use openmind_core::ledger::Place;
use openmind_ports::apart::{Batch, Count, Filling, Numbers, Range, Rows, Stands};
use openmind_ports::database::{Database, DbFault, Sql, Table};
use openmind_ports::repos::books::BookRepo;
use openmind_ports::repos::change_sets::ChangeSetRepo;
use openmind_ports::repos::report_sales::ReportSalesRepo;
use openmind_ports::repos::reports::ReportRepo;
use sha2::{Digest, Sha256};

use super::TABLES;
use crate::columns::{at, first, time};
use crate::repos::SqlRepos;

const SCHEMA: &str = include_str!("schema.sql");
/// Of rows that go in at once.
const LONGEST: usize = 500_000;

static FORM: LazyLock<String> = LazyLock::new(|| openmind_core::keys::hex(&Sha256::digest(SCHEMA)));

/// What the tables of this release are told by. Another release may have others.
pub fn form() -> &'static str {
    &FORM
}

/// A database that holds nothing but the copy.
#[derive(Debug)]
pub struct CopyStore<D>(pub D);

impl<S: Sql> Numbers for SqlRepos<'_, S> {
    fn reports(&self) -> &dyn ReportRepo {
        self
    }

    fn report_sales(&self) -> &dyn ReportSalesRepo {
        self
    }

    fn name_of(&self, id: &str) -> Result<Option<String>, DbFault> {
        ChangeSetRepo::name_of(self, id)
    }

    fn compare_books(&self, merchant: &Id<Merchant>) -> Result<Vec<Check>, DbFault> {
        self.compare(merchant)
    }
}

impl<D: Database> CopyStore<D> {
    /// What it has. `None` if that is nothing, or what another release made. Then it has to be wiped
    /// before it begins.
    pub fn stands(&self) -> Result<Option<Stands>, DbFault> {
        self.0.look(stands)
    }

    /// In an empty database.
    pub fn begin(&self, place: &Place, now: Timestamp) -> Result<Stands, DbFault> {
        let begun = Stands {
            place: place.clone(),
            at: now,
            filling: TABLES.first().map(|(table, _)| Filling {
                table: (*table).to_owned(),
                after: None,
            }),
        };
        self.0.transact(|tx| {
            tx.script(SCHEMA)?;
            keep(tx, &begun)
        })?;
        Ok(begun)
    }

    /// Takes a batch if it goes on from here, all or nothing. Answers where it is now.
    pub fn take(&self, batch: &Batch) -> Result<Option<Stands>, DbFault> {
        self.0.transact(|tx| {
            let Some(now) = stands(tx)? else {
                return Ok(None);
            };
            let goes_on = batch.from == now.place
                && batch
                    .rows
                    .as_ref()
                    .is_none_or(|rows| now.filling.as_ref() == Some(&rows.of));
            if !goes_on {
                return Ok(Some(now));
            }
            let tables = tx.tables()?;
            for (name, change) in &batch.changes {
                tx.replay(&table(&tables, name)?, change)?;
            }
            if let Some(rows) = &batch.rows {
                fill(tx, &table(&tables, &rows.of.table)?, rows)?;
            }
            let filling = match &batch.rows {
                Some(rows) => rows.next.clone(),
                None => now.filling,
            };
            let now = Stands {
                place: batch.until.clone(),
                at: batch.at,
                filling,
            };
            keep(tx, &now)?;
            Ok(Some(now))
        })
    }

    pub fn count(&self, range: &Range) -> Result<Stock, DbFault> {
        self.0.look(|tx| {
            let table = table(&tx.tables()?, &range.table)?;
            tx.count(&table, range.after.as_deref(), range.at_most)
        })
    }

    /// Lets someone count, and nothing else.
    pub fn look(&self, work: Count<'_>) -> Result<(), DbFault> {
        self.0.look(|tx| work(&SqlRepos(tx)))
    }
}

fn stands(tx: &impl Sql) -> Result<Option<Stands>, DbFault> {
    let is_laid_out = tx.rows(
        "SELECT 1 AS n FROM sqlite_master WHERE type = 'table' AND name = '_copy'",
        &[],
        |row| row.int("n"),
    )?;
    if is_laid_out.is_empty() {
        return Ok(None);
    }
    let found = tx.rows(
        "SELECT number, mark, at, filling_json FROM _copy WHERE form = ?",
        &[form().into()],
        |row| {
            let filling = row.maybe_text("filling_json")?;
            let filling = filling
                .map(|filling| serde_json::from_str(&filling))
                .transpose();
            Ok(Stands {
                place: Place {
                    number: row.int("number")?,
                    mark: row.text("mark")?,
                },
                at: time(row, "at")?,
                filling: filling.map_err(|_| DbFault::Corrupt {
                    column: "filling_json",
                })?,
            })
        },
    )?;
    Ok(first(found))
}

fn keep(tx: &impl Sql, stands: &Stands) -> Result<(), DbFault> {
    let filling = stands.filling.as_ref().map(serde_json::to_string);
    let filling = filling.transpose().map_err(|_| DbFault::TooLarge)?;
    tx.run(
        "INSERT OR REPLACE INTO _copy (only_one, form, number, mark, at, filling_json)
         VALUES (1, ?, ?, ?, ?, ?)",
        &[
            form().into(),
            stands.place.number.into(),
            stands.place.mark.as_str().into(),
            at(stands.at),
            filling.as_deref().into(),
        ],
    )?;
    Ok(())
}

/// With the number of each row, where the live database keeps them by it.
fn table(tables: &[Table], name: &str) -> Result<Table, DbFault> {
    let table = tables.iter().find(|table| table.name() == name);
    Ok(table.ok_or(DbFault::Corrupt { column: "name" })?.numbered())
}

fn fill(tx: &impl Sql, table: &Table, rows: &Rows) -> Result<(), DbFault> {
    let mut some = String::new();
    for row in rows.rows.lines() {
        if some.len() > LONGEST {
            tx.fill(table, &format!("[{some}]"))?;
            some.clear();
        }
        if !some.is_empty() {
            some.push(',');
        }
        some.push_str(row);
    }
    if !some.is_empty() {
        tx.fill(table, &format!("[{some}]"))?;
    }
    rows.rests
        .iter()
        .try_for_each(|rest| tx.replay(table, rest))
}
