//! SQLite in the same thread as the caller: the Durable Object's, or rusqlite in tests.

use std::fmt;

/// The largest whole number that survives JavaScript, which stands between us and SQLite.
pub const MAX_INT: i64 = (1 << 53) - 1;

/// The platform's limit on `?` in one statement. Longer lists are passed as one JSON array.
pub const MAX_VALUES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SqlValue {
    Null,
    Int(i64),
    Text(String),
}

impl From<i64> for SqlValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<&str> for SqlValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl<T: Into<Self>> From<Option<T>> for SqlValue {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

/// The rule that refused a write, in the schema's own words, such as `UNIQUE: studios.slug`. It
/// never holds a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstraintName(String);

impl ConstraintName {
    /// Finds the rule in `SQLite`'s message, such as `UNIQUE constraint failed: studios.slug`.
    pub fn read(message: &str) -> Option<Self> {
        let (before, after) = message.split_once(" constraint failed")?;
        let kind = ["FOREIGN KEY", "PRIMARY KEY", "UNIQUE", "CHECK", "NOT NULL"]
            .into_iter()
            .find(|kind| before.ends_with(kind))?;
        let rule = after
            .split(": SQLITE_")
            .next()
            .and_then(|rule| rule.strip_prefix(": "))
            .unwrap_or_default();
        Some(Self(match rule {
            "" => kind.to_owned(),
            _ => format!("{kind}: {rule}"),
        }))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DbFault {
    Constraint(ConstraintName),
    /// The statement or the database failed. A new try may work.
    Unavailable,
    /// A column does not hold what the code expects.
    Corrupt {
        column: &'static str,
    },
    /// More values than [`MAX_VALUES`], or a number beyond [`MAX_INT`].
    TooLarge,
}

impl fmt::Display for DbFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Constraint(rule) => write!(f, "refused by {}", rule.as_str()),
            Self::Unavailable => f.write_str("the database did not answer"),
            Self::Corrupt { column } => write!(f, "unexpected content in {column}"),
            Self::TooLarge => f.write_str("too much for one statement"),
        }
    }
}

impl std::error::Error for DbFault {}

/// Refuses what the platform would refuse or change, so a test on rusqlite says the same.
pub fn check_values(values: &[SqlValue]) -> Result<(), DbFault> {
    let too_large = |value: &SqlValue| matches!(value, SqlValue::Int(int) if !is_safe(*int));
    if values.len() > MAX_VALUES || values.iter().any(too_large) {
        return Err(DbFault::TooLarge);
    }
    Ok(())
}

/// Whether JavaScript holds this number exactly.
pub fn is_safe(int: i64) -> bool {
    int.unsigned_abs() <= MAX_INT.unsigned_abs()
}

pub trait Row {
    fn maybe_int(&self, column: &'static str) -> Result<Option<i64>, DbFault>;
    fn maybe_text(&self, column: &'static str) -> Result<Option<String>, DbFault>;

    fn int(&self, column: &'static str) -> Result<i64, DbFault> {
        self.maybe_int(column)?.ok_or(DbFault::Corrupt { column })
    }

    fn text(&self, column: &'static str) -> Result<String, DbFault> {
        self.maybe_text(column)?.ok_or(DbFault::Corrupt { column })
    }
}

/// A whole table, for a copy of everything. Its names come from the database's own list, so they
/// are those of a migration, and never what someone typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    name: String,
    columns: Vec<String>,
    /// The columns that say where a row is kept.
    order: Vec<String>,
    /// The tables that its rows point to.
    parents: Vec<String>,
    /// Its primary key, which is the order unless its rows have a number.
    primary: Vec<String>,
    /// The columns that hold text.
    texts: Vec<String>,
}

impl Table {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    pub fn parents(&self) -> &[String] {
        &self.parents
    }

