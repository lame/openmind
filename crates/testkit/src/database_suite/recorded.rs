//! What the triggers write in `_ledger`, and whether a table can be filled from it.

use openmind_ports::database::{Change, Database, DbFault, Dropped, Sql, Table};

use super::{Outcome, expect, settle};

const TABLES: &str = "
CREATE TABLE _ledger (n INTEGER PRIMARY KEY, kind TEXT NOT NULL, tbl TEXT, key_json TEXT,
  part INTEGER, body TEXT) STRICT;
CREATE TABLE _ledger_readers (reader TEXT PRIMARY KEY) STRICT;
INSERT INTO _ledger_readers VALUES ('suite');
CREATE TABLE wide (name TEXT, said TEXT, more TEXT, c0 INTEGER, c1 INTEGER, c2 INTEGER, c3 INTEGER, c4 INTEGER, c5 INTEGER, c6 INTEGER, c7 INTEGER,
  c8 INTEGER, c9 INTEGER, c10 INTEGER, c11 INTEGER, c12 INTEGER, c13 INTEGER, c14 INTEGER, c15 INTEGER,
  c16 INTEGER, c17 INTEGER, c18 INTEGER, c19 INTEGER, c20 INTEGER, c21 INTEGER, c22 INTEGER, c23 INTEGER,
  c24 INTEGER, c25 INTEGER, c26 INTEGER, c27 INTEGER, c28 INTEGER, c29 INTEGER, c30 INTEGER, c31 INTEGER,
  c32 INTEGER, c33 INTEGER, c34 INTEGER, c35 INTEGER, c36 INTEGER, c37 INTEGER, c38 INTEGER, c39 INTEGER) STRICT;
CREATE TABLE keyed (a TEXT, b INTEGER, PRIMARY KEY (b, a)) STRICT, WITHOUT ROWID;
";
/// More than the platform takes once each of them is six characters in JSON.
const LONG: usize = 900_000;

/// Rows that are the same in a table and in what was filled from the ledger, and all rows there.
const SAME: &str = "
SELECT (SELECT count(*) FROM wide AS w JOIN _staged_wide AS s ON w.rowid = s.rowid
          AND w.name IS s.name AND w.said IS s.said AND w.more IS s.more AND w.c0 IS s.c0
          AND w.c5 IS s.c5 AND w.c31 IS s.c31 AND w.c39 IS s.c39)
    + 10 * (SELECT count(*) FROM keyed JOIN _staged_keyed USING (a, b))
    + 100 * (SELECT count(*) FROM _staged_wide)
    + 1000 * (SELECT count(*) FROM _staged_keyed) AS n";

fn changes(tx: &impl Sql, table: &Table) -> Result<Vec<Change>, DbFault> {
    tx.rows(
        "SELECT kind, key_json, part, body FROM _ledger WHERE tbl = ? ORDER BY n",
        &[table.name().into()],
        |row| {
            let (key, body) = (row.maybe_text("key_json")?, row.maybe_text("body")?);
            let missing = || DbFault::Corrupt { column: "key_json" };
            Ok(match (row.text("kind")?.as_str(), body) {
                ("put", Some(row)) => Change::Put { was: key, row },
                ("rest", Some(text)) => Change::Rest {
                    key: key.ok_or_else(missing)?,
                    part: usize::try_from(row.int("part")?).map_err(|_| missing())?,
                    text,
                },
                _ => Change::Gone {
                    key: key.ok_or_else(missing)?,
                },
            })
        },
    )
}

fn write(tx: &impl Sql) -> Result<(), DbFault> {
    let long = "\u{1}".repeat(LONG);
    tx.run(
        "INSERT INTO wide (name, said, c0, c39) VALUES ('a', ?, 1, 9007199254740991)",
        &[long.as_str().into()],
    )?;
    tx.script(
        "INSERT INTO wide (name, said, c31) VALUES ('b', json_object('q', '\"'), -1), (NULL, '', 0);
         UPDATE wide SET more = json_array(name), c5 = 5 WHERE name = 'a';
         DELETE FROM wide WHERE name IS NULL;
         INSERT INTO keyed VALUES ('x', 1), ('y', 1), ('z', 2);
         UPDATE keyed SET b = 7 WHERE a = 'x';
         DELETE FROM keyed WHERE a = 'y';
         INSERT OR REPLACE INTO keyed VALUES ('z', 2)",
    )
}

pub(super) fn tells<D: Database>(db: &D) -> Outcome {
    let same = settle(db.look(|tx| {
        tx.script(TABLES)?;
        let tables = tx.tables()?;
        for table in &tables {
            tx.record(table)?;
        }
        write(tx)?;
        for table in tables.iter().map(Table::numbered) {
            let staged = table.staged();
            tx.stage(&staged)?;
            for change in changes(tx, &table)? {
                tx.replay(&staged, &change)?;
            }
        }
        tx.rows(SAME, &[], |row| row.int("n"))
    }))?;
    expect("rebuilt", &same, &vec![2222])?;
    let left = settle(db.look(|tx| {
        tx.script(TABLES)?;
        for table in tx.tables()? {
            tx.record(&table)?;
        }
        let made = tx.recorders()?;
        for recorder in &made {
            tx.drop_one(Dropped::Recorder(recorder))?;
        }
        Ok::<_, DbFault>((made.len(), tx.recorders()?.len()))
    }))?;
    expect("triggers", &left, &(6, 0))
}
