//! Emails that send themselves.

use openmind_core::locale::Locale;
use openmind_core::looks::WebAddress;
use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::auto_email::{AutoOffer, Occasion};
use openmind_core::id::{Id, MediaItem, Person, Product, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Lines, Typed, or_blank};

/// The words in one language. `{name}` stands for the first name of whoever gets it. In an email
/// about a pass, `{left}` stands for what is left on it, such as "3 visits", and `{last_day}` for its
/// last day. The button, the studio's name and address and the way to stop these emails are added
/// at the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoLetter {
    pub subject: Line<1, 150>,
    pub text: Lines<1, 10_000>,
    /// What stands before the link, such as "Book a class".
    pub button: Line<1, 60>,
    /// What its reader can answer with one tap, such as "I have been busy". Only for an email after a
    /// first visit or after a while, with as many in each language, in the same order.
    #[serde(default)]
    #[schemars(length(max = 8))]
    pub answers: Vec<Line<1, 80>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AutoEmails {
    /// Each kind for each studio where the caller does marketing, also those that were never changed.
    pub items: Vec<AutoEmailInfo>,
    /// Whether this instance has an email service that takes marketing. Without one, none can be
    /// turned on.
    pub can_send: bool,
    /// What each studio can give away with an email after a long time.
    pub gifts: Vec<AutoGift>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AutoGift {
    pub studio_id: Id<Studio>,
    pub product_id: Id<Product>,
    /// By language.
    pub name: BTreeMap<String, String>,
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
    /// The first stands above the words, the others below, in every language.
    pub pictures: Vec<Id<MediaItem>>,
    /// What its reader can take on the page behind it.
    pub offer: Option<AutoOffer>,
    /// In the last 30 days.
    pub sent: u32,
    /// How many took what it offers, in the last 90 days.
    pub taken: u32,
    /// In the last 90 days, the most frequent first.
    pub answered: Vec<AnswerCount>,
    /// 0 for one that was never changed.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CountAutoEmail {
    pub studio_id: Id<Studio>,
    pub occasion: Occasion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AnswerCount {
    pub answer: String,
    pub count: u32,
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
    #[serde(default, deserialize_with = "or_blank")]
    pub link: Option<Typed<WebAddress>>,
    pub letters: BTreeMap<String, AutoLetter>,
    /// The first stands above the words, the others below, in every language. Send those it has as
    /// well: leaving them out takes them away.
    #[serde(default)]
    #[schemars(length(max = 5))]
    pub pictures: Vec<Id<MediaItem>>,
    /// A free class only for an email after a long time, and needed there. More days only for one
    /// about a pass.
    #[serde(default)]
    pub offer: Option<AutoOffer>,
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

/// Sends a copy of an email that sends itself, as it is now, to the address of whoever asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestAutoEmail {
    pub studio_id: Id<Studio>,
    pub occasion: Occasion,
    /// One of those the email is written in, such as `en` or `es-US`.
    pub language: Typed<Locale>,
}

/// The page behind one email. It opens without signing in, so it has no name on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LookAtLetter {
    /// From the link in the email.
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LetterPage {
    pub studio_name: String,
    pub occasion: Occasion,
    /// In which language the studio writes to them now.
    pub language: String,
    /// And in which it could.
    pub languages: Vec<String>,
    /// To choose from. Empty when it asks nothing, or not any more.
    pub answers: Vec<String>,
    /// The language of those answers, if they were not written in the reader's.
    pub answers_in: String,
    pub is_answered: bool,
    pub offer: Option<LetterOffer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LetterOffer {
    pub gives: LetterGives,
    pub is_taken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LetterGives {
    FreeClass {
        /// What it is called, by language.
        name: BTreeMap<String, String>,
        /// The last day to take it.
        #[schemars(with = "String")]
        until: Date,
    },
    MoreDays {
        days: u16,
        /// The last day of the pass now, with those days if they were taken.
        #[schemars(with = "String")]
        ends_on: Date,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnswerLetter {
    pub token: String,
    /// One of those the page shows, word for word.
    pub answer: String,
    /// Whatever they want to add.
    #[serde(default)]
    pub note: Lines<0, 1_000>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeOffer {
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetLetterLanguage {
    pub token: String,
    /// One of those the page shows.
    pub language: Typed<Locale>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAnswers {
    pub person_id: Id<Person>,
}

/// What a client answered to emails, the latest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Answers {
    pub items: Vec<AnswerInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AnswerInfo {
    pub occasion: Occasion,
    /// In the language of the company.
    pub answer: String,
    pub note: Option<String>,
    #[schemars(with = "String")]
    pub at: Timestamp,
}
