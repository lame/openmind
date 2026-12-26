//! What is held when, where and by whom.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::instructors::InstructorCopy;
use openmind_core::appointment::Around;
use openmind_core::busy::Interval;
use openmind_core::id::{
    AppointmentOption, ClientPlace, CourseRun, Id, Person, Room, Series, Service, Session,
    StandingTime, Studio,
};
use openmind_core::schedule::{Changed, Rule, SessionState, Slot};
use openmind_core::slug::Slug;

use super::Saved;
use super::people::PersonName;
use crate::database::DbFault;

/// What a series and each of its sessions have in common.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staging {
    pub room: Option<Id<Room>>,
    pub instructor: Option<Id<Person>>,
    /// In the room.
    pub capacity: u32,
    pub online_capacity: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesRow {
    pub id: Id<Series>,
    pub service: Id<Service>,
    pub studio: Id<Studio>,
    pub rule: Rule,
    pub minutes: u32,
    pub staging: Staging,
    /// Its sessions are made up to this day.
    pub made_until: Date,
    pub version: u32,
}

/// Which session of a series it is: the day the rule gave, wherever a person moved it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InSeries {
    pub series: Id<Series>,
    pub day: Date,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRow {
    pub id: Id<Session>,
    pub service: Id<Service>,
    pub studio: Id<Studio>,
    pub in_series: Option<InSeries>,
    /// The course it is a part of.
    pub course: Option<Id<CourseRun>>,
    pub slot: Slot,
    pub staging: Staging,
    /// `None` for what is planned for everyone.
    pub private: Option<Private>,
    pub state: SessionState,
    pub changed: Changed,
    pub cancelled_reason: Option<String>,
    pub version: u32,
}

impl SessionRow {
    /// All that it takes of a room and an instructor, with setting up and clearing away.
    pub fn needed(&self) -> Interval {
        let around = self.private.as_ref().map(|private| private.around);
        around.unwrap_or_default().taken(&self.slot)
    }
}

/// What someone booked for themselves. No public list ever shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Private {
    pub option: Id<AppointmentOption>,
    pub around: Around,
    /// The standing time it belongs to, if it is one of many.
    pub standing: Option<InStanding>,
    /// Where, if it is at the client's place.
    pub home: Option<Id<ClientPlace>>,
}

/// Which one of a standing time it is: the day the rule gave, wherever it was moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InStanding {
    pub id: Id<StandingTime>,
    pub day: Date,
}

/// Something that only one thing can have at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource<'a> {
    Room(&'a Id<Room>),
    Person(&'a Id<Person>),
}

/// What has yet to be held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsedBy<'a> {
    Service(&'a Id<Service>),
    Studio(&'a Id<Studio>),
    Room(&'a Id<Room>),
    Person(&'a Id<Person>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffName {
    pub person: Id<Person>,
    pub name: PersonName,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub person: Id<Person>,
    pub slug: Slug,
    /// By language.
    pub copy: BTreeMap<String, InstructorCopy>,
    pub position: u32,
    pub published: bool,
}

pub trait ScheduleRepo {
    fn series(&self, id: &Id<Series>) -> Result<Option<SeriesRow>, DbFault>;
    /// Those of a studio that go on after this day.
    fn series_after(&self, studio: &Id<Studio>, day: Date) -> Result<Vec<SeriesRow>, DbFault>;
    fn add_series(&self, series: &SeriesRow) -> Result<(), DbFault>;
    /// Its last day. Writes only if the version is still that of the row, and adds one to it.
    fn end_series(&self, series: &SeriesRow, last_day: Date) -> Result<Saved, DbFault>;
    /// Those with days to make up to `day`.
    fn series_to_make(&self, day: Date, most: u32) -> Result<Vec<SeriesRow>, DbFault>;
    fn set_made_until(&self, series: &Id<Series>, day: Date) -> Result<(), DbFault>;

    fn session(&self, id: &Id<Session>) -> Result<Option<SessionRow>, DbFault>;
    /// By time. Both days are included.
    fn sessions(
        &self,
        studio: &Id<Studio>,
        from: Date,
        to: Date,
    ) -> Result<Vec<SessionRow>, DbFault>;
    /// Those that the rule gave a day from this one on.
    fn sessions_of(&self, series: &Id<Series>, from: Date) -> Result<Vec<SessionRow>, DbFault>;
    /// All of a course, by time.
    fn sessions_of_course(&self, run: &Id<CourseRun>) -> Result<Vec<SessionRow>, DbFault>;
    /// Takes its room and its instructor.
    fn add_session(&self, session: &SessionRow) -> Result<(), DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it. A cancelled one
    /// gives its room and its instructor back.
    fn change_session(&self, session: &SessionRow) -> Result<Saved, DbFault>;
    /// Gives its room and its instructor back, until the next change.
    fn release(&self, session: &Id<Session>) -> Result<(), DbFault>;
    /// As if it had never been planned.
    fn remove_session(&self, session: &Id<Session>) -> Result<(), DbFault>;
    /// The sessions that are over. How many there were.
    fn finish(&self, now: Timestamp, most: u32) -> Result<u64, DbFault>;

    /// What has it at any time of `needed`, other than `own` and what was only kept until now.
    fn holder(
        &self,
        resource: Resource<'_>,
        needed: Interval,
        own: &Id<Session>,
        now: Timestamp,
    ) -> Result<Option<String>, DbFault>;
    fn is_used(&self, by: UsedBy<'_>, now: Timestamp) -> Result<bool, DbFault>;

    /// Whoever can be put in front of a class in this studio: everyone with a role there.
    fn staff_of(&self, studio: &Id<Studio>) -> Result<Vec<StaffName>, DbFault>;
    /// In the order to show them.
    fn profiles(&self) -> Result<Vec<Profile>, DbFault>;
    /// Adds it, or replaces all but the slug.
    fn set_profile(&self, profile: &Profile) -> Result<(), DbFault>;
}
