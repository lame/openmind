//! Everything the database holds, out and in again, a little at a time.
//!
//! Out: between two pages of rows come the changes that were made meanwhile, from the ledger. In:
//! the rows are gathered in tables beside the real ones, where a later change goes over an earlier
//! one, and then all of them take their place at once.

use jiff::Timestamp;
use openmind_core::backup::{Line, Manifest};
use openmind_ports::backups::{Copier, Copying, Each, Feed, Staging};
use openmind_ports::database::{Change, Database, DbFault, Dropped, Sql, Table};
use openmind_ports::two_texts;

use crate::ledger::{self, Said};
use crate::migrations::{self, MigrateFault};
use crate::repos::SqlStore;

/// Written by the migrations themselves.
const STEPS: &str = "schema_steps";
const READERS: &str = "schema_readers";
/// Of rows that go in at once. The platform takes no longer text than 2 MB.
const LONGEST: usize = 500_000;
/// Rows that come out at once, and changes.
const PAGE: u16 = 500;
/// Rows that are summed up at once.
const COUNTED: u32 = 2_000;
/// Who reads the ledger for a copy. There is one at a time.
const READER: &str = "full_copy";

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
struct Reading<'a, D: Database> {
    database: &'a D,
    /// The last one is next.
    left: Vec<Table>,
    after: Option<String>,
    /// How many rows the next page is asked for.
    most: u16,
    /// Those whose rows are still to be counted, and where that has come to in the last one.
    uncounted: Vec<Table>,
    counted: Option<String>,
    /// The last line of the ledger that was handed out.
    number: i64,
}

impl<D: Database> Drop for Reading<'_, D> {
    fn drop(&mut self) {
        // If it fails, the lines stay until the next copy begins.
        self.database
            .transact(|tx| ledger::sign_off(tx, READER))
            .ok();
    }
}

impl<'a, D: Database> Reading<'a, D> {
    fn begin(database: &'a D) -> Result<Self, DbFault> {
        database.transact(|tx| {
            let mut left = tables(tx)?;
            left.reverse();
            Ok(Self {
                database,
                left: left.iter().map(Table::numbered).collect(),
                uncounted: left.iter().map(Table::numbered).collect(),
                after: None,
                most: PAGE,
                counted: None,
                number: ledger::sign_up(tx, READER)?.number,
            })
        })
    }

    /// What changed since the last time comes before the next rows, because those are newer.
    /// Answers whether there is more. Then no rows may be read yet, because they would be newer
    /// than what was handed out.
    fn changes(&mut self, tx: &impl Sql, each: Each<'_>) -> Result<bool, DbFault> {
        if !ledger::stands_at(tx, READER, self.number)? {
            // A restore came between, or another copy.
            return Err(DbFault::Unavailable);
        }
        let lines = ledger::lines(tx, self.number, PAGE)?;
        let Some((last, _)) = lines.last() else {
            return Ok(false);
        };
        self.number = *last;
        for (_, said) in &lines {
            match said {
                Said::Row { table, change } => each(Line::Change { table, change })?,
                Said::End(_) => {}
                // The tables are others now.
                Said::Step { .. } | Said::Begin => return Err(DbFault::Unavailable),
            }
        }
        ledger::read_until(tx, READER, self.number)?;
        Ok(ledger::newest(tx)?.is_some_and(|place| place.number > self.number))
    }

    /// Hands out the next rows. Answers whether there may be more.
    fn rows(&mut self, tx: &impl Sql, each: Each<'_>) -> Result<bool, DbFault> {
        let Some(table) = self.left.last() else {
            return Ok(false);
        };
        let after = self.after.as_deref();
        if after.is_none() {
            let form = serde_json::to_string(table).map_err(|_| DbFault::TooLarge)?;
            each(Line::Table {
                name: table.name(),
                form: &form,
            })?;
        }
        let (page, most) = tx.page_that_fits(table, after, self.most)?;
        // Rows after long ones may be short again.
        self.most = most.saturating_mul(2).min(PAGE);
        let Some(page) = page else {
            self.left.pop();
            self.after = None;
            return Ok(true);
        };
        for row in page.rows.lines() {
            each(Line::Row(row))?;
        }
        if page.is_cut {
            for change in &tx.rests(table, &page.last)? {
                let table = table.name();
                each(Line::Change { table, change })?;
            }
        }
        self.after = Some(page.last);
        Ok(true)
    }

