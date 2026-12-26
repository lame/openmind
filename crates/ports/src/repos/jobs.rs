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
    /// Ends the holds and offers that ran out, and gives the places to those who wait.
    MoveWaitlists,
    /// Settles who came, a day after the end.
    SettleVisits,
    /// Ends the passes whose last day is over.
    EndPasses,
}

impl JobName {
    pub const ALL: [Self; 5] = [
        Self::MakeSessions,
        Self::FinishSessions,
        Self::MoveWaitlists,
        Self::SettleVisits,
        Self::EndPasses,
    ];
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
    /// Not later than this.
    fn wake(&self, job: JobName, at: Timestamp) -> Result<(), DbFault>;
    /// When the next one is due. `None` if one of them never ran.
    fn next(&self) -> Result<Option<Timestamp>, DbFault>;
    /// Where it has come to, as JSON of its own.
    fn cursor(&self, job: JobName) -> Result<Option<String>, DbFault>;
    fn set_cursor(&self, job: JobName, cursor: &str, now: Timestamp) -> Result<(), DbFault>;
    fn failed(&self, job: JobName, fault: &DbFault, next: Timestamp) -> Result<(), DbFault>;
}
