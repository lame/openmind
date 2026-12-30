//! What the installer sees and asks of an instance: the facts that need only the database, and a
//! backup before an upgrade.

use jiff::Timestamp;
use openmind_contract::upkeep::{BackupFacts, BackupState};
use openmind_ports::database::DbFault;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Store};

/// What the database says about the instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub is_set_up: bool,
    pub backup: BackupFacts,
}

/// Reads the facts that need only the database.
pub fn facts(store: &dyn Store) -> Result<Facts, DbFault> {
    let mut is_set_up = false;
    let mut rows = Vec::new();
    let mut is_failing = false;
    let mut failed_tries = 0;
    store.look(&mut |repos| {
        is_set_up = repos.company().get()?.is_some();
        rows = repos.backups().backups()?;
        let jobs = repos.jobs();
        is_failing = jobs.is_failing(JobName::BackUp)? || jobs.is_failing(JobName::TryBackup)?;
        failed_tries = jobs.failed_tries(JobName::BackUp)?;
        Ok(())
    })?;
    let newest = rows.iter().find(|row| row.state == BackupState::Checked);
    let is_running = rows.iter().any(|row| row.state == BackupState::Copying);
    Ok(Facts {
        is_set_up,
        backup: BackupFacts {
            newest_good_at: newest.map(|row| row.started_at),
            newest_good_id: newest.map(|row| row.id.clone()),
            is_failing,
            is_running,
            failed_tries,
        },
    })
}

/// Hurries the backup job, as the make-backup action does.
pub fn ask_for_backup(store: &dyn Store, now: Timestamp) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        repos.jobs().hurry(JobName::BackUp, now)?;
        Ok(Ending::Keep)
    })
}
