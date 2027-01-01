//! The rows that name a client in tables that grow with the years. They are found a part at a time,
//! while the studio works, and deleted by their keys.

use jiff::Timestamp;
use openmind_core::id::{Id, Person, id_text};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::erasing::{NamedBy, Trace, TraceIn};

use crate::columns::{at, first};

/// Words that one statement looks for. Text is made small once for all of them.
const WORDS: usize = 4;
/// After every key.
const END: &str = "\u{10ffff}";

/// Whether a text has one of four words. Taking the word out changes it then, on every database.
macro_rules! has_words {
    ($text:literal) => {
        concat!(
            "EXISTS (SELECT 1 FROM (SELECT lower(",
            $text,
            ") AS said) AS all_of_it
               WHERE replace(said, ?1, '') <> said OR replace(said, ?2, '') <> said
                 OR replace(said, ?3, '') <> said OR replace(said, ?4, '') <> said)"
        )
    };
}

/// An invitation to a live event. Its address is sealed.
macro_rules! invites {
    () => {
        r#"kind = 'SendLive' AND effect_json LIKE '%"about":{"invite":{%'"#
    };
}

/// An answer, and who got it.
macro_rules! answers {
    ($where:literal) => {
        concat!(
            "SELECT actor_key AS a, idempotency_key AS b, 0 AS is_sealed FROM command_receipts
             WHERE ",
            has_words!("actor_key || ' ' || answer_json"),
            " AND ",
            $where
        )
    };
}

/// An effect, with what it is about and its lane. An invitation counts for everyone.
macro_rules! effects {
    ($where:literal) => {
        concat!(
            "SELECT effect_id AS a, CASE WHEN ",
            invites!(),
            " THEN 1 ELSE 0 END AS is_sealed FROM effects WHERE (",
            invites!(),
            " OR ",
            has_words!("effect_json || ' ' || once_key || ' ' || lane"),
            ") AND ",
            $where
        )
    };
}

const ANSWERS: &str = answers!(
    "(actor_key, idempotency_key) > (?5, ?6) AND (actor_key, idempotency_key) <= (?7, ?8)"
);
const NEW_ANSWERS: &str = answers!("at >= ?5");
const EFFECTS: &str = effects!("effect_id > ?5 AND effect_id <= ?6");
const NEW_EFFECTS: &str = effects!("effect_id >= ?5");
/// A number is looked for with its import, and an email in every import.
const STAGED: &str = "
SELECT import_id AS a, part AS b, outside_id AS c, 0 AS is_sealed FROM import_rows
WHERE (lower(who) IN (?1, ?2, ?3, ?4) OR import_id || ' ' || who IN (?1, ?2, ?3, ?4))
  AND (import_id, part, outside_id) > (?5, ?6, ?7)
  AND (import_id, part, outside_id) <= (?8, ?9, ?10)
";

/// The key of the last row of the next part. It reads only keys.
fn next(r#in: TraceIn) -> &'static str {
    match r#in {
        TraceIn::Answers => {
            "SELECT actor_key AS a, idempotency_key AS b FROM command_receipts
             WHERE (actor_key, idempotency_key) > (?, ?)
             ORDER BY actor_key, idempotency_key LIMIT 1 OFFSET ?"
        }
        TraceIn::Effects => {
            "SELECT effect_id AS a FROM effects WHERE effect_id > ?
             ORDER BY effect_id LIMIT 1 OFFSET ?"
        }
        TraceIn::Staged => {
            "SELECT import_id AS a, part AS b, outside_id AS c FROM import_rows
             WHERE (import_id, part, outside_id) > (?, ?, ?)
             ORDER BY import_id, part, outside_id LIMIT 1 OFFSET ?"
        }
    }
}

/// How many columns the key has.
fn width(r#in: TraceIn) -> usize {
    match r#in {
        TraceIn::Answers => 2,
        TraceIn::Effects => 1,
        TraceIn::Staged => 3,
    }
}

