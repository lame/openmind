//! [`Database`] over rusqlite: the real `SQLite`, with the platform's limits.

use std::cell::Cell;
use std::ffi::c_int;
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::limits::Limit;
use rusqlite::types::{Assign, Null, ValueRef};
use rusqlite::{
    Connection, ErrorCode, OptionalExtension, Statement, StatementStatus, ToSql, params_from_iter,
};

use openmind_ports::database::{
    Change, ConstraintName, Database, DbFault, Dropped, Laid, Page, Row, Sql, SqlValue, Stock,
    Table, check_values, is_safe, statements, stock,
};

/// The platform takes no longer text or row.
const LONGEST_TEXT: i32 = 2_000_000;

/// What the platform allows a statement, so that one it would refuse fails in the fast tests too.
const LIMITS: [(Limit, i32); 7] = [
    (Limit::SQLITE_LIMIT_LENGTH, LONGEST_TEXT),
    (Limit::SQLITE_LIMIT_SQL_LENGTH, 100_000),
    (Limit::SQLITE_LIMIT_COLUMN, 100),
    (Limit::SQLITE_LIMIT_EXPR_DEPTH, 100),
    (Limit::SQLITE_LIMIT_COMPOUND_SELECT, 5),
    (Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH, 50),
    (Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 100),
];

/// To read a statement with all its triggers often takes longer than to run it, so as many are kept.
const READ_ONCE: usize = 300;

/// A database in memory. It is gone when this value is dropped.
#[derive(Debug)]
pub struct Sqlite(Statements);

/// The connection, how many statements went through it, and how many steps they took.
#[derive(Debug)]
pub struct Statements(Connection, Cell<usize>, Cell<u64>);

fn fault(error: &rusqlite::Error) -> DbFault {
    let refused = error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation);
    let rule = ConstraintName::read(&error.to_string());
    match rule {
        Some(rule) if refused => DbFault::Constraint(rule),
        _ => DbFault::Unavailable,
    }
}

impl Sqlite {
    pub fn new() -> Result<Self, DbFault> {
        Self::open(|_| Ok(()))
    }

    /// Another database that holds the same.
    pub fn copy(&self) -> Result<Self, DbFault> {
        Self::open(|to| {
            let copy = Backup::new(&self.0.0, to)?;
            copy.run_to_completion(c_int::MAX, Duration::ZERO, None)
        })
    }

    fn open(fill: impl FnOnce(&mut Connection) -> rusqlite::Result<()>) -> Result<Self, DbFault> {
        let mut connection = Connection::open_in_memory().map_err(|error| fault(&error))?;
        fill(&mut connection).map_err(|error| fault(&error))?;
        let database = Self(Statements(connection, Cell::new(0), Cell::new(0)));
        let connection = &database.0.0;
        for (limit, most) in LIMITS {
            connection
                .set_limit(limit, most)
                .map_err(|error| fault(&error))?;
        }
        connection.set_prepared_statement_cache_capacity(READ_ONCE);
        database.0.script("PRAGMA foreign_keys = ON")?;
        Ok(database)
    }

    /// Does what no rule would let through, as a fault of the disk or a wrong hand might.
    pub fn damage(&self, sql: &'static str) -> Result<(), DbFault> {
        self.0.script("PRAGMA foreign_keys = OFF")?;
        let done = self.0.script(sql);
        self.0.script("PRAGMA foreign_keys = ON")?;
        done
    }

    /// How many statements were sent until now, without the beginning and end of a transaction. Each
    /// is a way there and back once the database stands elsewhere.
    pub fn sent(&self) -> usize {
        self.0.1.get()
    }

    /// How many steps `SQLite` took until now for what an action runs. It counts the same on every
    /// computer, which no clock does.
    pub fn steps(&self) -> u64 {
        self.0.2.get()
    }

    fn within<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Statements) -> Result<T, E>,
        keep: Keep,
    ) -> Result<T, E> {
        let connection = &self.0.0;
        // As on the platform, one inside another undoes only its own part.
        if !connection.is_autocommit() {
            return self.0.part(work, keep);
        }
        let open = connection
            .unchecked_transaction()
            .map_err(|error| fault(&error))?;
        // Leaving early drops `open`, which undoes everything.
        let answer = work(&self.0)?;
        if matches!(keep, Keep::Changes) {
            open.commit().map_err(|error| fault(&error))?;
        }
        Ok(answer)
    }
}

impl Statements {
    fn note(&self) {
        self.1.set(self.1.get().saturating_add(1));
    }

