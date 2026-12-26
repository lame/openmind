//! Courses that people join as a whole, and who joined them.

use jiff::Timestamp;
use openmind_core::course::RunState;
use openmind_core::id::{
    CourseEnrolment, CourseRun, Id, Order, OrderLine, Pass, Person, Service, Studio,
};

use super::Saved;
use super::people::PersonName;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRow {
    pub id: Id<CourseRun>,
    pub service: Id<Service>,
    pub studio: Id<Studio>,
    pub capacity: u32,
    pub join_until: Timestamp,
    /// Whether a single session can be booked as well.
    pub drop_in: bool,
    pub state: RunState,
    pub version: u32,
}

/// Someone who joins with a line of an order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrolmentRow {
    pub id: Id<CourseEnrolment>,
    pub run: Id<CourseRun>,
    pub person: Id<Person>,
    pub line: Id<OrderLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinedRow {
    pub person: Id<Person>,
    pub name: PersonName,
    pub has_left: bool,
    pub order: Option<Id<Order>>,
    pub pass: Option<Id<Pass>>,
}

pub trait CourseRepo {
    fn run(&self, id: &Id<CourseRun>) -> Result<Option<RunRow>, DbFault>;
    /// The newest first.
    fn runs_of(&self, studio: &Id<Studio>, most: u32) -> Result<Vec<RunRow>, DbFault>;
    fn open_runs(&self, studio: &Id<Studio>) -> Result<Vec<RunRow>, DbFault>;
    fn add_run(&self, run: &RunRow) -> Result<(), DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it.
    fn change_run(&self, run: &RunRow) -> Result<Saved, DbFault>;
    /// Open runs whose last session is over.
    fn finish_runs(&self, now: Timestamp) -> Result<(), DbFault>;

    /// How many have joined and not left.
    fn enrolled(&self, run: &Id<CourseRun>) -> Result<u32, DbFault>;
    fn is_enrolled(&self, run: &Id<CourseRun>, person: &Id<Person>) -> Result<bool, DbFault>;
    /// By family name, also those who left.
    fn joined(&self, run: &Id<CourseRun>) -> Result<Vec<JoinedRow>, DbFault>;
    /// Fails if they are in it already.
    fn enrol(&self, new: &EnrolmentRow, now: Timestamp) -> Result<(), DbFault>;
    /// `false` if they were not in it.
    fn end_enrolment(&self, run: &Id<CourseRun>, person: &Id<Person>) -> Result<bool, DbFault>;
}
