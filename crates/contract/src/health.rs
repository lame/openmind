//! How the installation itself does, for whoever looks after it.

use jiff::Timestamp;
use openmind_core::watch::Trouble;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Health {
    /// What needs a person. Empty when all is well.
    pub troubles: Vec<Trouble>,
    /// When the newest good backup was made.
    #[schemars(with = "Option<String>")]
    pub backup_at: Option<Timestamp>,
    /// When something last arrived at the ledger with another company. `None` also if there is none.
    #[schemars(with = "Option<String>")]
    pub ledger_at: Option<Timestamp>,
    /// Timed work that is not well, by the names in the logs.
    pub work: Vec<WorkHealth>,
    /// Messages, payments and changes at other services that are due and not done.
    pub sending_waits: u64,
    /// How long the oldest of them has been due.
    pub sending_late_minutes: u64,
    /// Given up within a day, or in need of a person.
    pub sending_failed: u64,
    pub database_bytes: u64,
    pub database_percent: u64,
}

/// One kind of timed work that is late or failed the last time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkHealth {
    /// Such as `back_up`.
    pub name: String,
    pub late_minutes: u64,
    pub faults_in_a_row: u32,
}
