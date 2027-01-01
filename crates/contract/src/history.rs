//! What happened with a client.

use jiff::Timestamp;
use openmind_core::history::HistoryKind;
use openmind_core::id::{Id, Person, Service};
use openmind_core::looks::As;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What happened with a client: changes, bookings, purchases, and the emails that were sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetClientHistory {
    pub person_id: Id<Person>,
    /// What the answer before gave as `next`.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub before: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientHistory {
    /// The newest first.
    pub items: Vec<HistoryLine>,
    /// Missing after the last ones.
    #[schemars(with = "Option<String>")]
    pub next: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HistoryLine {
    #[schemars(with = "String")]
    pub at: Timestamp,
    pub what: HistoryKind,
    /// Who did it. Missing when Openmind did it by itself.
    pub by: Option<String>,
    /// A program did it, for that person.
    pub by_program: bool,
    /// The session it is about.
    pub session: Option<HistorySession>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HistorySession {
    pub service_id: Id<Service>,
    #[schemars(with = "String")]
    pub starts_at: Timestamp,
    pub time_zone: String,
}