    fn note_steps(&self, statement: &Statement<'_>) {
        let steps = statement.reset_status(StatementStatus::VmStep);
        let steps = u64::try_from(steps).unwrap_or_default();
        self.2.set(self.2.get().saturating_add(steps));
    }

    fn part<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, E>,
        keep: Keep,
    ) -> Result<T, E> {
        self.script("SAVEPOINT part")?;
        let answer = work(self);
        if answer.is_err() || matches!(keep, Keep::Nothing) {
            self.script("ROLLBACK TO part")?;
        }
        self.script("RELEASE part")?;
        answer
    }
}

#[derive(Clone, Copy)]
enum Keep {
    Changes,
    Nothing,
}

impl Database for Sqlite {
    type Tx = Statements;

    fn transact<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.within(work, Keep::Changes)
    }

    fn look<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.within(work, Keep::Nothing)
    }
}

struct Bound<'a>(&'a SqlValue);

impl ToSql for Bound<'_> {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        match self.0 {
            SqlValue::Null => Null.to_sql(to),
            SqlValue::Int(int) => int.to_sql(to),
            SqlValue::Text(text) => text.to_sql(to),
        }
    }
}

impl Sql for Statements {
    fn run(&self, sql: &'static str, values: &[SqlValue]) -> Result<u64, DbFault> {
        self.note();
        check_values(values)?;
        let mut statement = self.0.prepare_cached(sql).map_err(|error| fault(&error))?;
        let changed = statement.execute(params_from_iter(values.iter().map(Bound)));
        self.note_steps(&statement);
        let changed = changed.map_err(|error| fault(&error))?;
        u64::try_from(changed).map_err(|_| DbFault::TooLarge)
    }

    fn rows<T>(
        &self,
        sql: &'static str,
        values: &[SqlValue],
        read: impl Fn(&dyn Row) -> Result<T, DbFault>,
    ) -> Result<Vec<T>, DbFault> {
        self.note();
        check_values(values)?;
        let mut statement = self.0.prepare_cached(sql).map_err(|error| fault(&error))?;
        let mut found = statement
            .query(params_from_iter(values.iter().map(Bound)))
            .map_err(|error| fault(&error))?;
        let mut answers = Vec::new();
        while let Some(row) = found.next().map_err(|error| fault(&error))? {
            answers.push(read(&Found(row))?);
        }
        drop(found);
        self.note_steps(&statement);
        Ok(answers)
    }

    fn size_bytes(&self) -> Result<u64, DbFault> {
        let size =
            "SELECT page_count * page_size AS n FROM pragma_page_count(), pragma_page_size()";
        let size = self.0.query_row(size, [], |row| row.get("n"));
        let size: i64 = size.map_err(|error| fault(&error))?;
        u64::try_from(size).map_err(|_| DbFault::Corrupt { column: "n" })
    }

    fn script(&self, sql: &'static str) -> Result<(), DbFault> {
        self.note();
        self.0.execute_batch(sql).map_err(|error| fault(&error))
    }

    fn page(
        &self,
        table: &Table,
        after: Option<&str>,
        at_most: u16,
    ) -> Result<Option<Page>, DbFault> {
        self.note();
        let page = self
            .0
            .query_row(&table.page(after.is_none()), (after, at_most), |row| {
                let is_cut: Option<bool> = row.get("cut")?;
                let (rows, last): (Option<String>, Option<String>) =
                    (row.get("rows")?, row.get("last")?);
                Ok(rows.zip(last).map(|(rows, last)| Page {
                    rows,
                    last,
                    is_cut: is_cut == Some(true),
                }))
            });
        page.map_err(|error| fault(&error))
    }

    fn fill(&self, table: &Table, rows: &str) -> Result<(), DbFault> {
        self.note();
        let filled = self.0.execute(&table.fill(), [rows]);
        filled.map(drop).map_err(|error| fault(&error))
    }

    fn size(&self, table: &Table) -> Result<u64, DbFault> {
        self.note();
        let size = self.0.query_row(&table.size(), [], |row| row.get(0));
        let size: i64 = size.map_err(|error| fault(&error))?;
        u64::try_from(size).map_err(|_| DbFault::Corrupt { column: "n" })
    }

