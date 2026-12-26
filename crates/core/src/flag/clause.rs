//! Whether one question about a visitor is answered with yes.

use jiff::Timestamp;
use regex_lite::RegexBuilder;
use serde_json::Value;

use super::semver::Version;
use super::{Clause, Test, Who};

/// Bytes that one regular expression may take once it is read.
const LARGEST_PATTERN: usize = 100_000;
/// Of a list that is known of someone, only the first ones count. A page can send any list.
const MOST_LISTED: usize = 100;

/// Every question but `in_segment`, which needs the segments.
pub(super) fn fits(clause: &Clause, who: &Who) -> bool {
    let Some(found) = who.find(&clause.kind, &clause.attribute) else {
        return false;
    };
    let list = match found.as_array() {
        Some(list) => list.get(..MOST_LISTED).unwrap_or(list),
        None => std::slice::from_ref(&found),
    };
    // Reading a pattern takes longest, so each is read once.
    let answer = if clause.is == Test::Matches {
        let patterns = clause.values.iter().filter_map(text).filter_map(pattern);
        let patterns: Vec<_> = patterns.collect();
        let mut texts = list.iter().filter_map(text);
        texts.any(|text| patterns.iter().any(|pattern| pattern.is_match(text)))
    } else {
        let mut values = clause.values.iter();
        values.any(|value| list.iter().any(|found| compare(clause.is, found, value)))
    };
    answer != clause.not
}

fn compare(test: Test, found: &Value, value: &Value) -> bool {
    match test {
        Test::OneOf => {
            found == value
                || both(number, found, value, |one, other| {
                    one.total_cmp(&other).is_eq()
                })
        }
        Test::StartsWith | Test::EndsWith | Test::Contains => {
            both(text, found, value, |found, value| {
                compare_text(test, found, value)
            })
        }
        Test::Less => both(number, found, value, |found, value| found < value),
        Test::AtMost => both(number, found, value, |found, value| found <= value),
        Test::Greater => both(number, found, value, |found, value| found > value),
        Test::AtLeast => both(number, found, value, |found, value| found >= value),
        Test::Before => both(time, found, value, |found, value| found < value),
        Test::After => both(time, found, value, |found, value| found > value),
        Test::VersionIs => both(version, found, value, |found, value| found == value),
        Test::VersionBelow => both(version, found, value, |found, value| found < value),
        Test::VersionAbove => both(version, found, value, |found, value| found > value),
        Test::Matches | Test::InSegment => false,
    }
}

/// False where one of them is of another kind.
fn both<'a, T>(
    read: impl Fn(&'a Value) -> Option<T>,
    found: &'a Value,
    value: &'a Value,
    fits: impl Fn(T, T) -> bool,
) -> bool {
    let pair = read(found).zip(read(value));
    pair.is_some_and(|(found, value)| fits(found, value))
}

fn compare_text(test: Test, found: &str, value: &str) -> bool {
    match test {
        Test::StartsWith => found.starts_with(value),
        Test::EndsWith => found.ends_with(value),
        Test::Contains => found.contains(value),
        Test::OneOf
        | Test::Matches
        | Test::Less
        | Test::AtMost
        | Test::Greater
        | Test::AtLeast
        | Test::Before
        | Test::After
        | Test::VersionIs
        | Test::VersionBelow
        | Test::VersionAbove
        | Test::InSegment => false,
    }
}

fn pattern(text: &str) -> Option<regex_lite::Regex> {
    let mut builder = RegexBuilder::new(text);
    builder.size_limit(LARGEST_PATTERN).build().ok()
}

fn text(value: &Value) -> Option<&str> {
    value.as_str()
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64()
}

fn time(value: &Value) -> Option<Timestamp> {
    match value.as_str() {
        Some(text) => text.parse().ok(),
        None => Timestamp::from_millisecond(value.as_i64()?).ok(),
    }
}

fn version(value: &Value) -> Option<Version> {
    Version::read(value.as_str()?)
}

