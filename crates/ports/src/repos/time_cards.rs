//! Time cards: weeks, their lines, and what a studio expects.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::time_card::{EarlierWeek, PayLine, TimeLinePlan, WaitingWeek};
use openmind_core::id::{Id, Person, Studio, TimeLine};
use openmind_core::time_card::{HourLimits, PayPeriod, WeekState};

use super::Saved;
use crate::database::DbFault;

/// Whose week it is, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekKey {
    pub studio: Id<Studio>,
    pub person: Id<Person>,
    pub monday: Date,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekRow {
    pub key: WeekKey,
    pub state: WeekState,
    pub reason: Option<String>,
    pub returned_because: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub decided_by: Option<Id<Person>>,
    pub decided_at: Option<Timestamp>,
    /// 0 for one that is not written yet.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineRow {
    pub id: Id<TimeLine>,
    pub studio: Id<Studio>,
    pub person: Id<Person>,
    pub plan: TimeLinePlan,
    /// The title of its task.
    pub task: Option<String>,
    pub written_by: Id<Person>,
    pub is_removed: bool,
}

/// How many minutes someone wrote down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub person: Id<Person>,
    pub minutes: u32,
}

pub trait TimeCardRepo {
    fn week(&self, week: &WeekKey) -> Result<Option<WeekRow>, DbFault>;
    fn weeks(&self, studio: &Id<Studio>, monday: Date) -> Result<Vec<WeekRow>, DbFault>;
    /// Those of one person before this Monday, the newest first, at most a year of them.
    fn weeks_before(&self, week: &WeekKey) -> Result<Vec<EarlierWeek>, DbFault>;
    /// Those that were sent and not answered, the oldest first.
    fn waiting(&self, studio: &Id<Studio>) -> Result<Vec<WaitingWeek>, DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it.
    fn set_week(&self, week: &WeekRow) -> Result<Saved, DbFault>;

    /// Also one that was taken away.
    fn line(&self, line: &Id<TimeLine>) -> Result<Option<LineRow>, DbFault>;
    /// Those of a week, by day.
    fn lines(&self, week: &WeekKey) -> Result<Vec<LineRow>, DbFault>;
    /// `replaces` is the line whose place it takes, which is taken away on its own.
    fn add_line(
        &self,
        line: &LineRow,
        replaces: Option<&Id<TimeLine>>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Answers whether it was still there.
    fn remove_line(
        &self,
        line: &Id<TimeLine>,
        by: &Id<Person>,
        at: Timestamp,
    ) -> Result<bool, DbFault>;
    /// All that a person wrote for a day, in every studio.
    fn minutes_on(&self, person: &Id<Person>, day: Date) -> Result<u32, DbFault>;
    /// By person. Both days are included.
    fn written(
        &self,
        studio: &Id<Studio>,
        from: Date,
        until: Date,
    ) -> Result<Vec<Written>, DbFault>;
    /// By person, then by day. Both days are included.
    fn pay_lines(
        &self,
        studio: &Id<Studio>,
        from: Date,
        until: Date,
    ) -> Result<Vec<PayLine>, DbFault>;

    fn limits(&self, studio: &Id<Studio>, person: &Id<Person>) -> Result<HourLimits, DbFault>;
    fn set_limits(
        &self,
        studio: &Id<Studio>,
        person: &Id<Person>,
        limits: HourLimits,
    ) -> Result<(), DbFault>;
    fn pay_period(&self, studio: &Id<Studio>) -> Result<Option<PayPeriod>, DbFault>;
    fn set_pay_period(&self, studio: &Id<Studio>, period: PayPeriod) -> Result<(), DbFault>;
}
