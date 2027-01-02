//! Every change of every row, in the order they happened, for whoever keeps a copy
//! (`docs/design/31-ledger.md`).
//!
//! Triggers write the lines, so nothing can forget to. A line says what a row is now, and an end
//! line closes each change. Without a reader no line is written at all.

use openmind_core::ledger::{Mark, Place, Said};
use openmind_ports::database::{Change, Database, DbFault, Dropped, Row, Sql};
use openmind_ports::two_texts;

use crate::backup::tables;
use crate::columns::{first, number};

/// The names begin with `_`, so a backup passes over them and nothing records what happens in them.
const TABLES: &str = "
CREATE TABLE IF NOT EXISTS _ledger (
  n INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('put','rest','gone','step','begin','end','by_hand')),
  tbl TEXT,
  key_json TEXT,
  part INTEGER,
  body TEXT,
  at INTEGER,
  mark TEXT
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_readers (
  reader TEXT PRIMARY KEY,
  read_until INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_triggers (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  form INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_recorded (
  trigger_name TEXT PRIMARY KEY
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_sender (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  generation TEXT NOT NULL,
  begun_at INTEGER NOT NULL,
  begins_after INTEGER NOT NULL,
  next_place INTEGER NOT NULL DEFAULT 0,
  before_sha256 TEXT,
  arrived_at INTEGER,
  packed_until INTEGER,
  tries INTEGER NOT NULL DEFAULT 0,
  next_try_at INTEGER NOT NULL,
  copied_at INTEGER,
  copy_next_at INTEGER NOT NULL,
  copy_asked_at INTEGER,
  looked_over_at INTEGER,
  off_at INTEGER
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_place (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  name TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_care (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  care_json TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_notes (
  person_id TEXT PRIMARY KEY,
  kept_at INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_wrong (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  since INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS _ledger_packed (
  part INTEGER PRIMARY KEY,
  body TEXT NOT NULL
) STRICT;
";

/// Raised whenever the text of the triggers changes. Then each database gets the new ones.
const FORM: i64 = 1;

/// The end of a change, if it wrote anything. Its mark tells it from any other with its number,
/// also after the database went back in time.
const END: &str = two_texts!(
    sqlite: "INSERT INTO _ledger (kind, at, mark)
       SELECT ?1, CAST(unixepoch('subsec') * 1000 AS INTEGER), hex(randomblob(16))
       WHERE (SELECT kind FROM _ledger ORDER BY n DESC LIMIT 1) NOT IN ('end', 'by_hand')",
    postgres: "INSERT INTO _ledger (kind, at, mark)
       SELECT ?1, CAST(extract(epoch FROM clock_timestamp()) * 1000 AS BIGINT), gen_random_uuid()
       WHERE (SELECT kind FROM _ledger ORDER BY n DESC LIMIT 1) NOT IN ('end', 'by_hand')",
);

/// Makes the tables of the ledger if they are not there.
pub(crate) fn lay_out(tx: &impl Sql) -> Result<(), DbFault> {
    tx.script(TABLES)
}

/// One change, all or nothing, with its end in the ledger. Whatever writes goes through here.
pub fn change<D: Database, T, E: From<DbFault>>(
    database: &D,
    work: impl FnOnce(&D::Tx) -> Result<T, E>,
) -> Result<T, E> {
    database.transact(|tx| {
        close_by_hand(tx)?;
        let answer = work(tx)?;
        tx.run(END, &["end".into()])?;
        Ok(answer)
    })
}

/// What has no end was not written by us, but by someone in the platform's own editor.
fn close_by_hand(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run(END, &["by_hand".into()]).map(drop)
}

/// From here on lines are kept until this reader has read them. It gets an end of its own, because
/// what changed while nobody read has no lines, so an older end would not say where it began.
pub fn sign_up(tx: &impl Sql, reader: &str) -> Result<Place, DbFault> {
    close_by_hand(tx)?;
    write_end(tx)?;
    let place = newest(tx)?.ok_or(DbFault::Corrupt { column: "n" })?;
    tx.run(
        "INSERT INTO _ledger_readers (reader, read_until) VALUES (?1, ?2)
         ON CONFLICT (reader) DO UPDATE SET read_until = excluded.read_until",
        &[reader.into(), place.number.into()],
    )?;
    Ok(place)
}

/// An end line, also where no change is before it.
fn write_end(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run(
        two_texts!(
            sqlite: "INSERT INTO _ledger (kind, at, mark) VALUES
               ('end', CAST(unixepoch('subsec') * 1000 AS INTEGER), hex(randomblob(16)))",
            postgres: "INSERT INTO _ledger (kind, at, mark) VALUES
               ('end', CAST(extract(epoch FROM clock_timestamp()) * 1000 AS BIGINT),
                gen_random_uuid())",
        ),
        &[],
    )
    .map(drop)
}

/// The end of the newest whole change. `None` if nobody ever read.
pub fn newest(tx: &impl Sql) -> Result<Option<Place>, DbFault> {
    let found = tx.rows(
        "SELECT n, mark FROM _ledger WHERE kind IN ('end', 'by_hand')
         ORDER BY n DESC LIMIT 1",
        &[],
        |row| {
            Ok(Place {
                number: row.int("n")?,
                mark: row.text("mark")?,
            })
        },
    )?;
    Ok(first(found))
}

/// Lines that are thrown away in one step. More than any reader reads at once, so that they keep up.
const CLEARED_AT_ONCE: i64 = 5_000;

/// Characters of lines that are read at once, and the line that goes over it.
const AT_ONCE: i64 = 2_000_000;

/// The next lines of whole changes after a place, no more than `at_most`, and fewer if they are
/// long.
pub fn lines(tx: &impl Sql, after: i64, at_most: u16) -> Result<Vec<(i64, Said)>, DbFault> {
    let until = newest(tx)?.map_or(0, |place| place.number);
    tx.rows(
        "SELECT n, kind, tbl, key_json, part, body, at, mark
         FROM (SELECT *, sum(length(body)) OVER (ORDER BY n) - coalesce(length(body), 0) AS before
               FROM (SELECT * FROM _ledger WHERE n > ?1 AND n <= ?2 ORDER BY n LIMIT ?3) AS next)
           AS sized
         WHERE coalesce(before, 0) < ?4 ORDER BY n",
        &[
            after.into(),
            until.into(),
            i64::from(at_most).into(),
            AT_ONCE.into(),
        ],
        |row| Ok((row.int("n")?, said(row)?)),
    )
}

fn said(row: &dyn Row) -> Result<Said, DbFault> {
    let kind = row.text("kind")?;
    Ok(match kind.as_str() {
        "begin" => Said::Begin,
        "step" => Said::Step {
            name: row.text("tbl")?,
            sha256: row.text("body")?,
        },
        "end" | "by_hand" => Said::End(Mark {
            at_ms: row.int("at")?,
            mark: row.text("mark")?,
            is_by_hand: kind == "by_hand",
        }),
        kind => Said::Row {
            table: row.text("tbl")?,
            change: change_of(row, kind)?,
        },
    })
}

fn change_of(row: &dyn Row, kind: &str) -> Result<Change, DbFault> {
    Ok(match kind {
        "put" => Change::Put {
            was: row.maybe_text("key_json")?,
            row: row.text("body")?,
        },
        "rest" => Change::Rest {
            key: row.text("key_json")?,
            part: number(row, "part")?,
            text: row.text("body")?,
        },
        _ => Change::Gone {
            key: row.text("key_json")?,
        },
    })
}

/// Whether this reader is still waited for, and nobody else reads in its name.
pub fn stands_at(tx: &impl Sql, reader: &str, number: i64) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT read_until FROM _ledger_readers WHERE reader = ?",
        &[reader.into()],
        |row| row.int("read_until"),
    )?;
    Ok(first(found) == Some(number))
}

/// Whether a reader who says that it is at this place can go on from there. It cannot once it was
/// signed off, or if the database went back in time: then another change has the number, or none.
pub fn goes_on_from(tx: &impl Sql, reader: &str, place: &Place) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT mark FROM _ledger JOIN _ledger_readers ON n >= read_until
         WHERE n = ?1 AND reader = ?2",
        &[place.number.into(), reader.into()],
        |row| row.maybe_text("mark"),
    )?;
    Ok(first(found)
        .flatten()
        .is_some_and(|mark| mark == place.mark))
}

/// How many lines wait for this reader, about. `None`: it was signed off, or never began.
pub fn waiting(tx: &impl Sql, reader: &str) -> Result<Option<i64>, DbFault> {
    let found = tx.rows(
        "SELECT (SELECT max(n) FROM _ledger) - read_until AS n FROM _ledger_readers WHERE reader = ?",
        &[reader.into()],
        |row| row.int("n"),
    )?;
    Ok(first(found))
}

/// This reader has what comes until there. What nobody waits for any more goes, or as much of it as
/// one step may take. The copy for reports throws away the rest in steps, also where it is not used.
pub fn read_until(tx: &impl Sql, reader: &str, number: i64) -> Result<(), DbFault> {
    tx.run(
        "UPDATE _ledger_readers SET read_until = ?2 WHERE reader = ?1",
        &[reader.into(), number.into()],
    )?;
    clear_some(tx).map(drop)
}

/// Nothing is kept for this reader any more.
pub fn sign_off(tx: &impl Sql, reader: &str) -> Result<(), DbFault> {
    tx.run(
        "DELETE FROM _ledger_readers WHERE reader = ?",
        &[reader.into()],
    )?;
    clear_some(tx).map(drop)
}

/// The same, and all that waited goes later, in steps: [`clear_some`].
pub fn leave(tx: &impl Sql, reader: &str) -> Result<(), DbFault> {
    let sql = "DELETE FROM _ledger_readers WHERE reader = ?";
    tx.run(sql, &[reader.into()]).map(drop)
}

/// A step of [`clear`]. Whether there is more.
pub fn clear_some(tx: &impl Sql) -> Result<bool, DbFault> {
    let gone = tx.run(
        "DELETE FROM _ledger WHERE n < (SELECT max(n) FROM _ledger)
           AND n < coalesce((SELECT min(read_until) FROM _ledger_readers),
             (SELECT max(n) FROM _ledger))
           AND n < (SELECT min(n) FROM _ledger) + ?",
        &[CLEARED_AT_ONCE.into()],
    )?;
    Ok(gone > 0)
}

/// The newest line always stays, so that no number is ever given twice. So does the one that a reader
/// has come to, because its mark says whether the reader can go on from there.
fn clear(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run(
        "DELETE FROM _ledger WHERE n < (SELECT max(n) FROM _ledger)
           AND n < coalesce((SELECT min(read_until) FROM _ledger_readers),
             (SELECT max(n) FROM _ledger))",
        &[],
    )?;
    Ok(())
}

/// Before everything is exchanged. Whoever read until now has to begin again with a full copy, and
/// sees that by being signed off.
pub(crate) fn begin_anew(tx: &impl Sql) -> Result<(), DbFault> {
    lay_out(tx)?;
    tx.run("INSERT INTO _ledger (kind) VALUES ('begin')", &[])?;
    write_end(tx)?;
    tx.run("DELETE FROM _ledger_readers", &[])?;
    clear(tx)
}

/// Takes the triggers away, so that a step may change tables and rows.
pub(crate) fn stop_recording(tx: &impl Sql) -> Result<(), DbFault> {
    for recorder in tx.recorders()? {
        tx.drop_one(Dropped::Recorder(&recorder))?;
    }
    tx.run("DELETE FROM _ledger_triggers", &[])?;
    Ok(())
}

/// Gives every table its triggers, unless they are there.
pub(crate) fn go_on_recording(tx: &impl Sql) -> Result<(), DbFault> {
    let form = tx.rows("SELECT form FROM _ledger_triggers", &[], |row| {
        row.int("form")
    })?;
    match first(form) {
        Some(FORM) => return Ok(()),
        Some(_) => before_steps(tx)?,
        None => stop_recording(tx)?,
    }
    for table in tables(tx)? {
        tx.record(&table)?;
    }
    tx.run("DELETE FROM _ledger_recorded", &[])?;
    for recorder in tx.recorders()? {
        tx.run(
            "INSERT INTO _ledger_recorded (trigger_name) VALUES (?)",
            &[recorder.as_str().into()],
        )?;
    }
    tx.run(
        "INSERT INTO _ledger_triggers (only_one, form) VALUES (1, ?)",
        &[FORM.into()],
    )?;
    Ok(())
}

/// Whether every table still has the triggers that we gave it. If not, changes went by unseen, so
/// whoever reads is signed off in the same transaction, and begins again with a full copy.
fn saw_everything(tx: &impl Sql) -> Result<bool, DbFault> {
    let mut ours = tx.rows("SELECT trigger_name FROM _ledger_recorded", &[], |row| {
        row.text("trigger_name")
    })?;
    let mut here = tx.recorders()?;
    ours.sort_unstable();
    here.sort_unstable();
    let for_each = tables(tx)?.len().saturating_mul(3);
    if ours == here && here.len() == for_each {
        return Ok(true);
    }
    tx.run("DELETE FROM _ledger_readers", &[])?;
    clear(tx)?;
    Ok(false)
}

/// Before steps take the triggers away and all of them come back, which would hide a missing one.
pub(crate) fn before_steps(tx: &impl Sql) -> Result<(), DbFault> {
    saw_everything(tx)?;
    stop_recording(tx)
}

/// Closes what somebody wrote by hand, and puts missing triggers back. `false` if one was missing.
fn look_over(tx: &impl Sql) -> Result<bool, DbFault> {
    close_by_hand(tx)?;
    if saw_everything(tx)? {
        return Ok(true);
    }
    stop_recording(tx)?;
    go_on_recording(tx)?;
    Ok(false)
}

/// The rows that a step rewrote get no lines of their own.
pub(crate) fn note_step(tx: &impl Sql, name: &str, sha256: &str) -> Result<(), DbFault> {
    tx.run(
        "INSERT INTO _ledger (kind, tbl, body)
         SELECT 'step', ?1, ?2 WHERE EXISTS (SELECT 1 FROM _ledger_readers)",
        &[name.into(), sha256.into()],
    )?;
    Ok(())
}

mod sending;
pub(crate) use sending::look;
#[cfg(test)]
mod tests;
