//! Emails that send themselves.

use std::collections::BTreeMap;

use openmind_core::auto_email::Occasion;
use openmind_core::id::{Id, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The words in one language. `{name}` stands for the first name of whoever gets it. In an email
/// about a pass, `{left}` stands for what is left on it, such as "3 visits", and `{last_day}` for its
/// last day. The button, the studio's name and address and the way to stop these emails are added
/// at the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoLetter {
    #[schemars(length(min = 1, max = 150))]
    pub subject: String,
    #[schemars(length(min = 1, max = 10_000))]
    pub text: String,
    /// What stands before the link, such as "Book a class".
    #[schemars(length(min = 1, max = 60))]
    pub button: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AutoEmails {
    /// Each kind for each studio where the caller does marketing, also those that were never changed.
    pub items: Vec<AutoEmailInfo>,
    /// Whether this instance has an email service that takes marketing. Without one, none can be
    /// turned on.
    pub can_send: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AutoEmailInfo {
    pub studio_id: Id<Studio>,
    pub occasion: Occasion,
    pub is_on: bool,
    /// Whether it goes only to people who agreed to news and offers. The others go to everyone who
    /// has not said no.
    pub needs_a_yes: bool,
    /// Days after a first or last visit, days before a pass ends, or visits in the last 60 days.
    pub number: u16,
    pub least: u16,
    pub most: u16,
    /// Where the button leads. Only for a review. The others lead into this app.
    pub link: Option<String>,
    /// By language, such as `en` or `es-US`.
    pub letters: BTreeMap<String, AutoLetter>,
    /// In the last 30 days.
    pub sent: u32,
    /// 0 for one that was never changed.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CountAutoEmail {
    pub studio_id: Id<Studio>,
    pub occasion: Occasion,
}

/// About how many would have got it in the last 30 days, with its number as saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AutoEmailReach {
    /// Whom it is about.
    pub people: u32,
    /// Of them, those who let the studio write to them and have an address that works.
    pub emails: u32,
}

/// Changes the words and the number. One that is on is off after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeAutoEmail {
    pub studio_id: Id<Studio>,
    pub occasion: Occasion,
    pub number: u16,
    /// Only for a review, and needed there.
    #[serde(default)]
    pub link: Option<String>,
    pub letters: BTreeMap<String, AutoLetter>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TurnAutoEmail {
    pub studio_id: Id<Studio>,
    pub occasion: Occasion,
    pub is_on: bool,
    pub version: u32,
}
