//! Timed work of our own.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::jobs::{JobName, JobRepo, JobRow};

use super::SqlRepos;
use crate::columns::{at, chosen, number, word};

impl<S: Sql> JobRepo for SqlRepos<'_, S> {
    fn due(&self, now: Timestamp) -> Result<Vec<JobRow>, DbFault> {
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
        for name in JobName::ALL {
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

    fn went_well(&self, job: JobName, now: Timestamp, next: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, last_ok_at) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE
             SET next_at = ?2, last_ok_at = ?3, last_fault_json = NULL, faults_in_a_row = 0",
            &[word(&job)?, at(next), at(now)],
        )?;
        Ok(())
    }

    fn failed(&self, job: JobName, fault: &DbFault, next: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at, last_fault_json, faults_in_a_row)
             VALUES (?1, ?2, json_quote(?3), 1)
             ON CONFLICT DO UPDATE SET next_at = ?2, last_fault_json = json_quote(?3),
               faults_in_a_row = faults_in_a_row + 1",
            &[word(&job)?, at(next), fault.to_string().as_str().into()],
        )?;
        Ok(())
    }
}
