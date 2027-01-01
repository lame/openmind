//! Timed work of our own.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::telemetry::Plain;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::jobs::{JobName, JobRepo, JobRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, number, time, word};

/// 1 January 2200. After a restore a job of this time stands still, whoever wakes it, until a person
/// lets it go on.
pub(crate) const STANDS_STILL: i64 = 7_258_118_400_000;

impl<S: Sql> JobRepo for SqlRepos<'_, S> {
    fn due(&self, among: &[JobName], now: Timestamp) -> Result<Vec<JobRow>, DbFault> {
        let waiting = self.0.rows(
            "SELECT job FROM jobs WHERE next_at > ?",
            &[at(now)],
            |row| row.text("job"),
        )?;
        let faults = self
            .0
            .rows("SELECT job, faults_in_a_row FROM jobs", &[], |row| {
                Ok(JobRow {
                    name: chosen(row, "job")?,
                    faults_in_a_row: number(row, "faults_in_a_row")?,
                })
            })?;
        let mut due = Vec::new();
        for &name in among {
            let known = faults.iter().find(|row| row.name == name);
            let row = known.copied().unwrap_or(JobRow {
                name,
                faults_in_a_row: 0,
            });
            let is_waiting = waiting
                .iter()
                .any(|job| Ok(job.as_str().into()) == word(&name));
            if !is_waiting {
                due.push(row);
            }
        }
        Ok(due)
    }

    // While it runs, both times are the same, unless someone asked for another run meanwhile.
    fn went_well(&self, job: JobName, now: Timestamp, next: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, last_ok_at) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE
             SET next_at = CASE WHEN next_at <> running_until THEN next_at ELSE ?2 END,
               last_ok_at = ?3, last_fault_json = NULL, faults_in_a_row = 0,
               running_until = NULL
             WHERE next_at < ?4",
            &[word(&job)?, at(next), at(now), STANDS_STILL.into()],
        )?;
        Ok(())
    }

    fn wake(&self, job: JobName, by: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at) VALUES (?1, ?2)
             ON CONFLICT DO UPDATE SET next_at = min(next_at, ?2) WHERE next_at < ?3",
            &[word(&job)?, at(by), STANDS_STILL.into()],
        )?;
        Ok(())
    }

    fn next(&self, among: &[JobName]) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows("SELECT job, next_at FROM jobs", &[], |row| {
            Ok((chosen(row, "job")?, time(row, "next_at")?))
        })?;
        let found: BTreeMap<JobName, Timestamp> = found.into_iter().collect();
        let times: Option<Vec<_>> = among.iter().map(|job| found.get(job).copied()).collect();
        Ok(times.and_then(|times| times.into_iter().min()))
    }

    fn cursor(&self, job: JobName) -> Result<Option<String>, DbFault> {
        let found = self.0.rows(
            "SELECT cursor_json FROM jobs WHERE job = ?",
            &[word(&job)?],
            |row| row.maybe_text("cursor_json"),
        )?;
        Ok(first(found).flatten())
    }

    fn set_cursor(&self, job: JobName, cursor: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, cursor_json) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET cursor_json = ?3",
            &[word(&job)?, at(now), cursor.into()],
        )?;
        Ok(())
    }

    fn failed(&self, job: JobName, fault: &dyn Plain, next: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, last_fault_json, faults_in_a_row)
             VALUES (?1, ?2, json_quote(?3), 1)
             ON CONFLICT DO UPDATE SET next_at = ?2, last_fault_json = json_quote(?3),
               faults_in_a_row = faults_in_a_row + (running_until IS NULL), running_until = NULL
             WHERE next_at < ?4",
            &[
                word(&job)?,
                at(next),
                fault.to_string().as_str().into(),
                STANDS_STILL.into(),
            ],
        )?;
        Ok(())
    }

    fn begin(&self, job: JobName, next: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, running_until, last_fault_json, faults_in_a_row)
             VALUES (?1, ?2, ?2, '\"it was cut short\"', 1)
             ON CONFLICT DO UPDATE SET next_at = excluded.next_at,
               running_until = excluded.running_until, last_fault_json = excluded.last_fault_json,
               faults_in_a_row = faults_in_a_row + 1",
            &[word(&job)?, at(next)],
        )?;
        Ok(())
    }

    fn hurry(&self, job: JobName, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at) VALUES (?1, ?2)
             ON CONFLICT DO UPDATE SET next_at = ?2 WHERE next_at < ?3",
            &[word(&job)?, at(now), STANDS_STILL.into()],
        )?;
        Ok(())
    }

    fn is_failing(&self, job: JobName) -> Result<bool, DbFault> {
        let failing = "SELECT job FROM jobs WHERE job = ?
             AND (faults_in_a_row > 1 OR (faults_in_a_row = 1 AND running_until IS NULL))";
        let found = self
            .0
            .rows(failing, &[word(&job)?], |row| row.text("job"))?;
        Ok(!found.is_empty())
    }

    fn failed_tries(&self, job: JobName) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT faults_in_a_row - (running_until IS NOT NULL) AS n FROM jobs WHERE job = ?",
            &[word(&job)?],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or_default())
    }
}
