//! [`Database`] over the Durable Object's own `SQLite`. `tests/worker` runs the same tests on it
//! as on rusqlite.

use openmind_ports::database::{
    Change, ConstraintName, Database, DbFault, Dropped, Page, Row, Sql, SqlValue, Table,
    check_values,
};
use worker::{SqlCursor, SqlStorage, SqlStorageValue, State, Storage};

#[derive(Debug)]
pub struct DurableDatabase(Statements);

#[derive(Debug)]
pub struct Statements {
    storage: Storage,
    sql: SqlStorage,
}

fn fault(error: &worker::Error) -> DbFault {
    ConstraintName::read(&error.to_string()).map_or(DbFault::Unavailable, DbFault::Constraint)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    Changes,
    Nothing,
}

impl DurableDatabase {
    pub fn of(state: &State) -> Self {
        let storage = state.storage();
        let sql = storage.sql();
        Self(Statements { storage, sql })
    }
}

impl Statements {
    /// The platform undoes a transaction whose closure answers an error. So the real answer is
    /// kept beside it, and the error is only the signal to undo. Inside another one, it undoes no
    /// more than its own part.
    fn within<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, E>,
        keep: Keep,
    ) -> Result<T, E> {
        let mut answer = None;
        let closed = self.storage.transaction_sync(|| {
            let result = work(self);
            let commit = keep == Keep::Changes && result.is_ok();
            answer = Some(result);
            if commit {
                return Ok(());
            }
            Err(worker::Error::RustError("undo".to_owned()))
        });
        let answer = answer.unwrap_or(Err(DbFault::Unavailable.into()))?;
        match (keep, closed) {
            (Keep::Changes, Err(error)) => Err(fault(&error).into()),
            (Keep::Changes, Ok(())) | (Keep::Nothing, _) => Ok(answer),
        }
    }
}

impl Database for DurableDatabase {
    type Tx = Statements;

    fn transact<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.0.within(work, Keep::Changes)
    }

    fn look<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.0.within(work, Keep::Nothing)
    }
}

impl Statements {
    fn start(&self, sql: &str, values: &[SqlValue]) -> Result<SqlCursor, DbFault> {
        check_values(values)?;
        let values: Vec<SqlStorageValue> = values.iter().map(bound).collect();
        self.sql.exec(sql, values).map_err(|error| fault(&error))
    }
}

fn bound(value: &SqlValue) -> SqlStorageValue {
    match value {
        SqlValue::Null => SqlStorageValue::Null,
        SqlValue::Int(int) => SqlStorageValue::Integer(*int),
        SqlValue::Text(text) => SqlStorageValue::String(text.clone()),
    }
}

type Take<'a> = dyn FnMut(&dyn Row) -> Result<(), DbFault> + 'a;

impl Statements {
    /// Without the type of what is made of a row, so that it is compiled once and not for each query.
    fn each(
        &self,
        sql: &'static str,
        values: &[SqlValue],
        take: &mut Take<'_>,
    ) -> Result<(), DbFault> {
        let cursor = self.start(sql, values)?;
        let columns = cursor.column_names();
        for row in cursor.raw() {
            let values = row.map_err(|error| fault(&error))?;
            take(&Found {
                columns: &columns,
                values: &values,
            })?;
        }
        Ok(())
    }
}

impl Sql for Statements {
    fn run(&self, sql: &'static str, values: &[SqlValue]) -> Result<u64, DbFault> {
        self.start(sql, values)?;
        // The cursor's own count includes the entries of each index.
        let counts = self.rows("SELECT changes() AS n", &[], |row| row.int("n"))?;
        let count = counts.first().ok_or(DbFault::Unavailable)?;
        u64::try_from(*count).map_err(|_| DbFault::Corrupt { column: "n" })
    }

