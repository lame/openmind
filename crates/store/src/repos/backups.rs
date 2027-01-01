//! What we know of each backup.

use jiff::Timestamp;
use openmind_contract::upkeep::{BackupState, TrialState};
use openmind_core::backup::Manifest;
use openmind_core::id::{Backup, Id};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::backups::{BackupRepo, BackupRow};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, json, maybe_at, maybe_time, number, parsed, time, word};

fn read(row: &dyn Row) -> Result<BackupRow, DbFault> {
    let manifest = row.maybe_text("manifest_json")?;
    let trial = row.maybe_text("trial")?;
    Ok(BackupRow {
        id: parsed(row, "backup_id")?,
        state: chosen(row, "state")?,
        size_bytes: number(row, "size_bytes")?,
        manifest: manifest.map(|_| json(row, "manifest_json")).transpose()?,
        trial: trial.map(|_| chosen(row, "trial")).transpose()?,
        tried_at: maybe_time(row, "tried_at")?,
        started_at: time(row, "started_at")?,
    })
}

impl<S: Sql> BackupRepo for SqlRepos<'_, S> {
    fn start(&self, id: &Id<Backup>, schema_version: u32, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO backups (backup_id, schema_version, state, started_at)
             VALUES (?, ?, 'copying', ?)",
            &[
                id.as_str().into(),
                i64::from(schema_version).into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn set_state(&self, id: &Id<Backup>, state: BackupState) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE backups SET state = ? WHERE backup_id = ?",
            &[word(&state)?, id.as_str().into()],
        )?;
        Ok(())
    }

    fn checked(&self, manifest: &Manifest, size_bytes: u64) -> Result<(), DbFault> {
        let size = i64::try_from(size_bytes).map_err(|_| DbFault::TooLarge)?;
        self.0.run(
            "UPDATE backups SET state = 'checked', manifest_json = ?, size_bytes = ?
             WHERE backup_id = ?",
            &[
                as_json(manifest)?,
                size.into(),
                manifest.backup_id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn set_trial(
        &self,
        id: &Id<Backup>,
        trial: Option<TrialState>,
        tried_at: Option<Timestamp>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE backups SET trial = ?, tried_at = ? WHERE backup_id = ?",
            &[
                trial.map(|trial| word(&trial)).transpose()?.into(),
                maybe_at(tried_at),
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn backups(&self) -> Result<Vec<BackupRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM backups ORDER BY started_at DESC, backup_id DESC",
            &[],
            read,
        )
    }

    fn is_too_early(&self, id: &Id<Backup>) -> Result<bool, DbFault> {
        // The names of backups are in the order of their time.
        let found = self.0.rows(
            "SELECT 1 AS n FROM restores WHERE ?1 > backup_id AND ?1 < newest_id LIMIT 1",
            &[id.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn rows_now(&self) -> Result<Vec<(String, u64)>, DbFault> {
        let tables = self.0.tables()?;
        let tables = tables.iter();
        tables
            .map(|table| Ok((table.name().to_owned(), self.0.count(table)?)))
            .collect()
    }
}
