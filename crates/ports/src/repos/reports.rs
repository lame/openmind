//! What reports count. Nothing of it is stored: it is counted from the bookings when someone asks.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use openmind_core::id::{Id, Person, Service, Studio};
use openmind_core::report::{AttendanceCounts, Days, FirstVisitCounts, PeopleBehind};

use super::people::PersonName;
use crate::database::DbFault;

/// Which visits. A session counts once it is over.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub studios: &'a [Id<Studio>],
    pub days: Days,
    pub now: Timestamp,
    /// The day it is, for those who can still come back.
    pub today: Date,
    /// How far its clock is ahead of UTC now, in milliseconds.
    pub ahead_ms: i64,
}

/// Sessions of one kind, by one instructor, at the same time of the week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttendanceRow {
    pub service: Id<Service>,
    pub instructor: Option<Id<Person>>,
    /// The first day of the month.
    pub month: Date,
    /// From Monday, 0, to Sunday, 6.
    pub weekday: u8,
    pub time: Time,
    pub counts: AttendanceCounts,
}

/// New clients by what they came to first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstVisitRow {
    /// `None` for a visit that was brought over from another system.
    pub service: Option<Id<Service>>,
    pub instructor: Option<Id<Person>>,
    pub counts: FirstVisitCounts,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Members {
    pub joined: u32,
    pub left: u32,
    /// On the last day.
    pub at_end: u32,
}

/// Visits from before the studio moved here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub visits: u32,
    pub no_shows: u32,
    pub late_cancels: u32,
}

/// Which people of a report.
#[derive(Clone, Copy, Debug)]
pub struct Behind<'a> {
    pub number: PeopleBehind,
    /// Only for visits and new clients.
    pub service: Option<&'a Id<Service>>,
    pub instructor: Option<&'a Id<Person>>,
    /// The last one of the page before.
    pub after: Option<(Date, &'a Id<Person>)>,
    pub most: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BehindRow {
    pub person: Id<Person>,
    pub name: PersonName,
    pub times: u32,
    /// The last time, or the day it happened.
    pub on_day: Date,
}

pub trait ReportRepo {
    fn attendance(&self, asked: Asked<'_>) -> Result<Vec<AttendanceRow>, DbFault>;
    fn brought(&self, asked: Asked<'_>) -> Result<Brought, DbFault>;
    fn first_visits(&self, asked: Asked<'_>) -> Result<Vec<FirstVisitRow>, DbFault>;
    fn members(&self, asked: Asked<'_>) -> Result<Members, DbFault>;
    /// Clients whose last pass was over in these days, with nothing that lasted longer.
    fn without_a_pass(&self, asked: Asked<'_>) -> Result<u32, DbFault>;
    /// The latest day first.
    fn people(&self, asked: Asked<'_>, behind: Behind<'_>) -> Result<Vec<BehindRow>, DbFault>;
}
