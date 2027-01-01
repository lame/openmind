//! What does not work at the moment, because another service is down.

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
    /// Paying by card, refunds to a card and saving one.
    Cards,
    /// Emails that people wait for, such as a code to sign in with.
    Emails,
    Texts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Outage {
    pub what: Stopped,
    #[schemars(with = "String")]
    pub since: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Outages {
    /// Empty when all is well.
    pub items: Vec<Outage>,
}