/// Whether this test could ever fit this value.
pub(super) fn can_compare(test: Test, value: &Value) -> bool {
    match test {
        Test::OneOf => value.is_string() || value.is_number() || value.is_boolean(),
        Test::StartsWith | Test::EndsWith | Test::Contains => {
            value.as_str().is_some_and(|text| !text.is_empty())
        }
        Test::InSegment => value.is_string(),
        Test::Matches => value.as_str().and_then(pattern).is_some(),
        Test::Less | Test::AtMost | Test::Greater | Test::AtLeast => value.is_number(),
        Test::Before | Test::After => time(value).is_some(),
        Test::VersionIs | Test::VersionBelow | Test::VersionAbove => version(value).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn who() -> Who {
        serde_json::from_value(json!({
            "visitor": {
                "key": "v-1", "country": "US", "visits": 7, "big": 7.0,
                "since": "2026-05-01T00:00:00Z", "app": "2.4.0-beta.1",
                "tags": ["prenatal", "vip"], "address": { "city": "Miami" },
                "nothing": null,
            },
            "device": { "key": "d-1", "os": "iOS" },
        }))
        .unwrap()
    }

    fn asks(attribute: &str, is: &str, value: &Value) -> bool {
        asks_of("visitor", attribute, is, value)
    }

    fn asks_of(kind: &str, attribute: &str, is: &str, value: &Value) -> bool {
        let clause =
            json!({ "kind": kind, "attribute": attribute, "is": is, "values": ["-", value] });
        fits(&serde_json::from_value(clause).unwrap(), &who())
    }

    #[test]
    fn each_test_compares_what_it_is_for() {
        for (attribute, is, value) in [
            ("country", "one_of", json!("US")),
            ("visits", "one_of", json!(7.0)),
            ("key", "one_of", json!("v-1")),
            ("anonymous", "one_of", json!(false)),
            ("tags", "one_of", json!("vip")),
            ("/address/city", "one_of", json!("Miami")),
            ("/country", "one_of", json!("US")),
            ("country", "starts_with", json!("U")),
            ("country", "ends_with", json!("S")),
            ("tags", "contains", json!("natal")),
            ("country", "matches", json!("^(US|CA)$")),
            ("visits", "less", json!(7.5)),
            ("visits", "at_most", json!(7)),
            ("visits", "greater", json!(6)),
            ("big", "at_least", json!(7)),
            ("since", "before", json!("2026-06-01T00:00:00Z")),
            ("since", "after", json!(1_600_000_000_000_i64)),
            ("app", "version_below", json!("2.4")),
            ("app", "version_above", json!("2.3.9")),
            ("app", "version_is", json!("2.4.0-beta.1")),
        ] {
            assert!(asks(attribute, is, &value), "{attribute} {is} {value}");
        }
        assert!(asks_of("device", "os", "one_of", &json!("iOS")));
    }

    #[test]
    fn what_is_of_another_kind_does_not_fit() {
        for (attribute, is, value) in [
            ("country", "one_of", json!("us")),
            ("visits", "one_of", json!("7")),
            ("visits", "starts_with", json!("7")),
            ("country", "less", json!(7)),
            ("country", "matches", json!("(")),
            ("country", "before", json!("2026-06-01T00:00:00Z")),
            ("country", "version_is", json!("1.0")),
        ] {
            assert!(!asks(attribute, is, &value), "{attribute} {is} {value}");
        }
    }

    #[test]
    fn someone_without_the_attribute_fits_neither_way() {
        for (kind, attribute) in [
            ("visitor", "city"),
            ("visitor", "nothing"),
            ("studio", "key"),
        ] {
            for not in [false, true] {
                let clause = json!({ "kind": kind, "attribute": attribute, "is": "one_of",
                    "values": ["Miami"], "not": not });
                assert!(!fits(&serde_json::from_value(clause).unwrap(), &who()));
            }
        }
        let not_there =
            json!({ "attribute": "country", "is": "one_of", "values": ["CA"], "not": true });
        assert!(fits(&serde_json::from_value(not_there).unwrap(), &who()));
    }
}
