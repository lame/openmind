//! What clients asked for, and the times that are kept for them.

use jiff::Timestamp;
use openmind_core::appointment::request::RequestState;
use openmind_core::busy::Interval;
use openmind_core::id::{
    AppointmentOption, AppointmentRequest, ClientPlace, Id, Person, Room, Session, Studio,
};

use super::people::PersonName;
use super::schedule::Resource;
use crate::database::DbFault;

/// What the studio offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub starts_at: Timestamp,
    /// As long as the option took then.
    pub minutes: u32,
    pub instructor: Id<Person>,
    pub room: Option<Id<Room>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestRow {
    pub id: Id<AppointmentRequest>,
    pub option: Id<AppointmentOption>,
    pub person: Id<Person>,
    pub studio: Id<Studio>,
    /// Whom the client asked for. `None` is anyone.
    pub instructor: Option<Id<Person>>,
    /// Where, if it is at the client's place.
    pub home: Option<Id<ClientPlace>>,
    pub times: Vec<Timestamp>,
    pub message: String,
    pub state: RequestState,
    pub offer: Option<Offer>,
    pub note: String,
    /// What became of it.
    pub session: Option<Id<Session>>,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub version: u32,
}

pub trait RequestRepo {
    fn request(&self, id: &Id<AppointmentRequest>) -> Result<Option<RequestRow>, DbFault>;
    /// The newest first.
    fn requests_of(&self, person: &Id<Person>, most: u32) -> Result<Vec<RequestRow>, DbFault>;
    /// The one for the same thing that is not settled. There is never more than one.
    fn open_request(
        &self,
        person: &Id<Person>,
        option: &Id<AppointmentOption>,
        studio: &Id<Studio>,
    ) -> Result<Option<RequestRow>, DbFault>;
    /// How many a person asked after `since`.
    fn asked_since(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault>;
    /// Those that nobody settled, asked for after `since`. The oldest first.
    fn unsettled(
        &self,
        studio: &Id<Studio>,
        since: Timestamp,
    ) -> Result<Vec<(RequestRow, PersonName)>, DbFault>;
    /// Adds it, or replaces all but whose it is and what for. Its version is the one it gets.
    fn keep(&self, request: &RequestRow) -> Result<(), DbFault>;

    /// Keeps a room or a person until a moment. Then it is free again by itself.
    fn hold(
        &self,
        request: &Id<AppointmentRequest>,
        resource: Resource<'_>,
        needed: Interval,
        until: Timestamp,
    ) -> Result<(), DbFault>;
    /// Gives back all that it keeps.
    fn let_go(&self, request: &Id<AppointmentRequest>) -> Result<(), DbFault>;
}