    /// Says what the next rows hold after all that was handed out. Counting all of them at one
    /// moment would make everyone wait.
    fn count(&mut self, tx: &impl Sql, each: Each<'_>) -> Result<bool, DbFault> {
        let Some(table) = self.uncounted.last() else {
            return Ok(false);
        };
        let stock = &tx.count(table, self.counted.as_deref(), COUNTED)?;
        let table = table.name();
        each(Line::Stock { table, stock })?;
        self.counted.clone_from(&stock.until);
        if self.counted.is_none() {
            self.uncounted.pop();
        }
        Ok(true)
    }
}

impl<D: Database> Copying for Reading<'_, D> {
    fn go_on(&mut self, each: Each<'_>) -> Result<bool, DbFault> {
        let database = self.database;
        // What someone wrote by hand gets its end here, or it would be counted and not handed out.
        ledger::change(database, |tx| {
            Ok(self.changes(tx, each)? || self.rows(tx, each)? || self.count(tx, each)?)
        })
    }

    fn finish(mut self: Box<Self>, each: Each<'_>) -> Result<(), DbFault> {
        let database = self.database;
        ledger::change(database, |tx| {
            while self.changes(tx, each)? || self.rows(tx, each)? || self.count(tx, each)? {}
            Ok(())
        })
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

    fn begin_copy(&self) -> Result<Box<dyn Copying + '_>, DbFault> {
        Ok(Box::new(Reading::begin(&self.0)?))
    }
}

/// Gathers a copy beside the real tables. It has the shape of the release that made it.
#[derive(Debug)]
struct Gathering<'a, D> {
    database: &'a D,
    tables: Vec<Table>,
    open: Option<Table>,
    /// Where the comparing has come to in the table that is compared.
    counted: Option<String>,
    /// Rows that wait to go into their table together.
    rows: String,
}

pub(crate) fn begin_staging<D: Database>(database: &D) -> Result<Box<dyn Staging + '_>, DbFault> {
    clear_staging(database)?;
    Ok(Box::new(Gathering {
        database,
        tables: Vec::new(),
        open: None,
        counted: None,
        rows: String::new(),
    }))
}

/// What a copy or a restore left when the instance was stopped in the middle of it. Otherwise all
/// changes would be kept for that copy until the next one.
pub fn tidy_up(database: &impl Database) -> Result<(), DbFault> {
    clear_staging(database)?;
    database.transact(|tx| ledger::sign_off(tx, READER))
}

/// Throws away what was gathered.
pub(crate) fn clear_staging(database: &impl Database) -> Result<(), DbFault> {
    for name in database.transact(Sql::staged)? {
        database.transact(|tx| tx.drop_one(Dropped::Staged(&name)))?;
    }
    Ok(())
}

impl<D: Database> Gathering<'_, D> {
    fn add(&mut self, tx: &impl Sql, line: Line<'_>) -> Result<(), DbFault> {
        match line {
            Line::Table { form, .. } => {
                self.put_rows(tx)?;
                let corrupt = |_| DbFault::Corrupt { column: "table" };
                let table: Table = serde_json::from_str(form).map_err(corrupt)?;
                tx.stage(&table)?;
                self.tables.push(table.clone());
                self.open = Some(table);
            }
            Line::Row(row) => {
                if self.rows.len().saturating_add(row.len()) > LONGEST {
                    self.put_rows(tx)?;
                }
                self.rows.push(if self.rows.is_empty() { '[' } else { ',' });
                self.rows.push_str(row);
            }
            Line::Change { table, change } => self.change(tx, table, change)?,
            Line::Stock { table, stock } => {
                self.put_rows(tx)?;
                let known = self.tables.iter().find(|known| known.name() == table);
                let known = known.ok_or(DbFault::Corrupt { column: "table" })?;
                // One more than the last ones, so that a row too many is seen.
                let is_last = u32::from(stock.until.is_none());
                let at_most = stock.rows.saturating_add(is_last);
                if tx.count(&known.staged(), self.counted.as_deref(), at_most)? != *stock {
                    return Err(DbFault::Corrupt { column: "rows" });
                }
                self.counted.clone_from(&stock.until);
            }
        }
        Ok(())
    }

    /// The change of a table that was not read yet is in its rows already.
    fn change(&mut self, tx: &impl Sql, table: &str, change: &Change) -> Result<(), DbFault> {
        self.put_rows(tx)?;
        match self.tables.iter().find(|known| known.name() == table) {
            Some(table) => tx.replay(&table.staged(), change),
            None => Ok(()),
        }
    }

    /// Writes the rows that still wait.
    fn put_rows(&mut self, tx: &impl Sql) -> Result<(), DbFault> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let table = self.open.as_ref();
        let table = table.ok_or(DbFault::Corrupt { column: "table" })?;
        self.rows.push(']');
        tx.fill(&table.staged(), &self.rows)?;
        self.rows.clear();
        Ok(())
    }
}

