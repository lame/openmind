//! Long forms that are filled in step by step. What was typed is kept after each step, for the person
//! who typed it, until they finish or throw it away.

use std::collections::BTreeMap;

use jiff::SignedDuration;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A form that is long enough to have steps.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Procedure {
    /// Something to sell.
    Product,
    /// A way to book a private session.
    PrivateSession,
    Course,
    Webinar,
    FlagTest,
}

/// What stands in the fields, by their names. A field may have several values, or none.
pub type Answers = BTreeMap<String, Vec<String>>;

/// Nobody goes on with a form after this long, and what it says is no longer true.
pub const KEPT_FOR: SignedDuration = SignedDuration::from_hours(24 * 60);

pub const MOST_FIELDS: usize = 300;
/// Of all fields together, in bytes. The longest text of a form is far shorter.
pub const MOST_BYTES: usize = 60_000;

/// Whether the answers are no larger than a form can be.
pub fn fits(answers: &Answers) -> bool {
    let size = |(name, values): (&String, &Vec<String>)| {
        let texts = values.iter().map(String::len);
        texts.fold(name.len(), usize::saturating_add)
    };
    let fields: usize = answers.values().map(|values| values.len().max(1)).sum();
    fields <= MOST_FIELDS && answers.iter().map(size).sum::<usize>() <= MOST_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, values: Vec<String>) -> Answers {
        BTreeMap::from([(name.to_owned(), values)])
    }

    #[test]
    fn a_form_has_an_end() {
        assert!(fits(&Answers::new()));
        assert!(fits(&one("name", vec!["Ten visits".into()])));
        assert!(fits(&one("days", vec![String::new(); MOST_FIELDS])));
        assert!(!fits(&one("days", vec![String::new(); MOST_FIELDS + 1])));
        assert!(!fits(&one("summary", vec!["a".repeat(MOST_BYTES)])));
    }
}
