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
