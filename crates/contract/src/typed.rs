//! What a person types into a form, with its limits in its type. The limits go from here into the API
//! description and into the web app, which says at once what does not fit. The server holds every
//! request against the same limits before its action runs, whether that action asks or not.
//!
//! A text that does not fit is still a request that can be read. So a form gets all its wrong fields
//! back together, each by its name: [`read`] notes that something does not fit, and [`misfits`] then
//! says where.

use std::borrow::Cow;
use std::cell::Cell;
use std::cmp::Ordering;
use std::fmt;
use std::marker::PhantomData;

use openmind_core::looks::{As, Typable};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::problem::{FieldCode, FieldProblem};

/// Something that gives out what it holds only if it fits.
pub trait Held {
    type Value;
    fn held(&self) -> Result<Self::Value, FieldCode>;
}

/// Words, which are given out as they were typed also when they do not fit, together with all that is
/// wrong with them.
pub trait Words {
    fn words(&self) -> (String, Vec<FieldCode>);
}

/// One line of at least `MIN` and at most `MAX` letters, without the spaces around it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line<const MIN: usize, const MAX: usize>(String);

/// The same, of several lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines<const MIN: usize, const MAX: usize>(String);

/// What can be read as a `T`: an email address, a day, a language.
pub struct Typed<T>(String, PhantomData<fn() -> T>);

/// A whole number from `MIN` to `MAX`. Every whole number can be sent, so that also one far too large
/// is a wrong field, and not a request that nobody can read.
pub struct Within<T, const MIN: u32, const MAX: u32>(i64, PhantomData<fn() -> T>);