    fn count(&self, table: &Table, after: Option<&str>, at_most: u32) -> Result<Stock, DbFault> {
        self.note();
        let sql = table.count(after.is_none());
        let count = self.0.query_row(&sql, (after, at_most), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        });
        stock(count.map_err(|error| fault(&error))?, at_most)
    }

    fn record(&self, table: &Table) -> Result<(), DbFault> {
        let recorders = table.recorders();
        let made = self.0.execute_batch(&recorders.join(";\n"));
        made.map_err(|error| fault(&error))
    }

    fn replay(&self, table: &Table, change: &Change) -> Result<(), DbFault> {
        for (sql, values) in statements(change, table)? {
            let mut statement = self.0.prepare_cached(&sql).map_err(|error| fault(&error))?;
            let done = statement.execute(params_from_iter(values.iter().map(Bound)));
            done.map_err(|error| fault(&error))?;
        }
        Ok(())
    }

    fn rests(&self, table: &Table, key: &str) -> Result<Vec<Change>, DbFault> {
        let mut rests = Vec::new();
        for (part, sql) in table.rests() {
            let found = self.0.query_row(&sql, [key], |row| row.get("rest"));
            if let Some(text) = found.optional().map_err(|error| fault(&error))? {
                let key = key.to_owned();
                rests.push(Change::Rest { key, part, text });
            }
        }
        Ok(rests)
    }

    fn stage(&self, table: &Table) -> Result<(), DbFault> {
        let made = self.0.execute(&table.staged().create(), []);
        made.map(drop).map_err(|error| fault(&error))
    }

    fn settle(&self, table: &Table) -> Result<(), DbFault> {
        let settled = self.0.execute(&table.settle(), []);
        settled.map(drop).map_err(|error| fault(&error))
    }

    fn place(
        &self,
        table: &Table,
        after: Option<&str>,
        rows: u32,
    ) -> Result<Option<String>, DbFault> {
        self.note();
        let sql = table.place(after.is_none());
        let found = self
            .0
            .query_row(&sql, (after, rows), |row| row.get("place"));
        found.optional().map_err(|error| fault(&error))
    }

    fn build(
        &self,
        table: &Table,
        after: Option<&str>,
        until: Option<&str>,
    ) -> Result<(), DbFault> {
        let sql = table.build(after.is_none(), until.is_none());
        let built = self.0.execute(&sql, (after, until));
        built.map(drop).map_err(|error| fault(&error))
    }

    fn lay(&self, what: Laid<'_>) -> Result<(), DbFault> {
        let laid = self.0.execute(&what.sql()?, []);
        laid.map(drop).map_err(|error| fault(&error))
    }

    fn drop_one(&self, what: Dropped<'_>) -> Result<(), DbFault> {
        self.note();
        let mut statement = self.0.prepare(&what.sql()).map_err(|error| fault(&error))?;
        let dropped = statement.execute([]);
        self.note_steps(&statement);
        dropped.map(drop).map_err(|error| fault(&error))
    }

    fn aside<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self) -> Result<T, E>) -> Result<T, E> {
        self.script("SAVEPOINT aside")?;
        let answer = work(self);
        self.script("ROLLBACK TO aside; RELEASE aside")?;
        answer
    }
}

struct Found<'a>(&'a rusqlite::Row<'a>);

impl Found<'_> {
    fn value(&self, column: &'static str) -> Result<ValueRef<'_>, DbFault> {
        self.0
            .get_ref(column)
            .map_err(|_| DbFault::Corrupt { column })
    }
}

impl Row for Found<'_> {
    fn maybe_int(&self, column: &'static str) -> Result<Option<i64>, DbFault> {
        match self.value(column)? {
            ValueRef::Null => Ok(None),
            ValueRef::Integer(int) if is_safe(int) => Ok(Some(int)),
            ValueRef::Integer(_) | ValueRef::Real(_) | ValueRef::Text(_) | ValueRef::Blob(_) => {
                Err(DbFault::Corrupt { column })
            }
        }
    }

    fn maybe_text(&self, column: &'static str) -> Result<Option<String>, DbFault> {
        match self.value(column)? {
            ValueRef::Null => Ok(None),
            ValueRef::Text(text) => std::str::from_utf8(text)
                .map(|text| Some(text.to_owned()))
                .map_err(|_| DbFault::Corrupt { column }),
            ValueRef::Integer(_) | ValueRef::Real(_) | ValueRef::Blob(_) => {
                Err(DbFault::Corrupt { column })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database_suite;

    #[test]
    fn passes_the_suite() {
        for (name, case) in database_suite::cases() {
            let outcome = case(&Sqlite::new().unwrap());
            assert_eq!(outcome, Ok(()), "{name}");
        }
    }
}
