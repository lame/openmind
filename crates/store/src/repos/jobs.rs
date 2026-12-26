//! Timed work of our own.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::jobs::{JobName, JobRepo, JobRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_time, number, word};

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
               running_until = NULL",
            &[word(&job)?, at(next), at(now)],
        )?;
        Ok(())
    }

    fn failed(&self, job: JobName, fault: &str, next: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, last_fault_json, faults_in_a_row)
             VALUES (?1, ?2, json_quote(?3), 1)
             ON CONFLICT DO UPDATE SET next_at = ?2, last_fault_json = json_quote(?3),
               faults_in_a_row = faults_in_a_row + (running_until IS NULL), running_until = NULL",
            &[word(&job)?, at(next), fault.into()],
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
             ON CONFLICT DO UPDATE SET next_at = ?2",
            &[word(&job)?, at(now)],
        )?;
        Ok(())
    }

    fn next_due(&self) -> Result<Option<Timestamp>, DbFault> {
        let next = "SELECT min(next_at) AS next_at FROM jobs";
        let found = self.0.rows(next, &[], |row| maybe_time(row, "next_at"))?;
        Ok(first(found).flatten())
    }

    fn is_failing(&self, job: JobName) -> Result<bool, DbFault> {
        let failing = "SELECT job FROM jobs WHERE job = ?
             AND (faults_in_a_row > 1 OR (faults_in_a_row = 1 AND running_until IS NULL))";
        let found = self
            .0
            .rows(failing, &[word(&job)?], |row| row.text("job"))?;
        Ok(!found.is_empty())
    }
}
