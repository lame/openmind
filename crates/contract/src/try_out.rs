//! What only a try-out studio answers.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// The newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryOutMails {
    pub items: Vec<TryOutMailInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryOutMailInfo {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub sent_at: Timestamp,
}

/// What someone answers their made-up bank.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankAnswer {
    /// The `client_secret` that the payment box got.
    pub secret: String,
    pub good: bool,
}

/// What someone typed into the card form of one of our own pages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardTyped {
    pub secret: String,
    pub card: MadeUpCard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MadeUpCard {
    Good,
    Empty,
    Careful,
    Late,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardTypedIn {
    pub now: TypedInNow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypedInNow {
    Taken,
    Declined,
    BankAsks,
}