    fn rows<T>(
        &self,
        sql: &'static str,
        values: &[SqlValue],
        read: impl Fn(&dyn Row) -> Result<T, DbFault>,
    ) -> Result<Vec<T>, DbFault> {
        let mut all = Vec::new();
        self.each(sql, values, &mut |row| {
            all.push(read(row)?);
            Ok(())
        })?;
        Ok(all)
    }

    fn script(&self, sql: &'static str) -> Result<(), DbFault> {
        self.start(sql, &[]).map(drop)
    }

    fn page(
        &self,
        table: &Table,
        after: Option<&str>,
        at_most: u16,
    ) -> Result<Option<Page>, DbFault> {
        let values = [after.into(), i64::from(at_most).into()];
        let page = self
            .start(&table.page(after.is_none()), &values)?
            .raw()
            .next();
        match page.transpose().map_err(|error| fault(&error))?.as_deref() {
            Some([SqlStorageValue::String(rows), SqlStorageValue::String(last)]) => {
                let (rows, last) = (rows.clone(), last.clone());
                Ok(Some(Page { rows, last }))
            }
            Some([SqlStorageValue::Null, _]) => Ok(None),
            _ => Err(DbFault::Corrupt { column: "rows" }),
        }
    }

    fn fill(&self, table: &Table, rows: &str) -> Result<(), DbFault> {
        self.start(&table.fill(), &[rows.into()]).map(drop)
    }

    fn count(&self, table: &Table) -> Result<u64, DbFault> {
        let count = self.start(&table.count(), &[])?.raw().next();
        match count.transpose().map_err(|error| fault(&error))?.as_deref() {
            Some([SqlStorageValue::Integer(count)]) => u64::try_from(*count).ok(),
            _ => None,
        }
        .ok_or(DbFault::Corrupt { column: "n" })
    }

    fn record(&self, table: &Table) -> Result<(), DbFault> {
        let recorders = table.recorders();
        recorders
            .iter()
            .try_for_each(|recorder| self.start(recorder, &[]).map(drop))
    }

    fn replay(&self, table: &Table, change: &Change) -> Result<(), DbFault> {
        for (sql, values) in change.statements(table)? {
            self.start(&sql, &values)?;
        }
        Ok(())
    }

    fn stage(&self, staged: &Table) -> Result<(), DbFault> {
        self.start(&staged.create(), &[]).map(drop)
    }

    fn drop_one(&self, what: Dropped<'_>) -> Result<(), DbFault> {
        self.start(&what.sql(), &[]).map(drop)
    }

    fn aside<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self) -> Result<T, E>) -> Result<T, E> {
        self.within(work, Keep::Nothing)
    }
}

struct Found<'a> {
    columns: &'a [String],
    values: &'a [SqlStorageValue],
}

impl Found<'_> {
    fn value(&self, column: &'static str) -> Result<&SqlStorageValue, DbFault> {
        self.columns
            .iter()
            .zip(self.values)
            .find_map(|(name, value)| (name == column).then_some(value))
            .ok_or(DbFault::Corrupt { column })
    }
}

impl Row for Found<'_> {
    fn maybe_int(&self, column: &'static str) -> Result<Option<i64>, DbFault> {
        match self.value(column)? {
            SqlStorageValue::Null => Ok(None),
            SqlStorageValue::Integer(int) => Ok(Some(*int)),
            SqlStorageValue::Boolean(_)
            | SqlStorageValue::Float(_)
            | SqlStorageValue::String(_)
            | SqlStorageValue::Blob(_) => Err(DbFault::Corrupt { column }),
        }
    }

    fn maybe_text(&self, column: &'static str) -> Result<Option<String>, DbFault> {
        match self.value(column)? {
            SqlStorageValue::Null => Ok(None),
            SqlStorageValue::String(text) => Ok(Some(text.clone())),
            SqlStorageValue::Boolean(_)
            | SqlStorageValue::Float(_)
            | SqlStorageValue::Integer(_)
            | SqlStorageValue::Blob(_) => Err(DbFault::Corrupt { column }),
        }
    }
}