thread_local! {
    static HAS_MISFITS: Cell<bool> = const { Cell::new(false) };
    static SAYS_MISFITS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work`, which reads a request, and says whether something in it does not fit.
pub fn read<T>(work: impl FnOnce() -> T) -> (T, bool) {
    HAS_MISFITS.set(false);
    let done = work();
    (done, HAS_MISFITS.get())
}

/// Something with limits that comes in is held against them at once.
fn note(is_misfit: bool) {
    if is_misfit {
        HAS_MISFITS.set(true);
    }
}

/// Stands in the place of what does not fit while [`misfits`] asks for it.
const MARK: &str = "\u{0}misfit ";

/// The fields that do not fit, by their names, in no promised order. `write` writes the request as JSON.
///
/// Every request can be written already, so this needs no code of its own for each of them. With
/// hundreds of actions, that would be a good part of the whole program.
pub fn misfits(write: impl FnOnce() -> Option<String>) -> Vec<FieldProblem> {
    SAYS_MISFITS.set(true);
    let written = write();
    SAYS_MISFITS.set(false);
    let request: Value = written
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut found = Vec::new();
    collect(&request, "", &mut found);
    found
}

/// Fields that hold the same again for each language. The language is no part of a name.
const BY_LANGUAGE: [&str; 2] = ["copy", "letters"];

fn collect(value: &Value, name: &str, found: &mut Vec<FieldProblem>) {
    match value {
        Value::String(text) => found.extend(marked(text, name)),
        Value::Array(items) => {
            for item in items {
                collect(item, name, found);
            }
        }
        Value::Object(fields) => {
            let last = name.rsplit('.').next().unwrap_or_default();
            for (key, field) in fields {
                let name = match name {
                    "" => key.clone(),
                    _ if BY_LANGUAGE.contains(&last) && field.is_object() => name.to_owned(),
                    _ => format!("{name}.{key}"),
                };
                collect(field, &name, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn marked(text: &str, name: &str) -> Vec<FieldProblem> {
    let codes = text.strip_prefix(MARK).unwrap_or_default().split(' ');
    let codes = codes.filter_map(|code| serde_json::from_value(code.into()).ok());
    codes
        .map(|code| FieldProblem {
            field: name.to_owned(),
            code,
        })
        .collect()
}

fn mark(codes: &[FieldCode]) -> String {
    let names = codes.iter().map(|code| match serde_json::to_value(code) {
        Ok(Value::String(name)) => name,
        _ => String::new(),
    });
    format!("{MARK}{}", names.collect::<Vec<_>>().join(" "))
}

/// `value` as it came, or its mark while [`misfits`] asks and it does not fit.
fn write<S: Serializer>(
    to: S,
    value: &impl Serialize,
    wrong: impl FnOnce() -> Vec<FieldCode>,
) -> Result<S::Ok, S::Error> {
    if SAYS_MISFITS.get() {
        let codes = wrong();
        if !codes.is_empty() {
            return to.serialize_str(&mark(&codes));
        }
    }
    value.serialize(to)
}

/// What is wrong with the number of letters.
fn misfit(text: &str, least: usize, most: usize) -> Option<FieldCode> {
    match text.chars().count() {
        0 if least > 0 => Some(FieldCode::Missing),
        letters if letters < least => Some(FieldCode::TooShort),
        letters if letters > most => Some(FieldCode::TooLong),
        _ => None,
    }
}

fn checked(text: String, limits: (usize, usize), is_plain: bool) -> (String, Vec<FieldCode>) {
    let odd = (!is_plain).then_some(FieldCode::WrongForm);
    let wrong = misfit(&text, limits.0, limits.1).into_iter().chain(odd);
    (text, wrong.collect())
}

fn one_line(typed: &str, limits: (usize, usize)) -> (String, Vec<FieldCode>) {
    let text = typed.trim();
    checked(text.to_owned(), limits, !text.contains(char::is_control))
}

fn many_lines(typed: &str, limits: (usize, usize)) -> (String, Vec<FieldCode>) {
    let lines: Vec<_> = typed.lines().map(str::trim_end).collect();
    let is_plain = lines.iter().all(|line| !line.contains(char::is_control));
    checked(lines.join("\n").trim().to_owned(), limits, is_plain)
}

impl<const MIN: usize, const MAX: usize> Words for Line<MIN, MAX> {
    fn words(&self) -> (String, Vec<FieldCode>) {
        one_line(&self.0, (MIN, MAX))
    }
}

impl<const MIN: usize, const MAX: usize> Words for Lines<MIN, MAX> {
    fn words(&self) -> (String, Vec<FieldCode>) {
        many_lines(&self.0, (MIN, MAX))
    }
}

impl<T: Typable> Held for Typed<T> {
    type Value = T;

    fn held(&self) -> Result<T, FieldCode> {
        if self.0.trim().is_empty() {
            return Err(FieldCode::Missing);
        }
        T::read(&self.0).ok_or(FieldCode::WrongForm)
    }
}

impl<T: TryFrom<i64>, const MIN: u32, const MAX: u32> Held for Within<T, MIN, MAX> {
    type Value = T;

    fn held(&self) -> Result<T, FieldCode> {
        let fits = (i64::from(MIN)..=i64::from(MAX)).contains(&self.0);
        let number = fits.then(|| T::try_from(self.0).ok()).flatten();
        number.ok_or(FieldCode::WrongForm)
    }
}

/// An empty field of a form is the same as one that was left out.
impl<T: Typable> Held for Option<Typed<T>> {
    type Value = Option<T>;

    fn held(&self) -> Result<Option<T>, FieldCode> {
        let filled = self.as_ref().filter(|typed| !typed.0.trim().is_empty());
        filled.map(Held::held).transpose()
    }
}

impl<T: TryFrom<i64>, const MIN: u32, const MAX: u32> Held for Option<Within<T, MIN, MAX>> {
    type Value = Option<T>;

    fn held(&self) -> Result<Option<T>, FieldCode> {
        self.as_ref().map(Held::held).transpose()
    }
}

macro_rules! from_text {
    ($([$($limits:tt)*] $kind:ty, $make:expr;)*) => {
        $(impl<$($limits)*> From<String> for $kind {
            fn from(text: String) -> Self {
                $make(text)
            }
        }

        impl<$($limits)*> From<&str> for $kind {
            fn from(text: &str) -> Self {
                $make(text.to_owned())
            }
        }

        impl<$($limits)*> $kind {
            /// As it came, with the spaces around it. Before an action runs, it is known to fit.
            pub fn as_typed(&self) -> &str {
                &self.0
            }

            pub fn into_typed(self) -> String {
                self.0
            }
        })*
    };
}

macro_rules! words_on_the_wire {
    ($($kind:ident)*) => {
        $(impl<const MIN: usize, const MAX: usize> Serialize for $kind<MIN, MAX> {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                write(to, &self.0, || self.words().1)
            }
        }

        impl<'de, const MIN: usize, const MAX: usize> Deserialize<'de> for $kind<MIN, MAX> {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                let words = String::deserialize(from).map(Self)?;
                note(!words.words().1.is_empty());
                Ok(words)
            }
        }

        impl<const MIN: usize, const MAX: usize> fmt::Display for $kind<MIN, MAX> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        })*
    };
}

words_on_the_wire! { Line Lines }

from_text! {
    [const MIN: usize, const MAX: usize] Line<MIN, MAX>, Self;
    [const MIN: usize, const MAX: usize] Lines<MIN, MAX>, Self;
    [T] Typed<T>, |text| Self(text, PhantomData);
}

impl<const MIN: usize, const MAX: usize> JsonSchema for Line<MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Line{MIN}To{MAX}").into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        words_schema("line", MIN, MAX)
    }
}

impl<const MIN: usize, const MAX: usize> JsonSchema for Lines<MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Lines{MIN}To{MAX}").into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        words_schema("lines", MIN, MAX)
    }
}

/// `x-typed` says that the limits of a field are held by its type.
fn words_schema(kind: &str, least: usize, most: usize) -> Schema {
    let mut schema = json_schema!({ "type": "string", "maxLength": most, "x-typed": kind });
    if least > 0 {
        schema.insert("minLength".to_owned(), least.into());
    }
    schema
}

impl<T: Typable> JsonSchema for Typed<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        As::<T>::schema_name()
    }

    fn json_schema(from: &mut SchemaGenerator) -> Schema {
        As::<T>::json_schema(from)
    }
}

impl<T, const MIN: u32, const MAX: u32> JsonSchema for Within<T, MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Within{MIN}To{MAX}").into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "integer", "minimum": MIN, "maximum": MAX, "x-typed": "whole" })
    }
}

// Written by hand, because a derive would ask the same of `T`, which is only named here.

impl<T> Clone for Typed<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), PhantomData)
    }
}

impl<T> fmt::Debug for Typed<T> {
    /// It may be somebody's address, so it is not printed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Typed(..)")
    }
}

impl<T> Default for Typed<T> {
    fn default() -> Self {
        Self(String::new(), PhantomData)
    }
}

impl<T> PartialEq for Typed<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> Eq for Typed<T> {}

impl<T> PartialOrd for Typed<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Typed<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl<T: Typable> Serialize for Typed<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        write(to, &self.0, || wrong_with(self))
    }
}

impl<'de, T: Typable> Deserialize<'de> for Typed<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let typed = String::deserialize(from).map(Self::from)?;
        note(typed.held().is_err());
        Ok(typed)
    }
}

impl<T, const MIN: u32, const MAX: u32> Clone for Within<T, MIN, MAX> {
    fn clone(&self) -> Self {
        *self
    }
}

/// 0, whether it fits or not, as for a field that was left out.
impl<T, const MIN: u32, const MAX: u32> Default for Within<T, MIN, MAX> {
    fn default() -> Self {
        Self(0, PhantomData)
    }
}

impl<T, const MIN: u32, const MAX: u32> Copy for Within<T, MIN, MAX> {}

impl<T, const MIN: u32, const MAX: u32> fmt::Debug for Within<T, MIN, MAX> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T, const MIN: u32, const MAX: u32> PartialEq for Within<T, MIN, MAX> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T, const MIN: u32, const MAX: u32> Eq for Within<T, MIN, MAX> {}

impl<T: Into<i64>, const MIN: u32, const MAX: u32> From<T> for Within<T, MIN, MAX> {
    fn from(number: T) -> Self {
        Self(number.into(), PhantomData)
    }
}

impl<T: TryFrom<i64> + TryFrom<u32> + Default, const MIN: u32, const MAX: u32> Within<T, MIN, MAX> {
    /// The number. Before an action runs, it is known to fit. One that does not is `MIN` here, so
    /// that nothing outside the limits ever comes out.
    pub fn get(self) -> T {
        let least = || T::try_from(MIN).unwrap_or_default();
        self.held().unwrap_or_else(|_| least())
    }
}

impl<T: TryFrom<i64>, const MIN: u32, const MAX: u32> Serialize for Within<T, MIN, MAX> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        write(to, &self.0, || wrong_with(self))
    }
}

impl<'de, T: TryFrom<i64>, const MIN: u32, const MAX: u32> Deserialize<'de>
    for Within<T, MIN, MAX>
{
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let number = i64::deserialize(from).map(|number| Self(number, PhantomData))?;
        note(number.held().is_err());
        Ok(number)
    }
}

/// For `#[serde(default, deserialize_with = "or_blank")]`: an empty field of a form is the same as
/// one that was left out.
pub fn or_blank<'de, D, T>(from: D) -> Result<Option<Typed<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Typable,
{
    let typed = Option::<String>::deserialize(from)?.map(Typed::from);
    let typed = typed.filter(|typed| !typed.0.trim().is_empty());
    note(typed.held().is_err());
    Ok(typed)
}

fn wrong_with(typed: &impl Held) -> Vec<FieldCode> {
    typed.held().err().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use jiff::civil::Date;
    use openmind_core::contact::Email;
    use serde_json::{from_str, json};

    use super::*;

    fn wrong(words: &impl Words) -> Vec<FieldCode> {
        words.words().1
    }

    #[test]
    fn a_line_is_measured_without_the_spaces_around_it() {
        type Name = Line<2, 4>;
        assert_eq!(Name::from("  Añña ").words(), ("Añña".to_owned(), vec![]));
        assert_eq!(wrong(&Name::from("   ")), [FieldCode::Missing]);
        assert_eq!(wrong(&Name::from("A")), [FieldCode::TooShort]);
        assert_eq!(wrong(&Name::from("Aaaaa")), [FieldCode::TooLong]);
        assert_eq!(wrong(&Name::from("A\nB")), [FieldCode::WrongForm]);
        assert_eq!(wrong(&Lines::<1, 9>::from("A\r\nB  \n")), []);
        assert_eq!(wrong(&Line::<0, 4>::from("")), []);
    }

    #[test]
    fn all_that_can_be_sent_is_read_and_only_what_fits_is_given_out() {
        let email: Typed<Email> = from_str("\"ana\"").unwrap();
        assert_eq!(email.held(), Err(FieldCode::WrongForm));
        assert_eq!(Typed::<Email>::from(" ").held(), Err(FieldCode::Missing));
        assert_eq!(Some(Typed::<Date>::from("")).held(), Ok(None));
        let days: Within<u8, 1, 60> = from_str("4000").unwrap();
        assert_eq!(days.held(), Err(FieldCode::WrongForm));
        assert_eq!(Within::<u8, 1, 60>::from(60).held(), Ok(60));
        assert!(from_str::<Within<u8, 1, 60>>("1.5").is_err());
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    struct Plan {
        name: Line<1, 4>,
        #[serde(default)]
        email: Option<Typed<Email>>,
        copy: BTreeMap<String, Copy>,
        weeks: Vec<Within<u8, 1, 8>>,
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    struct Copy {
        title: Lines<0, 3>,
    }

    #[test]
    fn a_request_says_all_its_wrong_fields_by_name() {
        let good = r#"{"name":"Flow","copy":{"en":{"title":"One"}},"weeks":[1]}"#;
        let (plan, has_misfits) = read(|| from_str::<Plan>(good).unwrap());
        assert!(!has_misfits && misfits(|| serde_json::to_string(&plan).ok()).is_empty());

        let bad =
            r#"{"name":" ","email":"ana","copy":{"es-US":{"title":"Uno\u0007"}},"weeks":[1,9]}"#;
        let (plan, has_misfits) = read(|| from_str::<Plan>(bad).unwrap());
        assert!(has_misfits);
        let found = misfits(|| serde_json::to_string(&plan).ok());
        // In which order depends on how `serde_json` was built, so nobody may count on one.
        let mut found: Vec<_> = found.iter().map(|one| (&*one.field, one.code)).collect();
        found.sort_by_key(|&(field, _)| field);
        assert_eq!(
            found,
            [
                ("copy.title", FieldCode::TooLong),
                ("copy.title", FieldCode::WrongForm),
                ("email", FieldCode::WrongForm),
                ("name", FieldCode::Missing),
                ("weeks", FieldCode::WrongForm),
            ]
        );
        // Afterwards it is written as it came.
        assert!(serde_json::to_string(&plan).unwrap().contains("\"ana\""));
    }

    #[test]
    fn the_limits_are_in_the_description() {
        let made = json!([
            schemars::schema_for!(Line<1, 80>),
            schemars::schema_for!(Within<u8, 1, 60>),
        ]);
        assert_eq!(made.pointer("/0/maxLength"), Some(&json!(80)));
        assert_eq!(made.pointer("/0/minLength"), Some(&json!(1)));
        assert_eq!(made.pointer("/1/maximum"), Some(&json!(60)));
    }
}
