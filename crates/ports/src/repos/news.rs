//! What people are still to be told about their bookings, and who is to be reminded.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Booking, EffectRow, Id, Merchant, Person, Room};
use openmind_core::telling::{Audience, BookingNews};

use serde::{Deserialize, Serialize};

use super::schedule::SessionRow;
use crate::database::DbFault;

/// How a session was before it changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub instructor: Option<Id<Person>>,
    pub room: Option<Id<Room>>,
}

impl Before {
    pub fn of(session: &SessionRow) -> Self {
        Self {
            starts_at: session.slot.starts_at,
            ends_at: session.slot.ends_at,
            instructor: session.staging.instructor.clone(),
            room: session.staging.room.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsRow {
    /// Who is told.
    pub person: Id<Person>,
    pub booking: Id<Booking>,
    pub audience: Audience,
    pub news: BookingNews,
    /// Only if the session changed.
    pub was: Option<Before>,
}

/// A visit of someone who may want to be reminded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComingVisit {
    pub booking: Id<Booking>,
    pub person: Id<Person>,
    pub merchant: Id<Merchant>,
    pub booked_at: Timestamp,
    pub starts_at: Timestamp,
    /// How many hours before the start.
    pub remind_hours: u16,
}

/// Which reminders to look for: those whose time is between these two.
#[derive(Clone, Copy, Debug)]
pub struct RemindBetween {
    pub from: Timestamp,
    pub until: Timestamp,
    /// For a studio that decided nothing.
    pub usual_hours: u16,
    /// How long before it they must have booked.
    pub just_told: SignedDuration,
    pub most: u32,
}

pub trait NewsRepo {
    fn add_news(&self, row: &NewsRow, at: Timestamp) -> Result<(), DbFault>;
    /// What this effect tells: all that nobody has told yet, and what it took before. In the order
    /// it happened. What is older than `since` is deleted.
    fn take_news(
        &self,
        person: &Id<Person>,
        effect: &Id<EffectRow>,
        since: Timestamp,
    ) -> Result<Vec<NewsRow>, DbFault>;

    /// Nothing of it was worth telling.
    fn forget_news(
        &self,
        effect: &Id<EffectRow>,
        booking: &Id<Booking>,
        audience: Audience,
    ) -> Result<(), DbFault>;

    /// Whether the client was told anything about this booking since then, or is about to be.
    fn told_since(&self, booking: &Id<Booking>, since: Timestamp) -> Result<bool, DbFault>;

    /// Those of live merchants for whom no reminder was planned yet.
    fn to_remind(&self, which: RemindBetween) -> Result<Vec<ComingVisit>, DbFault>;
    /// How many hours before a session they want to be reminded. `None` if they never said.
    fn reminder_wish(&self, person: &Id<Person>) -> Result<Option<u16>, DbFault>;
    fn set_reminder_wish(&self, person: &Id<Person>, hours: Option<u16>) -> Result<(), DbFault>;
}
