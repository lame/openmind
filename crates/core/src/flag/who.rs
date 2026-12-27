//! For whom a flag is asked.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::By;

/// A browser, by the random id that a site made for it.
pub const VISITOR: &str = "visitor";
/// Someone who signed in. Only Openmind says who that is and what is known of them.
pub const PERSON: &str = "person";

/// What names or reaches someone, as a word of the name of an attribute.
const NAMES: [&str; 14] = [
    "key",
    "id",
    "name",
    "firstname",
    "lastname",
    "fullname",
    "username",
    "email",
    "mail",
    "phone",
    "mobile",
    "address",
    "birthday",
    "ip",
];
/// Fewer make no phone number.
const DIGITS_OF_A_PHONE: usize = 7;

/// Of what a group of visitors has in common.
const LONGEST_SAID: usize = 40;

pub(super) fn visitor() -> String {
    VISITOR.to_owned()
}

/// What is known of one thing: a visitor, a person, a device, a studio.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Traits {
    /// Empty where it is not known, such as for a visitor who did not agree to an id.
    #[serde(default)]
    pub key: String,
    #[serde(flatten)]
    pub known: Map<String, Value>,
}

/// Everything known of the one who asks, by kind. Often only a visitor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Who(pub BTreeMap<String, Traits>);

impl Who {
    pub fn key(&self, kind: &str) -> Option<&str> {
        let key = self.0.get(kind).map(|traits| traits.key.as_str());
        key.filter(|key| !key.is_empty())
    }

    /// `None` where it is not known. An attribute that begins with `/` goes inside.
    pub(super) fn find(&self, kind: &str, attribute: &str) -> Option<Value> {
        let traits = self.0.get(kind)?;
        let found = match attribute {
            "key" => return self.key(kind).map(Value::from),
            "anonymous" => {
                let said = traits.known.get(attribute).cloned();
                return Some(said.unwrap_or(Value::Bool(false)));
            }
            path if path.starts_with('/') => inside(&traits.known, path),
            name => traits.known.get(name),
        };
        found.filter(|value| !value.is_null()).cloned()
    }

    /// What someone has there in a word or a number, if it is short. Never the key, because that
    /// names them.
    pub fn says(&self, by: &By) -> Option<String> {
        let attribute = by.attribute.as_deref().filter(|name| *name != "key")?;
        let text = match self.find(&by.kind, attribute)? {
            Value::String(text) => text,
            Value::Bool(is) => is.to_string(),
            Value::Number(number) => number.to_string(),
            Value::Null | Value::Array(_) | Value::Object(_) => return None,
        };
        let length = text.chars().count();
        let fits = (1..=LONGEST_SAID).contains(&length) && !reaches_someone(&text);
        fits.then_some(text)
    }

    /// What decides the draw. Only a text or a whole number stays the same however it is written.
    pub(super) fn drawn_by(&self, kind: &str, attribute: Option<&str>) -> Option<String> {
        let found = self.find(kind, attribute.unwrap_or("key"))?;
        let is_whole = found.is_i64() || found.is_u64();
        let text = found.as_str().filter(|text| !text.is_empty());
        text.map(str::to_owned)
            .or_else(|| is_whole.then(|| found.to_string()))
    }
}

/// An email address or a phone number, whatever the attribute is called.
fn reaches_someone(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    text.contains('@') || digits >= DIGITS_OF_A_PHONE
}

impl By {
    /// Whether each group would be one person, by the name of the attribute. `/` goes inside, where
    /// nobody can say what is there.
    pub fn names_someone(&self) -> bool {
        let Some(attribute) = self.attribute.as_deref() else {
            return true;
        };
        let mut words = String::new();
        let mut was_small = false;
        for letter in attribute.chars() {
            if letter.is_ascii_uppercase() && was_small {
                words.push('_');
            }
            was_small = letter.is_ascii_lowercase();
            words.push(letter.to_ascii_lowercase());
        }
        let mut words = words.split(|letter: char| !letter.is_ascii_alphanumeric());
        attribute.contains('/') || words.any(|word| NAMES.contains(&word))
    }
}

fn inside<'a>(known: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let (first, rest) = match path.trim_start_matches('/').split_once('/') {
        Some((first, rest)) => (first, format!("/{rest}")),
        None => (path.trim_start_matches('/'), String::new()),
    };
    known.get(first)?.pointer(&rest)
}
