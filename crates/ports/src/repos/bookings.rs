//! Who has a place in which session.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::schedule::{SeriesReach, SessionClient};
use openmind_core::booking::{Attendance, BookingState, PayWish, Places};
use openmind_core::id::{
    AppointmentOption, Booking, Id, Order, Person, Series, Session, StoredFile, Studio,
};
use openmind_core::schedule::Slot;
use serde::{Deserialize, Serialize};

use super::Saved;
use super::orders::BookingPart;
use super::people::PersonName;
use super::schedule::SessionRow;
use crate::database::DbFault;

/// Who made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookingSource {
    Client,
    Staff,
    Import,
    Partner,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingRow {
    pub id: Id<Booking>,
    pub session: Id<Session>,
    pub person: Id<Person>,
    pub booked_by: Option<Id<Person>>,
    pub mode: Attendance,
    pub state: BookingState,
    pub source: BookingSource,
    /// When a hold or an offer is over.
    pub runs_out_at: Option<Timestamp>,
    /// The place in line. The lowest is first.
    pub waitlist_order: Option<i64>,
    pub cancelled_at: Option<Timestamp>,
    pub checked_in_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub version: u32,
}

/// How full a session is. A hold that ran out does not count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filled {
    pub taken: Places,
    /// Of these, how many are only kept for a while: until they are paid, or someone takes them.
    pub kept: u32,
    pub waiting: u32,
}

/// A line of the list of who comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterRow {
    pub booking: BookingRow,
    pub name: PersonName,
    /// They have attended nothing before.
    pub is_first_visit: bool,
    /// The check-in that counts now is their own.
    pub is_own_check_in: bool,
    pub payment: PaidWith,
    pub photo: Option<Id<StoredFile>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaidWith {
    Pass,
    Order,
    /// The deposit is paid, and the rest is not billed yet.
    Deposit,
    /// There is a bill that nobody paid yet.
    Bill,
    /// There was a bill, and nobody has to pay it any more.
    LetGo,
    Nothing,
}

/// A booking, and what it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisitRow {
    pub booking: BookingRow,
    pub session: SessionRow,
    pub payment: PaidWith,
}

/// Where a job that goes through the sessions in order has come to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reached {
    pub ends_at: Timestamp,
    pub session: Id<Session>,
}

