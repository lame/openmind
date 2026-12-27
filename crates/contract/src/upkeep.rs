//! What keeps the company's data safe.

use jiff::Timestamp;
use openmind_core::id::{Backup, Id};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BackupState {
    Copying,
    /// It was read back, and nothing was missing.
    Checked,
    Failed,
    /// Removed, because it was too old.
    Expired,
}

/// A restore in an empty database of its own. The company's own data stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrialState {
    /// It is on its way.
    Asked,
    /// What came out is what went in.
    Equal,
    Different,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Backups {
    /// The newest first.
    pub items: Vec<BackupInfo>,
    /// The last try failed. The next one comes by itself.
    pub is_failing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupInfo {
    pub backup_id: Id<Backup>,
    pub state: BackupState,
    #[schemars(with = "String")]
    pub made_at: Timestamp,
    pub size_bytes: u64,
    pub trial: Option<TrialState>,
    #[schemars(with = "Option<String>")]
    pub tried_at: Option<Timestamp>,
}

/// Makes a backup now, and not only tonight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeBackup {}

/// Restores a backup in an empty database of its own, to see that it works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TryBackup {
    pub backup_id: Id<Backup>,
}

/// What a restore would bring back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupComparison {
    pub tables: Vec<TableThenAndNow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TableThenAndNow {
    /// Such as `people`.
    pub table: String,
    pub rows_then: u64,
    pub rows_now: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseState {
    Ready,
    Refused,
}

/// How a database's backups stand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupFacts {
    #[schemars(with = "Option<String>")]
    pub newest_good_at: Option<Timestamp>,
    pub newest_good_id: Option<Id<Backup>>,
    /// The last backup or trial failed. The next one comes by itself.
    pub is_failing: bool,
    /// A backup is being copied now.
    pub is_running: bool,
}

/// Which keys the instance has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Keys {
    pub has_root_key: bool,
    pub has_set_up_code: bool,
}

/// What the installer sees of an instance, also when its last upgrade failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct InstanceState {
    /// The plain variable `RELEASE`, where it is set.
    pub release: Option<String>,
    pub database: DatabaseState,
    /// Why the database was refused, in the words of the migration fault.
    pub fault: Option<String>,
    /// The steps the database has seen. `None` if it was refused.
    pub steps_here: Option<u32>,
    /// The steps this release knows.
    pub steps_known: u32,
    pub is_set_up: bool,
    #[serde(flatten)]
    pub keys: Keys,
    pub has_bucket: bool,
    /// An address to send from is set, live values included when they can be read.
    pub sends_email: bool,
    /// `None` if the database was refused.
    pub backup: Option<BackupFacts>,
}

/// The moment a backup asked for by the installer is due.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupAsked {
    #[schemars(with = "String")]
    pub asked_at: Timestamp,
}
