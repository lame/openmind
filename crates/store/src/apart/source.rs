//! What the live database tells the copy. Only the columns in [`TABLES`] leave it.

use std::cell::OnceCell;
use std::fmt;

use jiff::Timestamp;
use openmind_core::backup::{Change, Stock};
use openmind_core::ledger::{Mark, Place, Said};
use openmind_ports::apart::{Batch, Filling, Next, Original, Range, Rows, Stands};
use openmind_ports::database::{Database, DbFault, Sql, Table};
use serde_json::value::RawValue;

use super::TABLES;
use crate::ledger;

/// Who reads the ledger for the copy.
const READER: &str = "reports";
/// Lines that are read at once.
const LINES: u16 = 500;
/// Lines of one change that are taken together. One that is longer is rather filled anew.
const LONGEST_CHANGE: usize = 20_000;
/// Bytes of one change.
const LARGEST_CHANGE: usize = 10_000_000;
/// Rows that fill the copy at once.
const PAGE: u16 = 500;
/// Columns in a group of a row: [`openmind_core::backup::Change`].
const GROUP: usize = 30;

/// A table of the copy, as the live database has it.
#[derive(Clone, Debug)]
struct Copied {
    /// With the columns of the copy alone.
    only: Table,
    /// Where each of these columns is in a line of the ledger.
    places: Vec<usize>,
}

/// What of each table is copied. It is worked out once, because the schema stays as it is for as long
/// as the program runs.
#[derive(Debug, Default)]
pub struct Wanted(OnceCell<Vec<Copied>>);

impl Wanted {
    fn read(&self, tx: &impl Sql) -> Result<&[Copied], DbFault> {
        if self.0.get().is_none() {
            let found = copied(tx)?;
            self.0.set(found).ok();
        }
        self.0.get().map(Vec::as_slice).ok_or(DbFault::Unavailable)
    }
}

const MISSING: DbFault = DbFault::Corrupt { column: "name" };

fn copied(tx: &impl Sql) -> Result<Vec<Copied>, DbFault> {
    let live = tx.tables()?;
    let copied = TABLES.iter().map(|(name, columns)| {
        let table = live.iter().find(|table| table.name() == *name);
        let table = table.ok_or(MISSING)?;
        let only = table.only(columns).ok_or(MISSING)?;
        let all = table.numbered();
        let place = |wanted: &&str| all.columns().iter().position(|column| column == wanted);
        let places: Option<Vec<_>> = columns.iter().map(place).collect();
        let places = places.ok_or(MISSING)?;
        Ok(Copied { only, places })
    });
    copied.collect()
}

fn of<'a>(wanted: &'a [Copied], name: &str) -> Option<&'a Copied> {
    wanted.iter().find(|table| table.only.name() == name)
}

fn for_copy(wanted: &[Copied], said: Said) -> Result<Option<(String, Change)>, DbFault> {
    let Said::Row { table, change } = said else {
        return Ok(None);
    };
    let change = match of(wanted, &table) {
        Some(copied) => copied.change(change)?,
        None => None,
    };
    Ok(change.map(|change| (table, change)))
}

impl Copied {
    /// The same change, with the columns of the copy alone. `None` if it is about another column.
    fn change(&self, change: Change) -> Result<Option<Change>, DbFault> {
        Ok(match change {
            Change::Put { was, row } => Some(Change::Put {
                was,
                row: self.row(&row)?,
            }),
            Change::Rest { key, part, text } => {
                let part = self.places.iter().position(|place| *place == part);
                part.map(|part| Change::Rest { key, part, text })
            }
            Change::Gone { .. } => Some(change),
        })
    }

    fn row(&self, row: &str) -> Result<String, DbFault> {
        const WRONG: DbFault = DbFault::Corrupt { column: "body" };
        let groups: Vec<Vec<&RawValue>> = serde_json::from_str(row).map_err(|_| WRONG)?;
        let all: Vec<_> = groups.into_iter().flatten().collect();
        let some = self.places.iter().map(|place| all.get(*place).copied());
        let some: Option<Vec<_>> = some.collect();
        let some = some.ok_or(WRONG)?;
        let groups: Vec<_> = some.chunks(GROUP).collect();
        serde_json::to_string(&groups).map_err(|_| DbFault::TooLarge)
    }
}

/// The live database, for the copy that is filled from it.
#[derive(Clone, Copy)]
pub struct Source<'a, D> {
    pub database: &'a D,
    pub wanted: &'a Wanted,
}

impl<D> fmt::Debug for Source<'_, D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Source(..)")
    }
}

/// The lines of some whole changes.
struct Whole {
    lines: Vec<(i64, Said)>,
    until: Place,
    at: Timestamp,
}

enum Read {
    Nothing,
    Whole(Whole),
    /// One change is too long to be told.
    TooLong,
}

const fn is_end((_, said): &(i64, Said)) -> bool {
    matches!(said, Said::End(_))
}

const fn size((_, said): &(i64, Said)) -> usize {
    match said {
        Said::Row { change, .. } => match change {
            Change::Put { row, .. } => row.len(),
            Change::Rest { text, .. } => text.len(),
            Change::Gone { .. } => 0,
        },
        Said::Step { .. } | Said::Begin | Said::End(_) => 0,
    }
}

