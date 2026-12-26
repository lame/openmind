//! What people are told about their bookings by email, and when.
//!
//! News waits for a moment before it goes out, so all that happens at once comes in one email. By
//! then things may have moved on, so what is still true is asked again right before.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::booking::{BookingEvent, BookingState};

/// So long everything is gathered: a course is one email, not one for each of its sessions.
pub const GATHERED_FOR: SignedDuration = SignedDuration::from_secs(60);
/// So shortly before a session its news goes out at once.
const NO_TIME: SignedDuration = SignedDuration::from_mins(10);
/// News that is older helps no one.
pub const HELPS_FOR: SignedDuration = SignedDuration::from_hours(24);
/// Whoever booked so shortly before a reminder has just been told all of it.
pub const JUST_TOLD: SignedDuration = SignedDuration::from_hours(3);
/// The longest time before a session at which anyone can be reminded: a week.
pub const EARLIEST_REMINDER_HOURS: u16 = 7 * 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookingNews {
    Booked,
    /// A place became free, and the first in line has it now.
    PlaceGiven,
    /// A place became free, and is kept until they answer.
    PlaceOffered,
    /// Another time, room or instructor.
    Moved,
    /// By the client, or by staff for them.
    Cancelled,
    /// The studio cancelled the whole session.
    CalledOff,
}

/// Whose booking it is, or whose calendar it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Client,
    /// Whoever gives a private session.
    Instructor,
}

impl BookingNews {
    /// What the client is told when this happens to a booking. What they see happen on their own
    /// screen and can do nothing about, such as a hold that ran out, is no news.
    pub fn of(event: BookingEvent) -> Option<Self> {
        match event {
            BookingEvent::PaidFor | BookingEvent::Accepted => Some(Self::Booked),
            BookingEvent::PlaceGiven => Some(Self::PlaceGiven),
            BookingEvent::PlaceOffered => Some(Self::PlaceOffered),
            BookingEvent::CancelledInTime | BookingEvent::CancelledLate => Some(Self::Cancelled),
            BookingEvent::SessionCancelled => Some(Self::CalledOff),
            BookingEvent::AcceptedToPay
            | BookingEvent::GivenUp
            | BookingEvent::RanOut
            | BookingEvent::CheckedIn
            | BookingEvent::CheckInUndone
            | BookingEvent::NotSeen
            | BookingEvent::Forgiven => None,
        }
    }

    /// The same for the instructor, who only cares whether someone comes.
    #[must_use]
    pub fn for_instructor(self) -> Option<Self> {
        match self {
            Self::Booked | Self::PlaceGiven => Some(Self::Booked),
            Self::Moved => Some(Self::Moved),
            Self::Cancelled | Self::CalledOff => Some(Self::Cancelled),
            Self::PlaceOffered => None,
        }
    }

    /// Two pieces of news about one booking, told as one.
    #[must_use]
    pub fn then(self, later: Self) -> Self {
        match (self, later) {
            // They never heard of the first time.
            (Self::Booked | Self::PlaceGiven, Self::Moved) => self,
            _ => later,
        }
    }

    /// Whether it still helps to say so. Whoever is on the way wants to know that it is cancelled.
    pub fn is_true(
        self,
        booking: BookingState,
        (starts_at, ends_at): (Timestamp, Timestamp),
        now: Timestamp,
    ) -> bool {
        match self {
            Self::Booked | Self::PlaceGiven | Self::Moved => {
                booking == BookingState::Booked && now < starts_at
            }
            Self::PlaceOffered => booking == BookingState::Offered && now < starts_at,
            Self::Cancelled => {
                let is_over = matches!(
                    booking,
                    BookingState::Cancelled | BookingState::LateCancelled
                );
                is_over && now < ends_at
            }
            Self::CalledOff => booking == BookingState::Cancelled && now < ends_at,
        }
    }
}

/// When to tell news about a session that begins then. Soon before it there is no time to gather.
pub fn tell_at(now: Timestamp, starts_at: Timestamp) -> Timestamp {
    let later = now.checked_add(GATHERED_FOR).unwrap_or(now);
    match later.checked_add(NO_TIME) {
        Ok(soon) if soon < starts_at => later,
        Ok(_) | Err(_) => now,
    }
}

/// When to remind of a session. `None` for someone who wants no reminder, or who booked so late
/// that they have just been told.
pub fn remind_at(hours: u16, booked_at: Timestamp, starts_at: Timestamp) -> Option<Timestamp> {
    let before = SignedDuration::from_hours(i64::from(hours));
    let at = starts_at.checked_sub(before).ok()?;
    let last = at.checked_sub(JUST_TOLD).ok()?;
    (hours > 0 && booked_at <= last).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn a_booking_that_moved_before_they_heard_of_it_is_simply_booked() {
        use BookingNews as N;
        assert_eq!(N::Booked.then(N::Moved), N::Booked);
        assert_eq!(N::PlaceOffered.then(N::Booked), N::Booked);
        assert_eq!(N::Moved.then(N::Moved), N::Moved);
        assert_eq!(N::Moved.then(N::CalledOff), N::CalledOff);
    }

    #[test]
    fn what_is_no_longer_so_is_not_told() {
        let (now, soon) = (at("2027-01-05T14:00:00Z"), at("2027-01-05T15:00:00Z"));
        let when = (soon, at("2027-01-05T16:00:00Z"));
        assert!(BookingNews::Booked.is_true(BookingState::Booked, when, now));
        assert!(!BookingNews::Booked.is_true(BookingState::Cancelled, when, now));
        assert!(!BookingNews::PlaceOffered.is_true(BookingState::Booked, when, now));
        assert!(!BookingNews::Booked.is_true(BookingState::Booked, when, soon));
        assert!(BookingNews::Cancelled.is_true(BookingState::LateCancelled, when, soon));
        assert!(!BookingNews::CalledOff.is_true(BookingState::Cancelled, when, when.1));
        assert_eq!(tell_at(now, soon), at("2027-01-05T14:01:00Z"));
        assert_eq!(tell_at(now, at("2027-01-05T14:05:00Z")), now);
    }

    #[test]
    fn a_reminder_comes_at_the_chosen_time_unless_they_booked_after_it() {
        let starts = at("2027-01-05T15:00:00Z");
        let (early, late) = (at("2027-01-01T00:00:00Z"), at("2027-01-05T10:00:00Z"));
        let day_before = Some(at("2027-01-04T15:00:00Z"));
        assert_eq!(remind_at(24, early, starts), day_before);
        assert_eq!(remind_at(24, late, starts), None);
        assert_eq!(remind_at(2, late, starts), Some(at("2027-01-05T13:00:00Z")));
        assert_eq!(remind_at(3, late, starts), None);
        assert_eq!(remind_at(0, early, starts), None);
    }

    #[test]
    fn an_instructor_hears_only_whether_someone_comes() {
        assert_eq!(BookingNews::PlaceOffered.for_instructor(), None);
        let gone = Some(BookingNews::Cancelled);
        assert_eq!(BookingNews::CalledOff.for_instructor(), gone);
    }
}
