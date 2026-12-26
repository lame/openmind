//! Everything the database holds, out and in again.

use jiff::Timestamp;
use openmind_core::backup::Line;
use openmind_ports::backups::Copier;
use openmind_ports::database::{Database, DbFault, Sql, Table};

use crate::migrations::{self, MigrateFault};
use crate::repos::SqlStore;

/// Written by the migrations themselves.
const STEPS: &str = "schema_steps";
/// Of rows that go in at once. The platform takes no longer text than 2 MB.
const LONGEST: usize = 500_000;

fn tables(tx: &impl Sql) -> Result<impl Iterator<Item = Table>, DbFault> {
    let tables = tx.tables()?.into_iter();
    Ok(tables.filter(|table| table.name() != STEPS))
}

impl<D: Database> Copier for SqlStore<D> {
    fn schema_version(&self) -> u32 {
        u32::try_from(migrations::ALL.len()).unwrap_or(u32::MAX)
    }

    fn copy_out(
        &self,
        each: &mut dyn FnMut(Line<'_>) -> Result<(), DbFault>,
    ) -> Result<(), DbFault> {
        self.0.look(|tx| {
            for table in tables(tx)? {
                each(Line::Table(table.name()))?;
                tx.each_row(&table, &mut |row| each(Line::Row(row)))?;
            }
            Ok(())
        })
    }
}

/// Rows that wait to go into their table together.
struct Filling<'a, S> {
    tx: &'a S,
    tables: Vec<Table>,
    open: Option<Table>,
    rows: String,
}

impl<S: Sql> Filling<'_, S> {
    fn add(&mut self, line: Line<'_>) -> Result<(), DbFault> {
        match line {
            Line::Table(name) => {
                self.empty()?;
                let known = self.tables.iter().find(|table| table.name() == name);
                let known = known.ok_or(DbFault::Corrupt { column: "table" })?;
                self.open = Some(known.clone());
            }
            Line::Row(row) => {
                if self.rows.len().saturating_add(row.len()) > LONGEST {
                    self.empty()?;
                }
                self.rows.push(if self.rows.is_empty() { '[' } else { ',' });
                self.rows.push_str(row);
            }
        }
        Ok(())
    }

    fn empty(&mut self) -> Result<(), DbFault> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let table = self.open.as_ref();
        let table = table.ok_or(DbFault::Corrupt { column: "table" })?;
        self.rows.push(']');
        self.tx.fill(table, &self.rows)?;
        self.rows.clear();
        Ok(())
    }
}

/// Where each line goes.
pub type Each<'a> = &'a mut dyn FnMut(Line<'_>) -> Result<(), DbFault>;

/// Fills an empty database with a copy, all or nothing. The tables get the shape they had when it
/// was made, and only then that of today. `feed` hands in the lines.
pub fn restore(
    database: &impl Database,
    (schema_version, now): (u32, Timestamp),
    feed: impl FnOnce(Each<'_>) -> Result<(), DbFault>,
) -> Result<(), MigrateFault> {
    let version = usize::try_from(schema_version).unwrap_or(usize::MAX);
    let Some(then) = migrations::ALL.get(..version) else {
        let version = i64::from(schema_version);
        return Err(MigrateFault::NewerDatabase { version });
    };
    migrations::migrate(database, then, now)?;
    database.transact(|tx| {
        // A row may come before the one it points to. All of it is checked at the end.
        tx.script("PRAGMA defer_foreign_keys = ON")?;
        let mut filling = Filling {
            tx,
            tables: tables(tx)?.collect(),
            open: None,
            rows: String::new(),
        };
        feed(&mut |line| filling.add(line))?;
        filling.empty()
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
            for name in ["Ana", "Bo", "Cy", &long, &long] {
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
        let empty = Sqlite::new().unwrap();
        let version = u32::try_from(migrations::ALL.len()).unwrap();
        restore(&empty, (version, NOW), |each| feed(&before, each)).unwrap();
        assert_eq!(lines(&SqlStore(empty)), before);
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
