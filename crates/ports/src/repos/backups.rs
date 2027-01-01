//! What we know of each backup. The backups themselves are elsewhere.

use jiff::Timestamp;
use openmind_contract::upkeep::{BackupState, TrialState};
use openmind_core::backup::Manifest;
use openmind_core::id::{Backup, Id};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupRow {
    pub id: Id<Backup>,
    pub state: BackupState,
    pub size_bytes: u64,
    /// Once it is checked.
    pub manifest: Option<Manifest>,
    pub trial: Option<TrialState>,
    pub tried_at: Option<Timestamp>,
    pub started_at: Timestamp,
}

impl BackupRow {
    /// A good one of what was there when it was made. One that was made from the ledger to show an
    /// earlier moment says nothing about today.
    pub fn is_of_its_day(&self) -> bool {
        self.is_good() && !self.says_rebuilt()
    }

    fn is_good(&self) -> bool {
        self.state == BackupState::Checked
    }

    fn says_rebuilt(&self) -> bool {
        self.manifest.as_ref().is_some_and(|it| it.is_rebuilt)
    }
}

pub trait BackupRepo {
    fn start(&self, id: &Id<Backup>, schema_version: u32, at: Timestamp) -> Result<(), DbFault>;
    fn set_state(&self, id: &Id<Backup>, state: BackupState) -> Result<(), DbFault>;
    /// It is complete, and may be relied on.
    fn checked(&self, manifest: &Manifest, size_bytes: u64) -> Result<(), DbFault>;
    fn set_trial(
        &self,
        id: &Id<Backup>,
        trial: Option<TrialState>,
        tried_at: Option<Timestamp>,
    ) -> Result<(), DbFault>;
    /// The newest first.
    fn backups(&self) -> Result<Vec<BackupRow>, DbFault>;
    /// Whether another one has to come back before this one. After a restore, today knows nothing of
    /// what was paid back for things that are newer than that copy, and a backup from in between would
    /// allow it once more. The newest one from before that restore knows.
    fn is_too_early(&self, id: &Id<Backup>) -> Result<bool, DbFault>;
    /// How many rows each table has now.
    fn rows_now(&self) -> Result<Vec<(String, u64)>, DbFault>;
}
