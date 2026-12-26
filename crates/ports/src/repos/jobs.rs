//! Timed work of our own.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobName {
    /// Makes the sessions of each series far enough ahead.
    MakeSessions,
    /// Marks the sessions that are over.
    FinishSessions,
}

impl JobName {
    pub const ALL: [Self; 2] = [Self::MakeSessions, Self::FinishSessions];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobRow {
    pub name: JobName,
    pub faults_in_a_row: u32,
}

pub trait JobRepo {
    /// Those whose time has come. One that never ran is due at once.
    fn due(&self, now: Timestamp) -> Result<Vec<JobRow>, DbFault>;
    fn went_well(&self, job: JobName, now: Timestamp, next: Timestamp) -> Result<(), DbFault>;
    fn failed(&self, job: JobName, fault: &DbFault, next: Timestamp) -> Result<(), DbFault>;
}
