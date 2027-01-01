//! Everything the database holds, out and in again.

use jiff::Timestamp;
use openmind_core::backup::Line;
use openmind_ports::backups::Copier;
use openmind_ports::database::{Database, DbFault, Sql, Table};
use openmind_ports::two_texts;

use crate::migrations::{self, MigrateFault};
use crate::repos::SqlStore;

/// Written by the migrations themselves.
const STEPS: &str = "schema_steps";
const READERS: &str = "schema_readers";
/// Of rows that go in at once. The platform takes no longer text than 2 MB.
const LONGEST: usize = 500_000;
/// Rows that come out at once.
const PAGE: u16 = 500;

/// Each table after those its rows point to. Otherwise a restore looks for the children of every
/// parent it adds, which takes hours in a large database.
pub(crate) fn tables(tx: &impl Sql) -> Result<Vec<Table>, DbFault> {
    let mut left = tx.tables()?;
    left.retain(|table| table.name() != STEPS && table.name() != READERS);
    let mut sorted: Vec<Table> = Vec::new();
    while !left.is_empty() {
        let next = next_of(&left);
        sorted.push(left.remove(next));
    }
    Ok(sorted)
}

/// Goes from the first table to one it waits for, and on, until none is waited for. Tables that
/// point to each other have no order, so it also ends where it has been.
fn next_of(left: &[Table]) -> usize {
    let mut been = vec![0];
    loop {
        let at = been.last().copied().unwrap_or_default();
        let parents = left.get(at).map_or(&[][..], Table::parents);
        let waits_for = |table: &Table| parents.iter().any(|parent| parent == table.name());
        let mut others = left.iter().enumerate();
        match others.find(|(place, table)| waits_for(table) && !been.contains(place)) {
            Some((parent, _)) => been.push(parent),
            None => return at,
        }
    }
}

/// Reads everything, some rows at a time. So whoever must not hold others up can pause in between.
#[derive(Debug)]
pub struct Reading {
    /// The last one is next.
    left: Vec<Table>,
    after: Option<String>,
}

impl Reading {
    pub fn begin(tx: &impl Sql) -> Result<Self, DbFault> {
        let mut left = tables(tx)?;
        left.reverse();
        Ok(Self { left, after: None })
    }

    /// Hands out the next rows. Answers whether there may be more.
    pub fn go_on(&mut self, tx: &impl Sql, each: Each<'_>) -> Result<bool, DbFault> {
        let Some(table) = self.left.last() else {
            return Ok(false);
        };
        let after = self.after.as_deref();
        if after.is_none() {
            each(Line::Table(table.name()))?;
        }
        let page = tx.page(table, after, PAGE);
        // Long rows do not fit together, so they come one by one.
        let page = page.or_else(|_| tx.page(table, after, 1))?;
        let Some(page) = page else {
            self.left.pop();
            self.after = None;
            return Ok(true);
        };
        for row in page.rows.lines() {
            each(Line::Row(row))?;
        }
        self.after = Some(page.last);
        Ok(true)
    }
}

impl<D: Database> Copier for SqlStore<D> {
    fn schema_version(&self) -> Result<u32, DbFault> {
        self.0.look(|tx| {
            let found = tx.rows("SELECT count(*) AS n FROM schema_steps", &[], |row| {
                row.int("n")
            })?;
            let count = found
                .first()
                .copied()
                .ok_or(DbFault::Corrupt { column: "n" })?;
            u32::try_from(count).map_err(|_| DbFault::Corrupt { column: "n" })
        })
    }

    fn knows_steps(&self) -> u32 {
        u32::try_from(migrations::ALL.len()).unwrap_or(u32::MAX)
    }

    fn copy_out(&self, each: Each<'_>) -> Result<(), DbFault> {
        self.0.look(|tx| {
            let mut reading = Reading::begin(tx)?;
            while reading.go_on(tx, each)? {}
            Ok(())
        })
    }
}

/// Fills an empty database with a copy. The tables have the shape they had when it was made, until
/// the migrations run again.
#[derive(Debug)]
pub struct Filling {
    tables: Vec<Table>,
    open: Option<Table>,
    /// Rows that wait to go into their table together.
    rows: String,
}

impl Filling {
    pub fn begin(
        database: &impl Database,
        schema_version: u32,
        now: Timestamp,
    ) -> Result<Self, MigrateFault> {
        let version = usize::try_from(schema_version).unwrap_or(usize::MAX);
        let Some(then) = migrations::ALL.get(..version) else {
            let version = i64::from(schema_version);
            return Err(MigrateFault::NewerDatabase { version });
        };
        migrations::migrate(database, then, now)?;
        Ok(Self {
            tables: database.look(tables)?,
            open: None,
            rows: String::new(),
        })
    }

    /// In this transaction a row may come before another of its table that it points to. All of
    /// it is checked at the end.
    pub fn check_later(tx: &impl Sql) -> Result<(), DbFault> {
        tx.script(two_texts!(
            sqlite: "PRAGMA defer_foreign_keys = ON",
            postgres: "SET CONSTRAINTS ALL DEFERRED",
        ))
    }

    pub fn add(&mut self, tx: &impl Sql, line: Line<'_>) -> Result<(), DbFault> {
        match line {
            Line::Table(name) => {
                self.finish(tx)?;
                let known = self.tables.iter().find(|table| table.name() == name);
                let known = known.ok_or(DbFault::Corrupt { column: "table" })?;
                self.open = Some(known.clone());
            }
            Line::Row(row) => {
                if self.rows.len().saturating_add(row.len()) > LONGEST {
                    self.finish(tx)?;
                }
                self.rows.push(if self.rows.is_empty() { '[' } else { ',' });
                self.rows.push_str(row);
            }
        }
        Ok(())
    }

