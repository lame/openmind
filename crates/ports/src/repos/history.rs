//! What happened with a client.

use jiff::Timestamp;
use openmind_core::history::HistoryKind;
use openmind_core::id::{Id, Person, Service};
use openmind_core::zone::Zone;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryRow {
    pub at: Timestamp,
    pub what: HistoryKind,
    /// The name of whoever did it.
    pub by: Option<String>,
    pub by_program: bool,
    pub session: Option<SessionThen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionThen {
    pub service: Id<Service>,
    pub starts_at: Timestamp,
    pub zone: Zone,
}

pub trait HistoryRepo {
    /// What happened before that, the newest first. All of one moment stands together, so there can
    /// be a few more than `most`.
    fn history(
        &self,
        person: &Id<Person>,
        before: Timestamp,
        most: u32,
    ) -> Result<Vec<HistoryRow>, DbFault>;
}
