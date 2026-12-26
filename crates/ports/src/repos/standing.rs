//! Private sessions that come again every week.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::appointment::Around;
use openmind_core::id::{
    AppointmentOption, Booking, ClientPlace, Id, Person, Room, StandingTime, Studio,
};
use openmind_core::schedule::{Day, Rule};
use serde::{Deserialize, Serialize};

use super::Saved;
use super::bookings::BookingRow;
use super::people::PersonName;
use super::schedule::{Resource, SessionRow};
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingRow {
    pub id: Id<StandingTime>,
    pub option: Id<AppointmentOption>,
    pub person: Id<Person>,
    pub instructor: Id<Person>,
    pub studio: Id<Studio>,
    /// The room it is usually in.
    pub room: Option<Id<Room>>,
    /// Where, if it is at the client's place.
    pub home: Option<Id<ClientPlace>>,
    pub weekday: Day,
    /// On that one day of the week.
    pub rule: Rule,
    /// Of the option, as it is now. `around` has the way in it.
    pub minutes: u32,
    pub around: Around,
    /// Its sessions are made up to this day.
    pub made_until: Date,
    pub version: u32,
}

/// How far the job that pays has come in one round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaidUpTo {
    pub starts_at: Timestamp,
    pub booking: Id<Booking>,
}

pub trait StandingRepo {
    fn standing(&self, id: &Id<StandingTime>) -> Result<Option<StandingRow>, DbFault>;
    /// Those that go on after this day, by weekday and time.
    fn standing_in(
        &self,
        studio: &Id<Studio>,
        day: Date,
    ) -> Result<Vec<(StandingRow, PersonName)>, DbFault>;
    fn standing_of(
        &self,
        person: &Id<Person>,
        day: Date,
    ) -> Result<Vec<(StandingRow, PersonName)>, DbFault>;
    fn add_standing(&self, row: &StandingRow) -> Result<(), DbFault>;
    /// Its last day. Writes only if the version is still that of the row, and adds one to it.
    fn end_standing(&self, row: &StandingRow, last_day: Date) -> Result<Saved, DbFault>;
    /// Those with days to make up to `day`.
    fn standing_to_make(&self, day: Date, most: u32) -> Result<Vec<StandingRow>, DbFault>;
    /// The same, but only those that need this room or person.
    fn standing_with(&self, resource: Resource<'_>, day: Date)
    -> Result<Vec<StandingRow>, DbFault>;
    fn set_standing_made(&self, id: &Id<StandingTime>, day: Date) -> Result<(), DbFault>;
    /// Those with this option that have days to make.
    fn standing_of_option(
        &self,
        option: &Id<AppointmentOption>,
    ) -> Result<Vec<StandingRow>, DbFault>;
    fn set_standing_room(
        &self,
        id: &Id<StandingTime>,
        room: Option<&Id<Room>>,
    ) -> Result<(), DbFault>;
    /// Its sessions that the rule gave a day from this one on.
    fn standing_sessions(
        &self,
        id: &Id<StandingTime>,
        from: Date,
    ) -> Result<Vec<SessionRow>, DbFault>;
    /// Places in sessions of standing times that begin in this time and are not paid, by their begin
    /// and id. Those `after` one of them, and not more than `most`.
    fn standing_unpaid(
        &self,
        from: Timestamp,
        until: Timestamp,
        after: Option<&PaidUpTo>,
        most: u32,
    ) -> Result<Vec<BookingRow>, DbFault>;
}