/// Cuts off what comes after the last end. `None` if there is none.
fn whole(mut lines: Vec<(i64, Said)>) -> Result<Option<Whole>, DbFault> {
    let Some(last) = lines.iter().rposition(is_end) else {
        return Ok(None);
    };
    lines.truncate(last.saturating_add(1));
    let Some((number, Said::End(Mark { at_ms, mark, .. }))) = lines.pop() else {
        return Ok(None);
    };
    let at = Timestamp::from_millisecond(at_ms).map_err(|_| DbFault::Corrupt { column: "at" })?;
    let until = Place { number, mark };
    Ok(Some(Whole { lines, until, at }))
}

fn read(tx: &impl Sql, after: i64) -> Result<Read, DbFault> {
    let mut all: Vec<(i64, Said)> = Vec::new();
    let mut bytes = 0_usize;
    loop {
        let from = all.last().map_or(after, |(number, _)| *number);
        let some = ledger::lines(tx, from, LINES)?;
        if some.is_empty() && all.is_empty() {
            return Ok(Read::Nothing);
        }
        let is_over = {
            bytes = some.iter().map(size).fold(bytes, usize::saturating_add);
            some.is_empty() || all.len() > LONGEST_CHANGE || bytes > LARGEST_CHANGE
        };
        let has_end = some.iter().any(is_end);
        all.extend(some);
        if has_end {
            return Ok(whole(all)?.map_or(Read::TooLong, Read::Whole));
        }
        if is_over {
            return Ok(Read::TooLong);
        }
    }
}

/// Where filling goes on after the last row of this table.
fn after_table(name: &str) -> Option<Filling> {
    let mut tables = TABLES.iter().skip_while(|(table, _)| *table != name);
    tables.nth(1).map(|(table, _)| Filling {
        table: (*table).to_owned(),
        after: None,
    })
}

fn rows(tx: &impl Sql, wanted: &[Copied], filling: &Filling) -> Result<Rows, DbFault> {
    let table = &of(wanted, &filling.table).ok_or(MISSING)?.only;
    let (page, _) = tx.page_that_fits(table, filling.after.as_deref(), PAGE)?;
    let mut rows = Rows {
        of: filling.clone(),
        rows: String::new(),
        rests: Vec::new(),
        next: after_table(&filling.table),
    };
    if let Some(page) = page {
        if page.is_cut {
            rows.rests = tx.rests(table, &page.last)?;
        }
        rows.rows = page.rows;
        rows.next = Some(Filling {
            table: filling.table.clone(),
            after: Some(page.last),
        });
    }
    Ok(rows)
}

impl<D: Database> Source<'_, D> {
    fn batch(&self, tx: &D::Tx, stands: &Stands) -> Result<Next, DbFault> {
        let wanted = self.wanted.read(tx)?;
        let mut batch = Batch {
            from: stands.place.clone(),
            changes: Vec::new(),
            until: stands.place.clone(),
            at: stands.at,
            rows: None,
        };
        let mut is_new = false;
        match read(tx, stands.place.number)? {
            Read::TooLong => return Ok(Next::BeginAnew),
            Read::Nothing => {}
            Read::Whole(whole) => {
                is_new = true;
                // The tables are others now.
                let is_other = |said: &Said| matches!(said, Said::Step { .. } | Said::Begin);
                if whole.lines.iter().any(|(_, said)| is_other(said)) {
                    return Ok(Next::BeginAnew);
                }
                for (_, said) in whole.lines {
                    batch.changes.extend(for_copy(wanted, said)?);
                }
                batch.until = whole.until;
                batch.at = whole.at;
            }
        }
        // Rows are read only once nothing is left before them, or they would be newer than the changes.
        let is_newest = ledger::newest(tx)?.is_none_or(|place| place.number == batch.until.number);
        if let Some(filling) = stands.filling.as_ref().filter(|_| is_newest) {
            batch.rows = Some(rows(tx, wanted, filling)?);
        } else if !is_new {
            return Ok(Next::Nothing);
        }
        Ok(Next::Batch(Box::new(batch)))
    }
}

impl<D: Database> Original for Source<'_, D> {
    fn begin(&self) -> Result<Place, DbFault> {
        self.database.transact(|tx| ledger::sign_up(tx, READER))
    }

    fn goes_on_from(&self, place: &Place) -> Result<bool, DbFault> {
        self.database
            .look(|tx| ledger::goes_on_from(tx, READER, place))
    }

    fn next(&self, stands: &Stands) -> Result<Next, DbFault> {
        // What someone wrote by hand gets its end here, or its rows would be read and not its lines.
        ledger::change(self.database, |tx| self.batch(tx, stands))
    }

    fn has_read(&self, place: &Place) -> Result<(), DbFault> {
        self.database
            .transact(|tx| ledger::read_until(tx, READER, place.number))
    }

    fn waiting(&self) -> Result<Option<i64>, DbFault> {
        self.database.look(|tx| ledger::waiting(tx, READER))
    }

    fn leave(&self) -> Result<(), DbFault> {
        self.database.transact(|tx| ledger::leave(tx, READER))
    }

    fn tidy(&self) -> Result<bool, DbFault> {
        self.database.transact(ledger::clear_some)
    }

    fn count(&self, range: &Range) -> Result<Stock, DbFault> {
        self.database.look(|tx| {
            let table = of(self.wanted.read(tx)?, &range.table).ok_or(MISSING)?;
            tx.count(&table.only, range.after.as_deref(), range.at_most)
        })
    }

    fn tables(&self) -> Vec<&'static str> {
        TABLES.iter().map(|(name, _)| *name).collect()
    }
}
