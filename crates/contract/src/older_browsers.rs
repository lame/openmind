//! Browsers whose connection a quantum computer could open later.

use openmind_core::connection::{BrowserOf, OlderClients};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Counts this browser, once a day. We see ourselves what connection it has and who signed in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteBrowser {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetOlderClients {
    pub clients: OlderClients,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BrowserUse {
    /// What happens to clients whose browser has an older connection. Staff are always refused.
    pub clients: OlderClients,
    /// The newest day first. A day without any browser is missing.
    pub items: Vec<BrowserDay>,
}

/// The browsers of one kind of people on one day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BrowserDay {
    /// By the clock of the company, such as `2027-01-05`.
    pub on: String,
    pub of: BrowserOf,
    /// What they sent stays closed to a quantum computer too.
    pub post_quantum: u32,
    pub older: u32,
    /// Cloudflare did not say what connection these had.
    pub unknown: u32,
}
