//! What can be booked privately, and when people are there for it.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::appointments::{OptionCopy, OptionStaff};
use openmind_core::appointment::hours::OpenTimes;
use openmind_core::appointment::{
    Around, DayRange, Deposit, HeldAt, Known, PaidWhen, TimeRules, Way,
};
use openmind_core::busy::Interval;
use openmind_core::id::{AppointmentOption, Id, Person, Product, Room, Service, Session, Studio};

use super::schedule::Resource;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionRow {
    pub id: Id<AppointmentOption>,
    pub service: Id<Service>,
    pub product: Id<Product>,
    /// By language.
    pub copy: BTreeMap<String, OptionCopy>,
    pub minutes: u32,
    pub people_max: u16,
    pub held_at: HeldAt,
    pub around: Around,
    pub way: Way,
    pub paid: PaidWhen,
    /// For [`PaidWhen::Invoice`]: how long after the bill it has to be paid.
    pub pay_days: Option<NonZeroU16>,
    pub deposit: Option<Deposit>,
    pub uses: NonZeroU16,
    pub position: u32,
    pub rooms: Vec<Id<Room>>,
    pub staff: Vec<OptionStaff>,
}

pub trait AppointmentRepo {
    /// In the order to show them, without the archived ones.
    fn options(&self) -> Result<Vec<OptionRow>, DbFault>;
    /// Also an archived one, because what is booked stays.
    fn option(&self, id: &Id<AppointmentOption>) -> Result<Option<OptionRow>, DbFault>;
    fn add_option(&self, option: &OptionRow) -> Result<(), DbFault>;
    fn change_option(&self, option: &OptionRow) -> Result<(), DbFault>;
    fn archive_option(&self, id: &Id<AppointmentOption>, at: Timestamp) -> Result<(), DbFault>;

    fn hours(&self, person: &Id<Person>, studio: &Id<Studio>) -> Result<OpenTimes, DbFault>;
    fn set_hours(
        &self,
        person: &Id<Person>,
        studio: &Id<Studio>,
        hours: &OpenTimes,
    ) -> Result<(), DbFault>;
    fn time_rules(&self, person: &Id<Person>) -> Result<Option<TimeRules>, DbFault>;
    fn set_time_rules(&self, person: &Id<Person>, rules: &TimeRules) -> Result<(), DbFault>;

    /// When it is taken in this time, also by a calendar elsewhere, but not by `own`
    /// or by what was only kept until now.
    fn taken(
        &self,
        resource: Resource<'_>,
        within: Interval,
        own: Option<&Id<Session>>,
        now: Timestamp,
    ) -> Result<Vec<Interval>, DbFault>;
    /// How many private sessions someone gives on each of these days, without `own`.
    fn given(
        &self,
        person: &Id<Person>,
        days: DayRange,
        own: Option<&Id<Session>>,
    ) -> Result<BTreeMap<Date, u16>, DbFault>;
    /// Whether the client was in a session of this person before.
    fn knows(
        &self,
        person: &Id<Person>,
        client: &Id<Person>,
        now: Timestamp,
    ) -> Result<Known, DbFault>;
}