pub trait BookingRepo {
    fn get(&self, id: &Id<Booking>) -> Result<Option<BookingRow>, DbFault>;
    /// The one of this person that is live, or that ran out and was not cleared yet.
    fn live(
        &self,
        session: &Id<Session>,
        person: &Id<Person>,
    ) -> Result<Option<BookingRow>, DbFault>;
    /// How many places are kept now that this person asked for, until they are paid.
    fn kept_for(&self, person: &Id<Person>, now: Timestamp) -> Result<u32, DbFault>;
    /// The places that are kept for this person now, the first to run out first.
    fn held_by(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<BookingRow>, DbFault>;
    /// The order that pays for this booking, or its deposit, in place of any other.
    fn tie(
        &self,
        booking: &Id<Booking>,
        order: &Id<Order>,
        part: BookingPart,
    ) -> Result<(), DbFault>;
    /// No order that is still to be paid is for it any more, nor for one that this person had in
    /// this session before. A bill stays with it.
    fn untie(&self, booking: &Id<Booking>) -> Result<(), DbFault>;
    fn order_of(&self, booking: &Id<Booking>) -> Result<Option<Id<Order>>, DbFault>;
    /// Orders of a checkout that are not paid yet, for any booking of this person in this session.
    fn open_orders(
        &self,
        session: &Id<Session>,
        person: &Id<Person>,
    ) -> Result<Vec<Id<Order>>, DbFault>;
    fn paid_with(&self, order: &Id<Order>) -> Result<Vec<BookingRow>, DbFault>;
    /// Those cancelled late, of one person or of all.
    fn late(
        &self,
        session: &Id<Session>,
        person: Option<&Id<Person>>,
    ) -> Result<Vec<BookingRow>, DbFault>;
    /// Private sessions of one person at this time that were cancelled late.
    fn late_at(
        &self,
        option: &Id<AppointmentOption>,
        starts_at: Timestamp,
        person: &Id<Person>,
    ) -> Result<Vec<BookingRow>, DbFault>;
    /// All that are live.
    fn live_in(&self, session: &Id<Session>) -> Result<Vec<BookingRow>, DbFault>;
    /// Fails if this person has a live one for the session.
    fn add(&self, booking: &BookingRow) -> Result<(), DbFault>;
    /// Its state and the times. Writes only if the version is still that of the row, and adds one
    /// to it.
    fn change(&self, booking: &BookingRow) -> Result<Saved, DbFault>;

    /// Without what this person takes.
    fn filled(
        &self,
        session: &Id<Session>,
        but: &Id<Person>,
        now: Timestamp,
    ) -> Result<Filled, DbFault>;
    /// Of each session of a studio between two days, both included. Empty ones are left out.
    fn filled_between(
        &self,
        studio: &Id<Studio>,
        days: (Date, Date),
        now: Timestamp,
    ) -> Result<BTreeMap<Id<Session>, Filled>, DbFault>;
    /// What a change of a series from a day on reaches.
    fn series_reach(
        &self,
        series: &Id<Series>,
        from: Date,
        now: Timestamp,
    ) -> Result<SeriesReach, DbFault>;
    /// Who has each private session of a studio between two days, both included.
    fn private_clients(
        &self,
        studio: &Id<Studio>,
        days: (Date, Date),
        now: Timestamp,
    ) -> Result<BTreeMap<Id<Session>, SessionClient>, DbFault>;
    /// Another session at that time in which this person has a place.
    fn clash(
        &self,
        person: &Id<Person>,
        slot: &Slot,
        but: &Id<Session>,
        now: Timestamp,
    ) -> Result<Option<Id<Session>>, DbFault>;

    /// Whether anyone ever booked it, also if they cancelled.
    fn has_any(&self, session: &Id<Session>) -> Result<bool, DbFault>;

    /// The first who waits for a place of this kind.
    fn first_in_line(
        &self,
        session: &Id<Session>,
        mode: Attendance,
    ) -> Result<Option<BookingRow>, DbFault>;
    /// How someone who waits wants to pay. `None`: they said nothing about it.
    fn wish(&self, booking: &Id<Booking>) -> Result<Option<PayWish>, DbFault>;
    /// Also instead of what they said before.
    fn set_wish(&self, booking: &Id<Booking>, wish: &PayWish) -> Result<(), DbFault>;
    /// Sessions still to come that someone waits for or has an offer in, by their id.
    fn with_line(
        &self,
        after: Option<&Id<Session>>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<Id<Session>>, DbFault>;
    /// Offers of a session that are open for longer than this.
    fn offered_after(
        &self,
        session: &Id<Session>,
        last: Timestamp,
    ) -> Result<Vec<BookingRow>, DbFault>;
    /// The lowest and the highest number in line, if anyone waits.
    fn line_ends(&self, session: &Id<Session>) -> Result<Option<(i64, i64)>, DbFault>;
    /// Holds and offers that are over, in one session or in all.
    fn run_out(
        &self,
        session: Option<&Id<Session>>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<BookingRow>, DbFault>;
    /// When the next hold or offer is over.
    fn next_run_out(&self) -> Result<Option<Timestamp>, DbFault>;
    /// Sessions that ended after `reached` and up to `until`, by their end.
    fn ended(
        &self,
        reached: Option<&Reached>,
        until: Timestamp,
        most: u32,
    ) -> Result<Vec<Reached>, DbFault>;

    /// Notes that whoever has this booking checked in by themselves, at the time of that check-in.
    fn note_own_check_in(&self, booking: &Id<Booking>, at: Timestamp) -> Result<(), DbFault>;

    /// Who is live in a session, and who cancelled late. By family name.
    fn roster(&self, session: &Id<Session>) -> Result<Vec<RosterRow>, DbFault>;
    /// Of one person, for sessions that end after a time, also those cancelled late. The soonest first.
    fn coming(
        &self,
        person: &Id<Person>,
        after: Timestamp,
        most: u32,
    ) -> Result<Vec<VisitRow>, DbFault>;
    /// Of one person, for sessions that ended before a time. The latest first.
    fn past(
        &self,
        person: &Id<Person>,
        before: Timestamp,
        most: u32,
    ) -> Result<Vec<VisitRow>, DbFault>;
}
