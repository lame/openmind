//! From a column to a type of the rules, and back. A value that does not fit is `Corrupt`, never
//! guessed.

use std::str::FromStr;

use jiff::Timestamp;
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, SqlValue};
use openmind_ports::repos::Saved;
use serde::Serialize;
use serde::de::{DeserializeOwned, IntoDeserializer, value::StringDeserializer};

type Read<T> = Result<T, DbFault>;

/// An id, a language, a day: anything that reads itself from text.
pub fn parsed<T: FromStr>(row: &dyn Row, column: &'static str) -> Read<T> {
    row.text(column)?
        .parse()
        .map_err(|_| DbFault::Corrupt { column })
}

pub fn maybe_parsed<T: FromStr>(row: &dyn Row, column: &'static str) -> Read<Option<T>> {
    let text = row.maybe_text(column)?;
    text.map(|text| text.parse())
        .transpose()
        .map_err(|_| DbFault::Corrupt { column })
}

pub fn number<T: TryFrom<i64>>(row: &dyn Row, column: &'static str) -> Read<T> {
    row.int(column)?
        .try_into()
        .map_err(|_| DbFault::Corrupt { column })
}

pub fn maybe_number<T: TryFrom<i64>>(row: &dyn Row, column: &'static str) -> Read<Option<T>> {
    let number = row.maybe_int(column)?.map(T::try_from);
    number.transpose().map_err(|_| DbFault::Corrupt { column })
}

pub fn cents(row: &dyn Row, column: &'static str) -> Read<Cents> {
    Cents::new(row.int(column)?).map_err(|_| DbFault::Corrupt { column })
}

pub fn maybe_cents(row: &dyn Row, column: &'static str) -> Read<Option<Cents>> {
    let amount = row.maybe_int(column)?.map(Cents::new);
    amount.transpose().map_err(|_| DbFault::Corrupt { column })
}

fn instant(column: &'static str) -> impl Fn(i64) -> Read<Timestamp> {
    move |at| Timestamp::from_millisecond(at).map_err(|_| DbFault::Corrupt { column })
}

pub fn time(row: &dyn Row, column: &'static str) -> Read<Timestamp> {
    row.int(column).and_then(instant(column))
}

pub fn maybe_time(row: &dyn Row, column: &'static str) -> Read<Option<Timestamp>> {
    row.maybe_int(column)?.map(instant(column)).transpose()
}

pub fn at(time: Timestamp) -> SqlValue {
    time.as_millisecond().into()
}

pub fn maybe_at(time: Option<Timestamp>) -> SqlValue {
    time.map(Timestamp::as_millisecond).into()
}

pub fn json<T: DeserializeOwned>(row: &dyn Row, column: &'static str) -> Read<T> {
    serde_json::from_str(&row.text(column)?).map_err(|_| DbFault::Corrupt { column })
}

pub fn maybe_json<T: DeserializeOwned>(row: &dyn Row, column: &'static str) -> Read<Option<T>> {
    let text = row.maybe_text(column)?;
    text.map(|text| serde_json::from_str(&text))
        .transpose()
        .map_err(|_| DbFault::Corrupt { column })
}

pub fn as_json(value: &(impl Serialize + ?Sized)) -> Read<SqlValue> {
    let text = serde_json::to_string(value).map_err(|_| DbFault::TooLarge)?;
    Ok(SqlValue::Text(text))
}

/// What a change that asks for the version came to, from the number of rows it wrote.
pub fn saved(changed: u64) -> Saved {
    match changed {
        0 => Saved::SomeoneElseChangedIt,
        _ => Saved::Yes,
    }
}

/// An enum by the word it has over the wire. A test compares the words with the `CHECK` lists.
pub fn chosen<T: DeserializeOwned>(row: &dyn Row, column: &'static str) -> Read<T> {
    let word: StringDeserializer<serde::de::value::Error> = row.text(column)?.into_deserializer();
    T::deserialize(word).map_err(|_| DbFault::Corrupt { column })
}

pub fn word<T: Serialize>(chosen: &T) -> Read<SqlValue> {
    match serde_json::to_value(chosen) {
        Ok(serde_json::Value::String(word)) => Ok(SqlValue::Text(word)),
        Ok(_) | Err(_) => Err(DbFault::TooLarge),
    }
}

/// What a row marks with a 1, of these columns.
pub fn marked<T: Copy>(row: &dyn Row, columns: &[(&'static str, T)]) -> Result<Vec<T>, DbFault> {
    let mut found = Vec::new();
    for (column, what) in columns {
        if row.int(column)? == 1 {
            found.push(*what);
        }
    }
    Ok(found)
}

pub fn first<T>(rows: Vec<T>) -> Option<T> {
    rows.into_iter().next()
}