impl<D: Database> Staging for Gathering<'_, D> {
    fn take(&mut self, hand_in: Feed<'_>) -> Result<(), DbFault> {
        let database = self.database;
        database.transact(|tx| {
            hand_in(&mut |line| self.add(tx, line))?;
            self.put_rows(tx)
        })
    }
}

/// In this transaction a row may come before another that it points to. All of it is checked at the
/// end.
pub(crate) fn check_later(tx: &impl Sql) -> Result<(), DbFault> {
    tx.script(two_texts!(
        sqlite: "PRAGMA defer_foreign_keys = ON",
        postgres: "SET CONSTRAINTS ALL DEFERRED",
    ))
}

/// What was gathered takes its place in an empty database, in the shape it had when it was made.
/// Then the steps since then run.
///
/// It is one transaction, or a part of the one around it.
pub fn settle(
    database: &impl Database,
    manifest: &Manifest,
    now: Timestamp,
) -> Result<(), MigrateFault> {
    let version = usize::try_from(manifest.schema_version).unwrap_or(usize::MAX);
    let Some(then) = migrations::ALL.get(..version) else {
        let version = i64::from(manifest.schema_version);
        return Err(MigrateFault::NewerDatabase { version });
    };
    database.transact(|tx| {
        check_later(tx)?;
        migrations::migrate(database, then, now)?;
        let real = tables(tx)?;
        let mut wanted: Vec<_> = real
            .iter()
            .map(|table| table.staged().name().to_owned())
            .collect();
        wanted.sort();
        let mut staged = tx.staged()?;
        staged.sort();
        if staged != wanted {
            // It lacks a table of its release, or has one that its release did not know.
            return Err(DbFault::Corrupt { column: "table" }.into());
        }
        // What is in them was compared when they were gathered. Here everyone waits, so only what
        // must be is done, and the gathered tables go later.
        for table in &real {
            tx.settle(&table.numbered())?;
        }
        migrations::migrate(database, migrations::ALL, now)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use openmind_core::backup::FORM;
    use openmind_core::id::Id;
    use openmind_testkit::sqlite::Sqlite;
    use std::collections::BTreeMap;

    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn lines(store: &SqlStore<Sqlite>) -> Vec<String> {
        copied(store).0
    }

    /// The lines, and what each table holds after them.
    fn copied(store: &SqlStore<Sqlite>) -> (Vec<String>, BTreeMap<String, u64>) {
        let (mut lines, mut counts) = (Vec::new(), BTreeMap::new());
        let done = store.copy_out(&mut |line| {
            lines.push(line.text().unwrap().into_owned());
            if let Line::Stock { table, stock } = line {
                let count: &mut u64 = counts.entry(table.to_owned()).or_default();
                *count = count.saturating_add(stock.rows.into());
            }
            Ok(())
        });
        done.unwrap();
        (lines, counts)
    }

    fn manifest(steps: usize) -> Manifest {
        Manifest {
            form: FORM,
            backup_id: Id::example(1),
            schema_version: u32::try_from(steps).unwrap(),
            parts: 1,
            tables: Vec::new(),
        }
    }

    fn gather(store: &SqlStore<Sqlite>, lines: &[String]) -> Result<(), DbFault> {
        let mut staging = begin_staging(&store.0)?;
        for some in lines.chunks(100) {
            staging.take(&mut |each| {
                some.iter()
                    .try_for_each(|line| Line::read(line, &mut *each).unwrap())
            })?;
        }
        Ok(())
    }

    fn restored(steps: usize, lines: &[String]) -> Result<SqlStore<Sqlite>, MigrateFault> {
        let store = SqlStore(Sqlite::new().unwrap());
        gather(&store, lines)?;
        settle(&store.0, &manifest(steps), NOW)?;
        Ok(store)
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
        let steps = migrations::ALL.len();
        let (before, counts) = copied(&studio(steps));
        assert_eq!(counts["people"], 13);
        assert!(!counts.contains_key(STEPS) && !counts.contains_key(READERS));
        let after = restored(steps, &before).unwrap();
        assert_eq!(copied(&after), (before, counts));
    }

    /// Writes between any two steps of a copy: new rows, other keys, rows that go, long ones, and
    /// some by hand.
    fn disturb(database: &Sqlite, turn: i64) {
        let long = "\u{1}".repeat(300_000);
        let work = |tx: &_| {
            let number = [turn.into()];
            Sql::run(
                tx,
                "INSERT INTO tags VALUES ('tag_' || ?1, 'T' || ?1, '#336699', 'person', NULL, NULL)",
                &number,
            )?;
            Sql::run(
                tx,
                "UPDATE tags SET tag_id = 'moved_' || tag_id, name = 'X' || name
                 WHERE tag_id = 'tag_' || (?1 - 3)",
                &number,
            )?;
            Sql::run(
                tx,
                "DELETE FROM tags WHERE tag_id = 'moved_tag_' || (?1 - 7)",
                &number,
            )?;
            Sql::run(
                tx,
                "UPDATE people SET given_name = ?2, updated_at = ?1
                 WHERE person_id = 'per_' || (?1 % 13)",
                &[
                    turn.into(),
                    if turn % 25 == 0 { long.as_str() } else { "Di" }.into(),
                ],
            )
        };
        let done: Result<u64, DbFault> = if turn % 4 == 0 {
            database.transact(work)
        } else {
            ledger::change(database, work)
        };
        done.unwrap();
    }

    #[test]
    fn a_copy_has_what_changed_while_it_was_read() {
        let steps = migrations::ALL.len();
        let store = studio(steps);
        let mut lines = Vec::new();
        let mut each = |line: Line<'_>| {
            lines.push(line.text().unwrap().into_owned());
            Ok(())
        };
        let mut copying = store.begin_copy().unwrap();
        let mut turn = 0;
        while copying.go_on(&mut each).unwrap() {
            turn += 1;
            if turn < 400 {
                disturb(&store.0, turn);
            }
        }
        for late in 400..405 {
            disturb(&store.0, late);
        }
        copying.finish(&mut each).unwrap();
        assert!(turn > 230, "it takes many steps");
        let now = copied(&store);
        assert_eq!(copied(&restored(steps, &lines).unwrap()), now);
        let kept = store
            .0
            .look(|tx| tx.rows("SELECT count(*) AS n FROM _ledger", &[], |row| row.int("n")));
        assert_eq!(kept, Ok(vec![1]), "nothing is kept when nobody reads");
    }

    /// As many lines as are read at once, and the last one is the beginning of a long text.
    fn many_tags_and_a_long_one(tx: &impl Sql) -> Result<(), DbFault> {
        for number in 1..i64::from(PAGE) {
            tx.run(
                "INSERT INTO tags VALUES ('tag_' || ?1, 'T' || ?1, '#336699', 'person', NULL, NULL)",
                &[number.into()],
            )?;
        }
        let long = "x".repeat(300_000);
        tx.run(
            "UPDATE tags SET name = ? WHERE tag_id = 'tag_1'",
            &[long.as_str().into()],
        )?;
        Ok(())
    }

    /// The lines of a long text may stand in two bites of the ledger. What is read between them
    /// already has all of it.
    #[test]
    fn a_long_text_whose_lines_are_far_apart_is_not_doubled() {
        let steps = migrations::ALL.len();
        let store = studio(steps);
        let mut lines: Vec<String> = Vec::new();
        let mut copying = store.begin_copy().unwrap();
        let mut is_written = false;
        let sorted = store.0.look(tables).unwrap();
        let place = sorted.iter().position(|table| table.name() == "tags");
        // It is empty, so after its head comes the page of the tags.
        let before = sorted[place.unwrap() - 1].name();
        let before = format!("{{\"table\":\"{before}\"");
        loop {
            let goes_on = copying.go_on(&mut |line| {
                lines.push(line.text().unwrap().into_owned());
                Ok(())
            });
            if !goes_on.unwrap() {
                break;
            }
            let is_near = lines.last().is_some_and(|line| line.starts_with(&before));
            if is_near && !is_written {
                is_written = true;
                ledger::change(&store.0, many_tags_and_a_long_one).unwrap();
            }
        }
        copying
            .finish(&mut |line| {
                lines.push(line.text().unwrap().into_owned());
                Ok(())
            })
            .unwrap();
        assert!(is_written);
        assert_eq!(copied(&restored(steps, &lines).unwrap()), copied(&store));
    }

    #[test]
    fn a_copy_that_is_given_up_leaves_no_reader() {
        let store = studio(migrations::ALL.len());
        let mut copying = store.begin_copy().unwrap();
        copying.go_on(&mut |_| Ok(())).unwrap();
        drop(copying);
        let readers_of = |tx: &_| {
            Sql::rows(tx, "SELECT 1 AS n FROM _ledger_readers", &[], |row| {
                row.int("n")
            })
        };
        assert_eq!(store.0.look(readers_of), Ok(vec![]));
        // The instance ended in the middle of it, so nobody could sign off.
        std::mem::forget(store.begin_copy().unwrap());
        tidy_up(&store.0).unwrap();
        assert_eq!(store.0.look(readers_of), Ok(vec![]));

        let mut first = store.begin_copy().unwrap();
        store.0.transact(ledger::begin_anew).unwrap();
        assert_eq!(first.go_on(&mut |_| Ok(())), Err(DbFault::Unavailable));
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

    /// Otherwise each part of a large table would begin at its first row, and the time would grow
    /// with the square of its rows.
    #[test]
    fn the_key_of_every_table_finds_where_the_next_part_begins() {
        let store = studio(migrations::ALL.len());
        let plans = store.0.look(|tx| {
            let mut plans = Vec::new();
            let tables = tables(tx)?;
            let tables = tables.iter().map(Table::numbered);
            for (table, sql) in tables.flat_map(|table| {
                let parts = [table.count(false), table.page(false)];
                parts.map(|sql| (table.name().to_owned(), sql))
            }) {
                let sql: &'static str = format!("EXPLAIN QUERY PLAN {sql}").leak();
                let values = [r#"["a",1,1,1,1,1]"#.into(), 1.into()];
                let steps = tx.rows(sql, &values, |row| row.text("detail"))?;
                plans.push((table, steps.join("; ")));
            }
            Ok::<_, DbFault>(plans)
        });
        for (table, plan) in plans.unwrap() {
            // Its key has a rule about large and small letters. It has no more rows than people.
            if table == "referral_codes" {
                continue;
            }
            assert!(
                plan.contains(&format!("SEARCH {table} ")),
                "{table}: {plan}"
            );
        }
        let in_any_case = store.0.look(|tx| {
            tx.rows(
                "SELECT t.name AS name FROM pragma_table_list t JOIN pragma_index_list(t.name) i
                   JOIN pragma_index_xinfo(i.name) c
                 WHERE t.type = 'table' AND i.origin = 'pk' AND c.key = 1
                 GROUP BY t.name HAVING count(*) > 1 AND sum(c.coll <> 'BINARY') > 0",
                &[],
                |row| row.text("name"),
            )
        });
        assert_eq!(in_any_case, Ok(vec![]), "a copy has them in another order");
    }

    #[test]
    fn a_copy_from_an_older_release_is_brought_to_the_shape_of_this_one() {
        let (before, counts) = copied(&studio(3));
        let after = restored(3, &before).unwrap();
        let known = u32::try_from(migrations::ALL.len()).unwrap();
        assert_eq!(after.schema_version(), Ok(known));
        let now = copied(&after).1;
        assert_eq!(now["people"], counts["people"]);
        let newer = restored(999, &[]).map(drop);
        assert_eq!(newer, Err(MigrateFault::NewerDatabase { version: 999 }));
    }

    #[test]
    fn a_copy_that_does_not_hold_together_is_refused_whole() {
        let whole = lines(&studio(3));
        let mut broken = whole.clone();
        broken.retain(|line| !line.contains("\"per_2\",\"Cy\""));
        let fewer = Err(MigrateFault::Db(DbFault::Corrupt { column: "rows" }));
        assert_eq!(restored(3, &broken).map(drop), fewer);
        let mut other = whole.clone();
        for line in &mut other {
            *line = line.replace("\"per_2\",\"Cy\"", "\"per_2\",\"By\"");
        }
        assert_ne!(other, whole);
        assert_eq!(restored(3, &other).map(drop), fewer, "another letter");
        let (head, rest) = whole.split_first().unwrap();
        assert!(restored(3, rest).is_err(), "without {head}");

        let store = SqlStore(Sqlite::new().unwrap());
        let stranger =
            r#"{"table":"strangers","columns":["a"],"order":["a"],"primary":["a"],"texts":[]}"#;
        let more = [&whole[..], &[stranger.to_owned()]].concat();
        gather(&store, &more).unwrap();
        let refused = settle(&store.0, &manifest(3), NOW);
        let unknown = DbFault::Corrupt { column: "table" };
        assert_eq!(refused, Err(MigrateFault::Db(unknown.clone())));
        let missing = restored(3, &[]).map(drop);
        assert_eq!(missing, Err(MigrateFault::Db(unknown)), "no table at all");
        assert_eq!(
            store.0.look(Sql::tables),
            Ok(vec![]),
            "nothing took a place"
        );
        clear_staging(&store.0).unwrap();
        assert_eq!(store.0.look(Sql::staged), Ok(vec![]));
    }
}
