//! Timed work of our own.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::jobs::{JobName, JobRepo, JobRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, number, time, word};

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

    fn wake(&self, job: JobName, by: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO jobs (job, next_at) VALUES (?1, ?2)
             ON CONFLICT DO UPDATE SET next_at = min(next_at, ?2)",
            &[word(&job)?, at(by)],
        )?;
        Ok(())
    }

    fn next(&self) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT job, next_at FROM jobs ORDER BY next_at",
            &[],
            |row| Ok((row.text("job")?, time(row, "next_at")?)),
        )?;
        for name in JobName::ALL {
            let is_there = found
                .iter()
                .any(|(job, _)| Ok(job.as_str().into()) == word(&name));
            if !is_there {
                return Ok(None);
            }
        }
        Ok(found.first().map(|(_, next)| *next))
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