    /// Writes the rows that still wait.
    pub fn finish(&mut self, tx: &impl Sql) -> Result<(), DbFault> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let table = self.open.as_ref();
        let table = table.ok_or(DbFault::Corrupt { column: "table" })?;
        self.rows.push(']');
        tx.fill(table, &self.rows)?;
        self.rows.clear();
        Ok(())
    }
}

/// Where each line goes.
pub type Each<'a> = &'a mut dyn FnMut(Line<'_>) -> Result<(), DbFault>;

/// Fills an empty database in one go, all or nothing. `feed` hands in the lines.
pub fn restore(
    database: &impl Database,
    (schema_version, now): (u32, Timestamp),
    feed: impl FnOnce(Each<'_>) -> Result<(), DbFault>,
) -> Result<(), MigrateFault> {
    let mut filling = Filling::begin(database, schema_version, now)?;
    database.transact(|tx| {
        Filling::check_later(tx)?;
        feed(&mut |line| filling.add(tx, line))?;
        filling.finish(tx)
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use openmind_core::backup::Tally;
    use openmind_testkit::sqlite::Sqlite;

    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn lines(store: &SqlStore<Sqlite>) -> Vec<(bool, String)> {
        let mut lines = Vec::new();
        let copied = store.copy_out(&mut |line| {
            lines.push(match line {
                Line::Table(name) => (true, name.to_owned()),
                Line::Row(row) => (false, row.to_owned()),
            });
            Ok(())
        });
        copied.unwrap();
        lines
    }

    fn feed(lines: &[(bool, String)], each: Each<'_>) -> Result<(), DbFault> {
        lines.iter().try_for_each(|(is_table, text)| {
            each(if *is_table {
                Line::Table(text)
            } else {
                Line::Row(text)
            })
        })
    }

    fn studio(steps: usize) -> SqlStore<Sqlite> {
        let database = Sqlite::new().unwrap();
        migrations::migrate(&database, &migrations::ALL[..steps], NOW).unwrap();
        let long = "x".repeat(LONGEST / 2);
        let filled = database.transact(|tx| {
            for name in ["Ana", "Bo", "Cy"].into_iter().chain([long.as_str(); 10]) {
                tx.run(
                    "INSERT INTO people (person_id, given_name, family_name, state, created_at,
                       updated_at)
                     SELECT 'per_' || count(*), ?, 'Diaz', 'active', 0, 0 FROM people",
                    &[name.into()],
                )?;
            }
            tx.script(
                "INSERT INTO passwords (person_id, hash, changed_at) VALUES ('per_2', 'h', 0)",
            )
        });
        filled.unwrap();
        SqlStore(database)
    }

    #[test]
    fn a_copy_goes_into_an_empty_database_and_comes_out_equal() {
        let before = lines(&studio(migrations::ALL.len()));
        assert!(!before.contains(&(true, STEPS.to_owned())));
        assert!(!before.contains(&(true, READERS.to_owned())));
        let empty = Sqlite::new().unwrap();
        let version = u32::try_from(migrations::ALL.len()).unwrap();
        restore(&empty, (version, NOW), |each| feed(&before, each)).unwrap();
        assert_eq!(lines(&SqlStore(empty)), before);
    }

    #[test]
    fn a_release_says_how_many_steps_the_database_has_seen() {
        let store = studio(3);
        assert_eq!(store.schema_version(), Ok(3));
        let known = u32::try_from(migrations::ALL.len()).unwrap();
        assert_eq!(store.knows_steps(), known);
    }

    #[test]
    fn every_table_comes_after_those_it_points_to() {
        let store = studio(migrations::ALL.len());
        let sorted = store.0.look(tables).unwrap();
        for (at, table) in sorted.iter().enumerate() {
            let before: Vec<_> = sorted[..at].iter().map(Table::name).collect();
            for parent in table.parents() {
                let parent = sorted.iter().find(|table| table.name() == parent).unwrap();
                // An experiment points to the version that won, and each version to its experiment.
                let both = parent.parents().iter().any(|name| name == table.name());
                assert!(both || before.contains(&parent.name()), "{}", table.name());
            }
        }
    }

    #[test]
    fn a_copy_from_an_older_release_is_brought_to_the_shape_of_this_one() {
        let before = lines(&studio(3));
        let empty = Sqlite::new().unwrap();
        restore(&empty, (3, NOW), |each| feed(&before, each)).unwrap();
        assert_eq!(
            migrations::migrate(&empty, migrations::ALL, NOW),
            Ok(migrations::ALL.len() - 3)
        );
        let newer = restore(&Sqlite::new().unwrap(), (999, NOW), |_| Ok(()));
        assert_eq!(newer, Err(MigrateFault::NewerDatabase { version: 999 }));
    }

    #[test]
    fn a_copy_that_does_not_hold_together_is_refused_whole() {
        let mut broken = lines(&studio(3));
        broken.retain(|(_, text)| !text.contains("\"per_2\",\"Cy\""));
        let empty = Sqlite::new().unwrap();
        let refused = restore(&empty, (3, NOW), |each| feed(&broken, each));
        assert!(matches!(
            refused,
            Err(MigrateFault::Db(DbFault::Constraint(_)))
        ));
        let mut tally = Tally::default();
        let store = SqlStore(empty);
        let look = store.copy_out(&mut |line| {
            tally.add(line);
            Ok(())
        });
        look.unwrap();
        assert!(tally.finish().iter().all(|table| table.rows == 0));
        let odd = [(true, "no_such_table".to_owned())];
        let refused = restore(&store.0, (3, NOW), |each| feed(&odd, each));
        assert!(refused.is_err());
    }
}
