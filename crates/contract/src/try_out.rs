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
