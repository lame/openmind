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