    /// Some rows in the order they are kept in, each a JSON array on a line of its own in `rows`,
    /// and where the last one is in `last`. The rows after `?1`, and no more than `?2`.
    pub fn page(&self, is_first: bool) -> String {
        let name = &self.name;
        let of_table = |columns: &[String]| {
            let columns = columns
                .iter()
                .map(|column| format!("\"{name}\".\"{column}\""));
            columns.collect::<Vec<_>>().join(", ")
        };
        // With the table's name, because a bare `line` in the order would be our own `line`.
        let (columns, order) = (of_table(&self.columns), of_table(&self.order));
        let after: Vec<_> = (0..self.order.len())
            .map(|at| format!("?1 ->> {at}"))
            .collect();
        let after = if is_first {
            "?1 IS NULL".to_owned()
        } else {
            format!("({order}) > ({})", after.join(", "))
        };
        format!(
            "SELECT group_concat(line, char(10)) AS rows, json_group_array(place) ->> '$[#-1]' AS last
             FROM (SELECT json_array({columns}) AS line, json_array({order}) AS place
                   FROM \"{name}\" WHERE {after} ORDER BY {order} LIMIT ?2)"
        )
    }

    /// Adds the rows of one JSON array of such arrays.
    pub fn fill(&self) -> String {
        let (columns, name) = (quoted(&self.columns), &self.name);
        let values: Vec<_> = (0..self.columns.len())
            .map(|at| format!("value ->> {at}"))
            .collect();
        let values = values.join(", ");
        format!("INSERT INTO \"{name}\" ({columns}) SELECT {values} FROM json_each(?)")
    }

    /// The same table with the number of each row as its first column, where its rows have one.
    /// Lists that are read in that order stay as they are only if it is kept.
    #[must_use]
    pub fn numbered(&self) -> Self {
        let mut numbered = self.clone();
        if self.order == [NUMBER] {
            numbered.columns.insert(0, NUMBER.to_owned());
        }
        numbered
    }

    /// Where its rows are gathered before they are put in their place. It has no rules but the
    /// key, so what is not whole yet may lie there.
    #[must_use]
    pub fn staged(&self) -> Self {
        let mut staged = self.clone();
        staged.name = format!("_staged_{}", self.name);
        staged
    }

    /// Makes such a table.
    pub fn create(&self) -> String {
        let columns = self.columns.iter().filter(|column| *column != NUMBER);
        let columns: Vec<_> = columns.cloned().collect();
        let key = match &self.primary[..] {
            [] => String::new(),
            key => format!(", PRIMARY KEY ({})", quoted(key)),
        };
        let end = if self.order == [NUMBER] {
            ""
        } else {
            " WITHOUT ROWID"
        };
        format!(
            "CREATE TABLE \"{}\" ({}{key}){end}",
            self.name,
            quoted(&columns)
        )
    }

    /// The triggers that write a line in `_ledger` for each row that comes, changes or goes, as
    /// long as somebody reads the ledger.
    pub fn recorders(&self) -> [String; 3] {
        let table = self.numbered();
        let name = &self.name;
        let trigger = |on: &str, lines: &str| {
            format!(
                "CREATE TRIGGER \"{RECORDER}{on}_{name}\" AFTER {on} ON \"{name}\"
                 WHEN EXISTS (SELECT 1 FROM _ledger_readers) BEGIN {lines} END"
            )
        };
        let (new, old) = (self.key("NEW"), self.key("OLD"));
        let put = |was: &str| {
            format!(
                "INSERT INTO _ledger (kind, tbl, key_json, body)
                 VALUES ('put', '{name}', {was}, {}); {}",
                table.image(),
                table.rest(&new)
            )
        };
        let moved = format!("CASE WHEN {old} <> {new} THEN {old} END");
        let gone =
            format!("INSERT INTO _ledger (kind, tbl, key_json) VALUES ('gone', '{name}', {old});");
        [
            trigger("INSERT", &put("NULL")),
            trigger("UPDATE", &put(&moved)),
            trigger("DELETE", &gone),
        ]
    }

    /// The new row as JSON, in groups, because the platform takes at most 32 values in a function.
    /// Of a long text it has only the beginning.
    fn image(&self) -> String {
        let most = self.most_of_a_text();
        let value = |column: &String| {
            if self.texts.contains(column) {
                // This also takes the mark off that the result of a JSON function keeps in a
                // trigger. With it the text would be nested as JSON.
                format!("substr(NEW.\"{column}\", 1, {most})")
            } else {
                format!("NEW.\"{column}\"")
            }
        };
        let values: Vec<_> = self.columns.iter().map(value).collect();
        let groups = values.chunks(GROUP);
        let groups: Vec<_> = groups.map(json_array).collect();
        json_array(&groups)
    }

    /// The line for the rest of each long text, as it is. As JSON it could be six times as long,
    /// which is more than the platform takes.
    fn rest(&self, key: &str) -> String {
        let from = self.most_of_a_text().saturating_add(1);
        let texts = self.columns.iter().enumerate();
        let texts = texts.filter(|(_, column)| self.texts.contains(column));
        let rests: Vec<_> = texts
            .map(|(at, column)| format!("({at}, substr(NEW.\"{column}\", {from}))"))
            .collect();
        if rests.is_empty() {
            return String::new();
        }
        format!(
            "INSERT INTO _ledger (kind, tbl, key_json, part, body)
             SELECT 'rest', '{}', {key}, column1, column2 FROM (VALUES {}) WHERE column2 <> '';",
            self.name,
            rests.join(", ")
        )
    }

    /// Characters of each text that a line surely has room for.
    fn most_of_a_text(&self) -> usize {
        ROOM.checked_div(self.texts.len()).unwrap_or(ROOM)
    }

    fn key(&self, of: &str) -> String {
        let plain = |column: &String| {
            let end = if self.texts.contains(column) {
                " || ''"
            } else {
                ""
            };
            format!("{of}.\"{column}\"{end}")
        };
        json_array(&self.order.iter().map(plain).collect::<Vec<_>>())
    }

    /// Puts the row of a line in `_ledger` in its place, whatever is there.
    pub fn put(&self) -> String {
        let values: Vec<_> = (0..self.columns.len())
            .map(|at| format!("?1 ->> '$[{}][{}]'", at / GROUP, at % GROUP))
            .collect();
        let (columns, values) = (quoted(&self.columns), values.join(", "));
        format!(
            "INSERT OR REPLACE INTO \"{}\" ({columns}) VALUES ({values})",
            self.name
        )
    }

    /// Adds the rest of a long text to the row with the key `?1`.
    pub fn lengthen(&self, part: usize) -> Option<String> {
        let column = self.columns.get(part)?;
        Some(format!(
            "UPDATE \"{}\" SET \"{column}\" = \"{column}\" || ?2 WHERE {}",
            self.name,
            self.has_key()
        ))
    }

    /// Takes the row with the key `?1` away, if it is there.
    pub fn take_away(&self) -> String {
        format!("DELETE FROM \"{}\" WHERE {}", self.name, self.has_key())
    }

    fn has_key(&self) -> String {
        let keys = self.order.iter().enumerate();
        let keys = keys.map(|(at, column)| format!("\"{column}\" = ?1 ->> {at}"));
        keys.collect::<Vec<_>>().join(" AND ")
    }

    pub fn count(&self) -> String {
        format!("SELECT count(*) AS n FROM \"{}\"", self.name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Each a JSON array, on a line of its own.
    pub rows: String,
    /// Where the last one is kept. The next page begins after it.
    pub last: String,
}

/// Values in one JSON function.
const GROUP: usize = 30;
/// Characters of the texts of a row in one line of the ledger. In JSON each may become six.
const ROOM: usize = 250_000;
/// What SQLite calls the number of a row.
const NUMBER: &str = "rowid";
/// How the names of our triggers that write in `_ledger` begin.
const RECORDER: &str = "_ledger_";

fn json_array(values: &[String]) -> String {
    format!("json_array({})", values.join(", "))
}

fn quoted(columns: &[String]) -> String {
    let columns: Vec<_> = columns.iter().map(|name| format!("\"{name}\"")).collect();
    columns.join(", ")
}

/// A statement that `SQLite` and `PostgreSQL` need in different words. One text that both understand
/// is better, and `tools/gates/check-sql.ts` says when it is not one. Only `SQLite` is built so far,
/// so the second text is checked and then left out of the program. The check reads only text that is
/// written here, also with `concat!`, and not the name of a constant.
#[macro_export]
macro_rules! two_texts {
    (sqlite: $sqlite:expr, postgres: $postgres:expr $(,)?) => {{
        const _: &str = $postgres;
        $sqlite
    }};
}

/// SQL is always `&'static str`, so no statement is ever built from what someone typed. Only a
/// [`Table`] writes its own.
pub trait Sql {
    /// Runs one statement. Answers how many rows it added, changed or removed.
    fn run(&self, sql: &'static str, values: &[SqlValue]) -> Result<u64, DbFault>;

    fn rows<T>(
        &self,
        sql: &'static str,
        values: &[SqlValue],
        read: impl Fn(&dyn Row) -> Result<T, DbFault>,
    ) -> Result<Vec<T>, DbFault>;

    /// Runs the statements of a migration, one after the other.
    fn script(&self, sql: &'static str) -> Result<(), DbFault>;

    /// Every table of ours, by name. The platform's own begin with `_`.
    fn tables(&self) -> Result<Vec<Table>, DbFault> {
        self.rows(
            "SELECT t.name AS name, json_group_array(c.name) AS columns,
               CASE t.wr WHEN 0 THEN '[\"rowid\"]' ELSE
                 json_group_array(c.name ORDER BY c.pk) FILTER (WHERE c.pk > 0)
               END AS row_order,
               (SELECT json_group_array(DISTINCT f.\"table\") FROM pragma_foreign_key_list(t.name) f
                WHERE f.\"table\" <> t.name) AS parents,
               json_group_array(c.name) FILTER (WHERE c.type = 'TEXT') AS texts,
               json_group_array(c.name ORDER BY c.pk) FILTER (WHERE c.pk > 0) AS primary_key
             FROM pragma_table_list t JOIN pragma_table_info(t.name) c
             WHERE t.schema = 'main' AND t.type = 'table' AND t.name NOT GLOB 'sqlite_*'
               AND t.name NOT GLOB '_*'
             GROUP BY t.name, t.wr ORDER BY t.name",
            &[],
            |row| {
                let names = |column| {
                    serde_json::from_str(&row.text(column)?)
                        .map_err(|_| DbFault::Corrupt { column })
                };
                Ok(Table {
                    name: row.text("name")?,
                    columns: names("columns")?,
                    order: names("row_order")?,
                    parents: names("parents")?,
                    primary: names("primary_key")?,
                    texts: names("texts")?,
                })
            },
        )
    }

    /// The rows after a place, or the first ones. `None` when there are no more. The platform takes
    /// no text over 2 MB, so with long rows it fails unless `at_most` is small.
    fn page(
        &self,
        table: &Table,
        after: Option<&str>,
        at_most: u16,
    ) -> Result<Option<Page>, DbFault>;

    /// Adds rows: a JSON array of such rows.
    fn fill(&self, table: &Table, rows: &str) -> Result<(), DbFault>;

    fn count(&self, table: &Table) -> Result<u64, DbFault>;

    /// Has the table write its changes in `_ledger`.
    fn record(&self, table: &Table) -> Result<(), DbFault>;

    /// Does to the table what a line of `_ledger` says.
    fn replay(&self, table: &Table, change: &Change) -> Result<(), DbFault>;

    /// Makes a table from [`Table::staged`].
    fn stage(&self, staged: &Table) -> Result<(), DbFault>;

    /// Every view of ours, by name.
    fn views(&self) -> Result<Vec<String>, DbFault> {
        self.rows(
            "SELECT name FROM pragma_table_list
             WHERE schema = 'main' AND type = 'view' AND name NOT GLOB '_*' ORDER BY name",
            &[],
            |row| row.text("name"),
        )
    }

    /// Our triggers that write in `_ledger`, by name.
    fn recorders(&self) -> Result<Vec<String>, DbFault> {
        self.rows(
            "SELECT name FROM sqlite_master WHERE type = 'trigger' AND name GLOB '_ledger_*'",
            &[],
            |row| row.text("name"),
        )
    }

    /// Takes a table away with all its rows, or a view. Only a restore does that.
    fn drop_one(&self, what: Dropped<'_>) -> Result<(), DbFault>;

    /// Undoes whatever `work` writes, and leaves the rest of the transaction as it is. For showing
    /// what a change would do, and keeping that.
    fn aside<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self) -> Result<T, E>) -> Result<T, E>;
}

/// A statement with its values.
pub type Bound = (String, Vec<SqlValue>);

/// What a line of `_ledger` says of one row. A key is a JSON array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The row as it is now. `was` is its key from before, if that changed.
    Put {
        was: Option<String>,
        row: String,
    },
    /// More of a long text, which goes on from what is there. `part` is the place of its column.
    Rest {
        key: String,
        part: usize,
        text: String,
    },
    Gone {
        key: String,
    },
}

impl Change {
    /// The statements for it, each with its values.
    pub fn statements(&self, table: &Table) -> Result<Vec<Bound>, DbFault> {
        let away = |key: &String| (table.take_away(), vec![key.as_str().into()]);
        Ok(match self {
            Self::Put { was, row } => {
                let put = (table.put(), vec![row.as_str().into()]);
                was.iter().map(away).chain([put]).collect()
            }
            Self::Rest { key, part, text } => {
                let sql = table.lengthen(*part);
                let sql = sql.ok_or(DbFault::Corrupt { column: "part" })?;
                vec![(sql, vec![key.as_str().into(), text.as_str().into()])]
            }
            Self::Gone { key } => vec![away(key)],
        })
    }
}

/// What a restore takes away before it brings the old one back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped<'a> {
    Table(&'a Table),
    View(&'a str),
    /// A trigger that writes in `_ledger`.
    Recorder(&'a str),
}

impl Dropped<'_> {
    pub fn sql(&self) -> String {
        match self {
            Self::Table(table) => format!("DROP TABLE \"{}\"", table.name),
            Self::View(name) => format!("DROP VIEW \"{name}\""),
            Self::Recorder(name) => format!("DROP TRIGGER \"{name}\""),
        }
    }
}

pub trait Database {
    type Tx: Sql;

    /// All or nothing: an `Err` from `work` undoes everything it did. `work` is not async, so
    /// nothing can wait for the network inside a transaction. One inside another undoes only its
    /// own part, and what it did counts when the outer one ends.
    fn transact<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E>;

    /// The same, but whatever `work` writes is always undone. For questions, and for showing what
    /// a change would do.
    fn look<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E>;
}

impl<D: Database + ?Sized> Database for &D {
    type Tx = D::Tx;

    fn transact<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        D::transact(self, work)
    }

    fn look<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        D::look(self, work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_two_texts_sqlite_gets_its_own() {
        const TEXT: &str = two_texts!(sqlite: "SELECT ifnull(?, 1)", postgres: "SELECT 2");
        assert_eq!(TEXT, "SELECT ifnull(?, 1)");
    }

    #[test]
    fn a_rule_is_read_from_either_sqlites_message() {
        for (message, expected) in [
            (
                "UNIQUE constraint failed: studios.slug",
                "UNIQUE: studios.slug",
            ),
            (
                "Error: UNIQUE constraint failed: studios.slug: SQLITE_CONSTRAINT",
                "UNIQUE: studios.slug",
            ),
            ("CHECK constraint failed: one = 1", "CHECK: one = 1"),
            (
                "FOREIGN KEY constraint failed: SQLITE_CONSTRAINT",
                "FOREIGN KEY",
            ),
            ("FOREIGN KEY constraint failed", "FOREIGN KEY"),
        ] {
            let rule = ConstraintName::read(message).unwrap();
            assert_eq!(rule.as_str(), expected, "{message}");
        }
        assert_eq!(ConstraintName::read("no such table: x"), None);
    }
}
