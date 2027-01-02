//! How the installation itself does, for whoever looks after it.

use jiff::Timestamp;
use openmind_core::watch::{Outgoing, Trouble};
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
    /// What of this has trouble, by its kind, and what matters most first. Empty when all goes out.
    pub unsent: Vec<UnsentHealth>,
    pub database_bytes: u64,
    pub database_percent: u64,
}

/// What of one kind did not go out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct UnsentHealth {
    pub what: Outgoing,
    /// Late, and still tried.
    pub waits: u64,
    /// Given up within a day, or in need of a person.
    pub given_up: u64,
    /// When the newest of those was last to go out.
    #[schemars(with = "Option<String>")]
    pub given_up_at: Option<Timestamp>,
}

/// One kind of timed work that is late or failed the last time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkHealth {
    /// Such as `back_up`.
    pub name: String,
    pub late_minutes: u64,
    pub faults_in_a_row: u32,
}
