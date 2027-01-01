//! SQLite in the same thread as the caller: the Durable Object's, or rusqlite in tests.

use std::fmt;

use serde::{Deserialize, Serialize};

pub use openmind_core::backup::{Change, Stock};

/// The largest whole number that survives JavaScript, which stands between us and SQLite.
pub const MAX_INT: i64 = (1 << 53) - 1;

/// The platform's limit on `?` in one statement. Longer lists are passed as one JSON array.
pub const MAX_VALUES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
impl openmind_core::telemetry::Plain for DbFault {}

/// Refuses what the platform would refuse or change, so a test on rusqlite says the same. Also a
/// text with a nought in it, because its functions read only until there, so a copy would lose the
/// rest.
pub fn check_values(values: &[SqlValue]) -> Result<(), DbFault> {
    let cannot_keep = |value: &SqlValue| match value {
        SqlValue::Int(int) => !is_safe(*int),
        SqlValue::Text(text) => text.contains('\0'),
        SqlValue::Null => false,
    };
    if values.len() > MAX_VALUES || values.iter().any(cannot_keep) {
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    #[serde(rename = "table")]
    name: String,
    columns: Vec<String>,
    /// The columns that say where a row is kept.
    order: Vec<String>,
    /// The tables that its rows point to.
    #[serde(skip)]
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

    /// Some rows in the order they are kept in, each as in [`Change::Put`] on a line of its own in
    /// `rows`, where the last one is in `last`, and whether a text was cut in `cut`. The rows after
    /// `?1`, and no more than `?2`.
    pub fn page(&self, is_first: bool) -> String {
        let name = &self.name;
        let of = format!("\"{name}\"");
        // With the table's name, because a bare `line` in the order would be our own `line`.
        let order = self.order.iter().map(|column| format!("{of}.\"{column}\""));
        let order = order.collect::<Vec<_>>().join(", ");
        let after: Vec<_> = (0..self.order.len())
            .map(|at| format!("?1 ->> {at}"))
            .collect();
        let after = if is_first {
            "?1 IS NULL".to_owned()
        } else {
            format!("({order}) > ({})", after.join(", "))
        };
        let most = self.most_of_a_text();
        let long = self.texts.iter();
        let long = long.map(|column| format!("coalesce(length({of}.\"{column}\"), 0) > {most}"));
        let long: Vec<_> = long.chain(["0".to_owned()]).collect();
        format!(
            "SELECT group_concat(line, char(10)) AS rows, json_group_array(place) ->> '$[#-1]' AS last,
               max(is_long) AS cut
             FROM (SELECT {} AS line, json_array({order}) AS place, {} AS is_long
                   FROM {of} WHERE {after} ORDER BY {order} LIMIT ?2)",
            self.image(&of),
            long.join(" OR "),
        )
    }

    /// What [`Self::page`] cut off the texts of the row with the key `?1`, each with the place of
    /// its column.
    pub fn rests(&self) -> Vec<(usize, String)> {
        let from = self.most_of_a_text().saturating_add(1);
        let (name, key) = (&self.name, self.has_key());
        let texts = self.columns.iter().enumerate();
        let texts = texts.filter(|(_, column)| self.texts.contains(column));
        let rest = |column: &String| {
            format!(
                "SELECT substr(\"{column}\", {from}) AS rest FROM \"{name}\"
                 WHERE {key} AND length(\"{column}\") >= {from}"
            )
        };
        texts.map(|(at, column)| (at, rest(column))).collect()
    }

    /// Adds rows: one JSON array of such rows.
    pub fn fill(&self) -> String {
        let values: Vec<_> = (0..self.columns.len())
            .map(|at| format!("value ->> '$[{}][{}]'", at / GROUP, at % GROUP))
            .collect();
        format!(
            "INSERT OR REPLACE INTO \"{}\" ({}) SELECT {} FROM json_each(?)",
            self.name,
            quoted(&self.columns),
            values.join(", ")
        )
    }

    /// Takes the rows over that were gathered in [`Self::staged`].
    pub fn settle(&self) -> String {
        let from = self.staged().name;
        // A bare name in quotes that is no column would be taken as a text.
        let of = |columns: &[String]| {
            let columns = columns.iter().map(|name| format!("\"{from}\".\"{name}\""));
            columns.collect::<Vec<_>>().join(", ")
        };
        format!(
            "INSERT INTO \"{}\" ({}) SELECT {} FROM \"{from}\" ORDER BY {}",
            self.name,
            quoted(&self.columns),
            of(&self.columns),
            of(&self.order)
        )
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

    /// The same rows with only these of its columns, in this order, for a copy, where they point to
    /// nothing. `None` if it lacks one. What says
    /// where a row is kept is always among them, or a copy could not be told which row is meant.
    #[must_use]
    pub fn only(&self, columns: &[&str]) -> Option<Self> {
        let here = self.numbered();
        let has = |wanted: &str| here.columns.iter().any(|column| column == wanted);
        let keys = || self.order.iter().map(String::as_str);
        if !columns.iter().all(|column| has(column)) || !keys().all(|key| columns.contains(&key)) {
            return None;
        }
        let columns: Vec<_> = columns.iter().map(|&column| column.to_owned()).collect();
        Some(Self {
            texts: here
                .texts
                .into_iter()
                .filter(|text| columns.contains(text))
                .collect(),
            columns,
            parents: Vec::new(),
            ..self.clone()
        })
    }

    /// Where its rows are gathered before they are put in their place. It has no rules but the
    /// key, so what is not whole yet may lie there.
    #[must_use]
    pub fn staged(&self) -> Self {
        let mut staged = self.clone();
        staged.name = format!("_staged_{}", self.name);
        staged
    }

    /// Where a restore builds it whole, with all its rules, before it takes the place of the live one.
    #[must_use]
    pub fn beside(&self) -> Self {
        let mut beside = self.clone();
        beside.name = format!("{NEXT}{}", self.name);
        beside
    }

    /// The columns that say where a row is kept, in the order of this table.
    fn places(&self) -> String {
        let of = |column: &String| format!("\"{}\".\"{column}\"", self.name);
        let columns: Vec<_> = self.order.iter().map(of).collect();
        columns.join(", ")
    }

    /// The same of a place that is the value `?{number}`.
    fn place_in(&self, number: usize) -> String {
        let keys = (0..self.order.len()).map(|at| format!("?{number} ->> {at}"));
        keys.collect::<Vec<_>>().join(", ")
    }

    /// Where the row is kept that comes `?2` rows after the place `?1`.
    pub fn place(&self, is_first: bool) -> String {
        let (order, name) = (self.places(), &self.name);
        let after = if is_first {
            "?1 IS NULL".to_owned()
        } else {
            format!("({order}) > ({})", self.place_in(1))
        };
        format!(
            "SELECT json_array({order}) AS place FROM \"{name}\" WHERE {after}
             ORDER BY {order} LIMIT 1 OFFSET ?2 - 1"
        )
    }

    /// Adds the rows after `?1` until `?2` that were gathered in [`Self::staged`] to
    /// [`Self::beside`]. Without the one or the other it begins at the first, or goes to the last.
    pub fn build(&self, is_first: bool, is_last: bool) -> String {
        let (from, to) = (self.staged(), self.beside().name);
        let order = from.places();
        let after = if is_first {
            "?1 IS NULL".to_owned()
        } else {
            format!("({order}) > ({})", self.place_in(1))
        };
        let until = if is_last {
            "?2 IS NULL".to_owned()
        } else {
            format!("({order}) <= ({})", self.place_in(2))
        };
        let columns = self.columns.iter();
        let columns: Vec<_> = columns
            .map(|column| format!("\"{}\".\"{column}\"", from.name))
            .collect();
        format!(
            "INSERT INTO \"{to}\" ({}) SELECT {} FROM \"{}\" WHERE {after} AND {until} ORDER BY {order}",
            quoted(&self.columns),
            columns.join(", "),
            from.name
        )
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
                table.image("NEW"),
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

    /// A row as JSON, in groups, because the platform takes at most 32 values in a function.
    /// Of a long text it has only the beginning.
    fn image(&self, of: &str) -> String {
        let most = self.most_of_a_text();
        let value = |column: &String| {
            if self.texts.contains(column) {
                // This also takes the mark off that the result of a JSON function keeps in a
                // trigger. With it the text would be nested as JSON.
                format!("substr({of}.\"{column}\", 1, {most})")
            } else {
                format!("{of}.\"{column}\"")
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

    pub fn size(&self) -> String {
        format!("SELECT count(*) AS n FROM \"{}\"", self.name)
    }

    /// What no more than `?2` of its rows after `?1` hold: how many they are, their sum, and where
    /// the last one is kept. So a table can be compared with its copy a little at a time.
    ///
    /// The sum has the length of each text, the first and the last two letters of a short one, and
    /// the rest of each number, every column with another weight. So a value that is cut, missing or
    /// in another column is noticed, and nearly always one from before a change. It is no hash.
    pub fn count(&self, is_first: bool) -> String {
        let of = format!("\"{}\"", self.name);
        // A copy has no rules of its own about large and small letters. Said of one column of
        // several, it would keep the key from finding the place, and each part would begin at the
        // first row. No key of several columns has such a rule.
        let order = self.order.iter().map(|column| {
            let is_text = self.order.len() == 1 && self.texts.contains(column);
            let plain = if is_text { " COLLATE BINARY" } else { "" };
            format!("{of}.\"{column}\"{plain}")
        });
        let order = order.collect::<Vec<_>>().join(", ");
        let after: Vec<_> = (0..self.order.len())
            .map(|at| format!("?1 ->> {at}"))
            .collect();
        let after = if is_first {
            "?1 IS NULL".to_owned()
        } else {
            format!("({order}) > ({})", after.join(", "))
        };
        let values = self.columns.iter().zip(1_usize..).map(|(column, weight)| {
            let value = format!("{of}.\"{column}\"");
            let worth = if self.texts.contains(column) {
                format!(
                    "octet_length({value}) + 1
                     + iif(octet_length({value}) BETWEEN 1 AND {SHORT},
                         unicode({value}) + 3 * unicode(substr({value}, -1))
                         + 5 * coalesce(unicode(substr({value}, -2, 1)), 0), 0)"
                )
            } else {
                format!("{value} % {REST} + 1")
            };
            format!("{weight} * coalesce({worth}, 0)")
        });
        let values: Vec<_> = values.collect();
        // The platform takes no long chains of sums.
        let groups = values.chunks(GROUP);
        let groups: Vec<_> = groups
            .map(|some| format!("({})", some.join(" + ")))
            .collect();
        format!(
            "SELECT count(*) AS n, coalesce(sum(worth), 0) AS sum,
               json_group_array(place) ->> '$[#-1]' AS last
             FROM (SELECT {} AS worth, json_array({order}) AS place
                   FROM {of} WHERE {after} ORDER BY {order} LIMIT ?2)",
            groups.join(" + ")
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Each a JSON array, on a line of its own.
    pub rows: String,
    /// Where the last one is kept. The next page begins after it.
    pub last: String,
    /// Whether only the beginning of some text is in it. [`Sql::rests`] has the rest.
    pub is_cut: bool,
}

/// Values in one JSON function.
const GROUP: usize = 30;
/// Characters of the texts of a row in one line of the ledger. In JSON each may become six.
const ROOM: usize = 250_000;
/// Bytes of a text whose letters count too. A longer one would have to be read for it.
const SHORT: usize = 100;
/// Of a number only what is left after dividing by this counts, so that no sum grows too large.
const REST: usize = 1_000_003;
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

    /// How much room the whole database takes.
    fn size_bytes(&self) -> Result<u64, DbFault>;

    /// Runs the statements of a migration, one after the other.
    fn script(&self, sql: &'static str) -> Result<(), DbFault>;

    /// Every table of ours, by name. The platform's own begin with `_`. Where the key is one whole
    /// number, that is also the number of the row.
    fn tables(&self) -> Result<Vec<Table>, DbFault> {
        self.rows(
            "SELECT t.name AS name, json_group_array(c.name) AS columns,
               CASE WHEN t.wr = 0
                   AND NOT (sum(c.pk > 0) = 1 AND sum(c.pk > 0 AND c.type = 'INTEGER') = 1)
                 THEN '[\"rowid\"]'
                 ELSE json_group_array(c.name ORDER BY c.pk) FILTER (WHERE c.pk > 0)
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

    /// The next page, and how many rows it was asked for. Long rows do not fit together, so there
    /// fewer come, and one whose text is cut comes alone.
    fn page_that_fits(
        &self,
        table: &Table,
        after: Option<&str>,
        most: u16,
    ) -> Result<(Option<Page>, u16), DbFault> {
        let mut most = most;
        loop {
            let page = self.page(table, after, most);
            let is_good = match &page {
                Ok(Some(page)) => !page.is_cut,
                Ok(None) => true,
                Err(_) => false,
            };
            if is_good || most <= 1 {
                return Ok((page?, most));
            }
            most /= 2;
        }
    }

    /// Adds rows: a JSON array of such rows.
    fn fill(&self, table: &Table, rows: &str) -> Result<(), DbFault>;

    /// How many rows it has.
    fn size(&self, table: &Table) -> Result<u64, DbFault>;

    /// What no more than `at_most` rows after a place hold.
    fn count(&self, table: &Table, after: Option<&str>, at_most: u32) -> Result<Stock, DbFault>;

    /// Has the table write its changes in `_ledger`.
    fn record(&self, table: &Table) -> Result<(), DbFault>;

    /// Does to the table what a line of `_ledger` says.
    fn replay(&self, table: &Table, change: &Change) -> Result<(), DbFault>;

    /// What the page cut off the texts of the row that is there, as [`Change::Rest`].
    fn rests(&self, table: &Table, key: &str) -> Result<Vec<Change>, DbFault>;

    /// Makes the table [`Table::staged`].
    fn stage(&self, table: &Table) -> Result<(), DbFault>;

    /// Fills the table from there.
    fn settle(&self, table: &Table) -> Result<(), DbFault>;

    /// Every view of ours, by name.
    fn views(&self) -> Result<Vec<String>, DbFault> {
        self.rows(
            "SELECT name FROM pragma_table_list
             WHERE schema = 'main' AND type = 'view' AND name NOT GLOB '_*' ORDER BY name",
            &[],
            |row| row.text("name"),
        )
    }

    /// The names of the tables where rows are gathered.
    fn staged(&self) -> Result<Vec<String>, DbFault> {
        self.rows(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name GLOB '_staged_*'",
            &[],
            |row| row.text("name"),
        )
    }

    /// Everything of ours and what made it, tables first. The triggers that write in `_ledger` are not
    /// in it.
    fn made(&self) -> Result<Vec<Made>, DbFault> {
        self.rows(
            "SELECT type, name, tbl_name, sql FROM sqlite_master
             WHERE sql IS NOT NULL AND name NOT GLOB 'sqlite_*' AND name NOT GLOB '_*'
               AND tbl_name NOT GLOB '_*'
             ORDER BY type <> 'table', rowid",
            &[],
            made,
        )
    }

    /// What a restore built beside the live tables, or put away for it, and has not cleared yet.
    fn aside_of_live(&self) -> Result<Vec<Made>, DbFault> {
        self.rows(
            "SELECT type, name, tbl_name, sql FROM sqlite_master
             WHERE sql IS NOT NULL AND type IN ('table', 'index')
               AND (tbl_name GLOB '_old_*' OR tbl_name GLOB '_next_*' OR name GLOB '_next_*')
             ORDER BY rowid",
            &[],
            made,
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

    /// Where the row is kept that comes `rows` rows after a place, as in [`Page::last`]. `None` if
    /// there are not as many.
    fn place(
        &self,
        table: &Table,
        after: Option<&str>,
        rows: u32,
    ) -> Result<Option<String>, DbFault>;

    /// Adds the rows of [`Table::staged`] to [`Table::beside`] that come after the one place, until
    /// the other.
    fn build(&self, table: &Table, after: Option<&str>, until: Option<&str>)
    -> Result<(), DbFault>;

    /// Makes something again, or gives a table another name. Only a restore does that.
    fn lay(&self, what: Laid<'_>) -> Result<(), DbFault>;

    /// Takes a table away with all its rows, or a view. Only a restore does that.
    fn drop_one(&self, what: Dropped<'_>) -> Result<(), DbFault>;

    /// Undoes whatever `work` writes, and leaves the rest of the transaction as it is. For showing
    /// what a change would do, and keeping that.
    fn aside<T, E: From<DbFault>>(&self, work: impl FnOnce(&Self) -> Result<T, E>) -> Result<T, E>;
}

/// What [`Table::count`] found.
pub fn stock(
    (rows, sum, last): (i64, i64, Option<String>),
    at_most: u32,
) -> Result<Stock, DbFault> {
    let rows = u32::try_from(rows).map_err(|_| DbFault::Corrupt { column: "n" })?;
    Ok(Stock {
        rows,
        sum,
        until: last.filter(|_| rows >= at_most),
    })
}

/// A statement with its values.
pub type Bound = (String, Vec<SqlValue>);

/// The statements that do a change again.
pub fn statements(change: &Change, table: &Table) -> Result<Vec<Bound>, DbFault> {
    let away = |key: &String| (table.take_away(), vec![key.as_str().into()]);
    Ok(match change {
        Change::Put { was, row } => {
            let put = (table.put(), vec![row.as_str().into()]);
            was.iter().map(away).chain([put]).collect()
        }
        Change::Rest { key, part, text } => {
            let sql = table.lengthen(*part);
            let sql = sql.ok_or(DbFault::Corrupt { column: "part" })?;
            vec![(sql, vec![key.as_str().into(), text.as_str().into()])]
        }
        Change::Gone { key } => vec![away(key)],
    })
}

/// What a restore takes away before it brings the old one back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped<'a> {
    Table(&'a Table),
    Staged(&'a str),
    View(&'a str),
    /// A trigger that writes in `_ledger`.
    Recorder(&'a str),
    /// Any other thing, by what made it.
    Made(&'a Made),
}

impl Dropped<'_> {
    pub fn sql(&self) -> String {
        match self {
            Self::Table(table) => format!("DROP TABLE \"{}\"", table.name),
            Self::Staged(name) => format!("DROP TABLE \"{name}\""),
            Self::View(name) => format!("DROP VIEW \"{name}\""),
            Self::Recorder(name) => format!("DROP TRIGGER \"{name}\""),
            Self::Made(made) => format!("DROP {} \"{}\"", made.kind.word(), made.name),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MadeKind {
    Table,
    Index,
    Trigger,
    View,
}

impl MadeKind {
    fn word(self) -> &'static str {
        match self {
            Self::Table => "TABLE",
            Self::Index => "INDEX",
            Self::Trigger => "TRIGGER",
            Self::View => "VIEW",
        }
    }
}

/// A table, index, trigger or view with the statement that makes it. That comes from the database's
/// own list, so it is one of a migration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    pub kind: MadeKind,
    pub name: String,
    /// The table that an index or a trigger belongs to.
    pub table: String,
    sql: String,
}

fn made(row: &dyn Row) -> Result<Made, DbFault> {
    let kind = match row.text("type")?.as_str() {
        "table" => MadeKind::Table,
        "index" => MadeKind::Index,
        "trigger" => MadeKind::Trigger,
        "view" => MadeKind::View,
        _ => return Err(DbFault::Corrupt { column: "type" }),
    };
    Ok(Made {
        kind,
        name: row.text("name")?,
        table: row.text("tbl_name")?,
        sql: row.text("sql")?,
    })
}

/// How the names begin of what a restore builds beside the live tables.
const NEXT: &str = "_next_";
/// And of the tables that made room for it.
const OLD: &str = "_old_";
const POINTS_TO: &str = "REFERENCES ";

impl Made {
    /// The tables that the rows of this one point to, itself too if they do.
    pub fn parents(&self) -> Vec<&str> {
        let after = self.sql.split(POINTS_TO).skip(1);
        after.map(|rest| first_name(rest).1).collect()
    }

    /// Its name without what a restore put before it.
    pub fn true_name(&self) -> &str {
        let name = self.name.strip_prefix(NEXT);
        name.or_else(|| self.name.strip_prefix(OLD))
            .unwrap_or(&self.name)
    }

    pub fn is_next(&self) -> bool {
        self.name.starts_with(NEXT)
    }

    /// The statement that makes the same under a name that begins with `_next_`. A table then points
    /// to others with such names.
    fn beside(&self) -> Option<String> {
        match self.kind {
            MadeKind::Table => {
                let mut parts = self.sql.split(POINTS_TO);
                let mut sql = renamed(parts.next()?, "TABLE ", |name| format!("{NEXT}{name}"))?;
                for rest in parts {
                    let (before, name, after) = first_name(rest);
                    let name = format!("\"{NEXT}{name}\"");
                    sql.extend([POINTS_TO, before, &name, after]);
                }
                Some(sql)
            }
            MadeKind::Index => {
                let sql = renamed(&self.sql, "INDEX ", |name| format!("{NEXT}{name}"))?;
                renamed(&sql, " ON ", |name| format!("{NEXT}{name}"))
            }
            MadeKind::Trigger | MadeKind::View => None,
        }
    }

    /// The statement that makes an index under its true name.
    fn truly_named(&self) -> Option<String> {
        match self.kind {
            MadeKind::Index => renamed(&self.sql, "INDEX ", |_| self.true_name().to_owned()),
            MadeKind::Table | MadeKind::Trigger | MadeKind::View => Some(self.sql.clone()),
        }
    }
}

/// Gives the first name after a word another form.
fn renamed(sql: &str, word: &str, change: impl FnOnce(&str) -> String) -> Option<String> {
    let (head, rest) = sql.split_once(word)?;
    let (before, name, after) = first_name(rest);
    Some(format!("{head}{word}{before}\"{}\"{after}", change(name)))
}

/// What is before the first name, the name without its quotes, and what is after it.
fn first_name(text: &str) -> (&str, &str, &str) {
    let is_part = |letter: char| letter.is_alphanumeric() || letter == '_';
    let start = text.find(|letter| is_part(letter) || letter == '"');
    let (before, rest) = text.split_at(start.unwrap_or(text.len()));
    if let Some((name, after)) = rest.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
        return (before, name, after);
    }
    let end = rest.find(|letter| !is_part(letter));
    let (name, after) = rest.split_at(end.unwrap_or(rest.len()));
    (before, name, after)
}

#[derive(Clone, Copy, Debug)]
pub enum Laid<'a> {
    /// Under a name that begins with `_next_`, as is its table.
    Beside(&'a Made),
    /// Under its true name.
    Truly(&'a Made),
    /// A live table makes room.
    Away(&'a Table),
    /// What was built takes its name.
    In(&'a Table),
}

impl Laid<'_> {
    pub fn sql(&self) -> Result<String, DbFault> {
        let sql = match self {
            Self::Beside(made) => made.beside(),
            Self::Truly(made) => made.truly_named(),
            Self::Away(table) => Some(renaming(&table.name, &format!("{OLD}{}", table.name))),
            Self::In(table) => Some(renaming(&table.beside().name, &table.name)),
        };
        sql.ok_or(DbFault::Corrupt { column: "sql" })
    }
}

/// Whoever points to the table points to its new name then.
fn renaming(from: &str, to: &str) -> String {
    format!("ALTER TABLE \"{from}\" RENAME TO \"{to}\"")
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