fn key_of(r#in: TraceIn, row: &dyn Row) -> Result<Vec<String>, DbFault> {
    let columns = ["a", "b", "c"].into_iter().take(width(r#in));
    columns.map(|column| row.text(column)).collect()
}

/// A key as values. What is missing of it is `rest`.
fn bound(r#in: TraceIn, key: &[String], rest: &str) -> Vec<SqlValue> {
    let known = key.iter().map(String::as_str);
    let all = known.chain(std::iter::repeat(rest));
    all.take(width(r#in)).map(SqlValue::from).collect()
}

fn found(
    tx: &impl Sql,
    (r#in, sql): (TraceIn, &'static str),
    values: &[SqlValue],
) -> Result<Vec<Trace>, DbFault> {
    tx.rows(sql, values, |row| {
        Ok(Trace {
            r#in,
            key: key_of(r#in, row)?,
            is_sealed: row.int("is_sealed")? == 1,
        })
    })
}

/// Asks once for each four words. `rest` are the other values.
fn with_words(
    tx: &impl Sql,
    asked: (TraceIn, &'static str),
    words: &[String],
    rest: &[SqlValue],
) -> Result<Vec<Trace>, DbFault> {
    let mut all: Vec<Trace> = Vec::new();
    for some in words.chunks(WORDS) {
        let four = some.iter().cycle().take(WORDS);
        let mut values: Vec<SqlValue> = four.map(|word| word.as_str().into()).collect();
        values.extend_from_slice(rest);
        all.extend(found(tx, asked, &values)?);
    }
    all.sort_by(|one, other| one.key.cmp(&other.key));
    all.dedup();
    Ok(all)
}

pub(super) fn next_part(
    tx: &impl Sql,
    r#in: TraceIn,
    after: &[String],
    most: u32,
) -> Result<Option<Vec<String>>, DbFault> {
    let mut values = bound(r#in, after, "");
    values.push(i64::from(most.saturating_sub(1)).into());
    Ok(first(
        tx.rows(next(r#in), &values, |row| key_of(r#in, row))?,
    ))
}

pub(super) fn traces(
    tx: &impl Sql,
    r#in: TraceIn,
    (after, until): (&[String], Option<&[String]>),
    named: &NamedBy,
) -> Result<Vec<Trace>, DbFault> {
    let mut between = bound(r#in, after, "");
    between.extend(bound(r#in, until.unwrap_or_default(), END));
    match r#in {
        TraceIn::Answers => with_words(tx, (r#in, ANSWERS), &named.words, &between),
        TraceIn::Effects => with_words(tx, (r#in, EFFECTS), &named.words, &between),
        TraceIn::Staged => {
            let words: Vec<String> = named.emails.iter().chain(&named.numbers).cloned().collect();
            with_words(tx, (r#in, STAGED), &words, &between)
        }
    }
}

/// An id begins with its time, so those of effects that came since stand at the end.
pub(super) fn new_traces(
    tx: &impl Sql,
    since: Timestamp,
    named: &NamedBy,
) -> Result<Vec<Trace>, DbFault> {
    let from = u64::try_from(since.as_millisecond()).unwrap_or_default();
    let from = id_text("eff", from, [0; 10]);
    let (answers, effects) = (TraceIn::Answers, TraceIn::Effects);
    let mut all = with_words(tx, (answers, NEW_ANSWERS), &named.words, &[at(since)])?;
    let from = [from.as_str().into()];
    all.extend(with_words(tx, (effects, NEW_EFFECTS), &named.words, &from)?);
    Ok(all)
}

/// What is deleted by the key of a trace.
pub(super) fn forgets(r#in: TraceIn, is_sealed: bool) -> &'static [&'static str] {
    match (r#in, is_sealed) {
        (TraceIn::Answers, _) => {
            &["DELETE FROM command_receipts WHERE actor_key = ?1 AND idempotency_key = ?2"]
        }
        (TraceIn::Effects, false) => &["DELETE FROM effects WHERE effect_id = ?1
               AND state <> 'running' AND kind <> 'DeleteFile'"],
        (TraceIn::Effects, true) => &["DELETE FROM effects WHERE effect_id = ?1
               AND state IN ('done', 'failed', 'dropped')"],
        (TraceIn::Staged, _) => &[
            "DELETE FROM unheard_bookings
             WHERE ?2 = 'bookings' AND import_id = ?1 AND outside_id = ?3",
            "DELETE FROM import_rows WHERE import_id = ?1 AND part = ?2 AND outside_id = ?3",
        ],
    }
}

pub(super) fn forget(tx: &impl Sql, traces: &[Trace]) -> Result<(), DbFault> {
    for trace in traces {
        let values = bound(trace.r#in, &trace.key, "");
        for step in forgets(trace.r#in, trace.is_sealed) {
            tx.run(step, &values)?;
        }
    }
    Ok(())
}

const ADDRESSES: &str = "SELECT kind, value, lower(value) AS word FROM contact_points
WHERE person_id = ? ORDER BY kind, value";

const HOLDERS: &str = "SELECT person_id FROM contact_points WHERE kind = ? AND value = ?";

const NAMES: &str = "SELECT lower(trim(given_name || ' ' || family_name)) AS word FROM people
WHERE person_id = ? AND given_name <> '' AND family_name <> ''";

const NUMBERS: &str = "SELECT import_id || ' ' || outside_id AS word FROM import_rows
WHERE our_id = ? AND part = 'people' ORDER BY import_id, outside_id";

/// The addresses of one that nobody has who is not among `people`. With each, whether it is an email.
fn addresses(
    tx: &impl Sql,
    person: &Id<Person>,
    people: &[Id<Person>],
) -> Result<Vec<(String, bool)>, DbFault> {
    let all = tx.rows(ADDRESSES, &[person.as_str().into()], |row| {
        Ok((row.text("kind")?, row.text("value")?, row.text("word")?))
    })?;
    let mut own = Vec::new();
    for (kind, value, word) in all {
        let address = [kind.as_str().into(), value.as_str().into()];
        let holders = tx.rows(HOLDERS, &address, |row| row.text("person_id"))?;
        let is_own = |holder: &String| people.iter().any(|one| one.as_str() == holder);
        if holders.iter().all(is_own) {
            own.push((word, kind == "email"));
        }
    }
    Ok(own)
}

pub(super) fn named_by(tx: &impl Sql, people: &[Id<Person>]) -> Result<NamedBy, DbFault> {
    let mut named = NamedBy::default();
    for person in people {
        let id = [person.as_str().into()];
        named.words.push(person.as_str().to_lowercase());
        named
            .words
            .extend(tx.rows(NAMES, &id, |row| row.text("word"))?);
        for (word, is_email) in addresses(tx, person, people)? {
            named.words.push(word.clone());
            named.emails.extend(is_email.then_some(word));
        }
        named
            .numbers
            .extend(tx.rows(NUMBERS, &id, |row| row.text("word"))?);
    }
    for words in [&mut named.words, &mut named.emails, &mut named.numbers] {
        words.sort();
        words.dedup();
    }
    Ok(named)
}
