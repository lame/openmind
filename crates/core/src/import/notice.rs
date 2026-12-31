//! What the old system tells by itself of bookings and cancels, in our own words.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::sign_in::after;

/// Too long without a notice while readings still find new bookings.
const QUIET_FOR: SignedDuration = SignedDuration::from_hours(48);

/// What the old system told by itself, in our own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    Booked,
    Cancelled,
}

/// One notice. It has no names and no emails.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub kind: NoticeKind,
    /// Ids of the old system.
    pub class: Option<String>,
    pub person: Option<String>,
    pub booking: Option<String>,
    /// When it was done there.
    pub at: Timestamp,
    /// Whether a cancel was late. `None`: nobody said.
    pub late: Option<bool>,
    /// Places of the class, and how many are taken.
    pub places: Option<u32>,
    pub taken: Option<u32>,
}

impl fmt::Debug for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Notice {{ kind: {:?}, at: {:?} }}", self.kind, self.at)
    }
}

/// The newest time that the notices say the booking was made.
pub fn booked_at(notices: &[Notice]) -> Option<Timestamp> {
    let booked = notices.iter().filter(|one| one.kind == NoticeKind::Booked);
    booked.map(|one| one.at).max()
}

/// When a booking was given up, and whether that was late.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GivenUp {
    pub at: Timestamp,
    pub late: Option<bool>,
}

/// The earliest cancel in the window, and the first word on whether it was late before a later
/// booking or the end of the window.
pub fn given_up(notices: &[Notice], (after, until): (Timestamp, Timestamp)) -> Option<GivenUp> {
    let at = earliest_cancel(notices, (after, until))?;
    let next = notices
        .iter()
        .filter(|one| one.kind == NoticeKind::Booked && one.at > at)
        .map(|one| one.at)
        .min();
    let mut said: Vec<&Notice> = notices
        .iter()
        .filter(|one| one.kind == NoticeKind::Cancelled && one.at >= at && one.at <= until)
        .filter(|one| next.is_none_or(|next| one.at < next))
        .collect();
    said.sort_by_key(|one| one.at);
    let late = said.into_iter().find_map(|one| one.late);
    Some(GivenUp { at, late })
}

fn earliest_cancel(
    notices: &[Notice],
    (after, until): (Timestamp, Timestamp),
) -> Option<Timestamp> {
    let in_window =
        |one: &&Notice| one.kind == NoticeKind::Cancelled && one.at >= after && one.at <= until;
    notices.iter().filter(in_window).map(|one| one.at).min()
}

/// Whether no notice came for two days while a reading found a booking meanwhile. Only with a key.
pub fn is_quiet(
    since: Option<Timestamp>,
    last_at: Option<Timestamp>,
    last_unheard_at: Option<Timestamp>,
    now: Timestamp,
) -> bool {
    let Some(since) = since else {
        return false;
    };
    let from = last_at.map_or(since, |last| since.max(last));
    let is_late = after(from, QUIET_FOR) <= now;
    is_late && last_unheard_at.is_some_and(|found| found > from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn notice(kind: NoticeKind, at: Timestamp, late: Option<bool>) -> Notice {
        Notice {
            kind,
            class: Some("c1".to_owned()),
            person: Some("p1".to_owned()),
            booking: Some("b1".to_owned()),
            at,
            late,
            places: None,
            taken: None,
        }
    }

    #[test]
    fn the_newest_booking_wins_in_any_order() {
        let first = at("2027-01-05T10:00:00Z");
        let second = at("2027-01-05T12:00:00Z");
        let notices = [
            notice(NoticeKind::Booked, second, None),
            notice(NoticeKind::Cancelled, at("2027-01-05T11:00:00Z"), None),
            notice(NoticeKind::Booked, first, None),
        ];
        assert_eq!(booked_at(&notices), Some(second));
        assert_eq!(booked_at(&notices[1..2]), None);
    }

    #[test]
    fn a_cancel_counts_from_the_booking_before_it() {
        let first = at("2027-01-05T10:00:00Z");
        let cancel = at("2027-01-05T11:00:00Z");
        let second = at("2027-01-05T12:00:00Z");
        let until = at("2027-01-06T00:00:00Z");
        let notices = [
            notice(NoticeKind::Booked, first, None),
            notice(NoticeKind::Cancelled, cancel, Some(false)),
            notice(NoticeKind::Booked, second, None),
        ];
        assert_eq!(booked_at(&notices), Some(second));
        assert_eq!(
            given_up(&notices, (first, until)),
            Some(GivenUp {
                at: cancel,
                late: Some(false)
            })
        );
        assert_eq!(given_up(&notices, (second, until)), None);
    }

    #[test]
    fn the_first_cancel_to_say_late_is_used() {
        let first = at("2027-01-05T10:00:00Z");
        let silent = at("2027-01-05T11:00:00Z");
        let late = at("2027-01-05T11:05:00Z");
        let until = at("2027-01-06T00:00:00Z");
        let notices = [
            notice(NoticeKind::Cancelled, late, Some(true)),
            notice(NoticeKind::Booked, first, None),
            notice(NoticeKind::Cancelled, silent, None),
        ];
        assert_eq!(
            given_up(&notices, (first, until)),
            Some(GivenUp {
                at: silent,
                late: Some(true)
            })
        );
    }

    #[test]
    fn a_cancel_before_the_window_and_after_it_are_ignored() {
        let cancel = at("2027-01-05T11:00:00Z");
        let later = at("2027-01-05T13:00:00Z");
        let until = at("2027-01-06T00:00:00Z");
        let notices = [
            notice(NoticeKind::Cancelled, cancel, Some(true)),
            notice(NoticeKind::Cancelled, later, Some(false)),
        ];
        assert_eq!(
            given_up(
                &notices,
                (at("2027-01-05T09:30:00Z"), at("2027-01-05T12:00:00Z"))
            ),
            Some(GivenUp {
                at: cancel,
                late: Some(true)
            })
        );
        assert_eq!(
            given_up(&notices, (at("2027-01-05T12:00:00Z"), until)),
            Some(GivenUp {
                at: later,
                late: Some(false)
            })
        );
        assert_eq!(
            given_up(&notices, (at("2027-01-05T14:00:00Z"), until)),
            None
        );
    }

    /// Both local times are 1:30 in `America/New_York` on 2026-11-01, one before the clock goes back
    /// and one after; the instants still differ.
    #[test]
    fn a_repeated_local_hour_stays_two_instants() {
        let before = at("2026-11-01T05:30:00Z");
        let after = at("2026-11-01T06:30:00Z");
        let booked = [
            notice(NoticeKind::Booked, before, None),
            notice(NoticeKind::Booked, after, None),
        ];
        assert_eq!(booked_at(&booked), Some(after));
        let cancels = [
            notice(NoticeKind::Cancelled, before, None),
            notice(NoticeKind::Cancelled, after, Some(true)),
        ];
        assert_eq!(
            given_up(
                &cancels,
                (at("2026-11-01T05:00:00Z"), at("2026-11-01T07:00:00Z"))
            ),
            Some(GivenUp {
                at: before,
                late: Some(true)
            })
        );
    }

    #[test]
    fn quiet_needs_a_key_two_days_and_a_newer_unheard_booking() {
        let since = at("2027-01-05T10:00:00Z");
        let later = at("2027-01-05T12:00:00Z");
        let found = at("2027-01-05T13:00:00Z");
        let two_days = at("2027-01-07T10:00:00Z");
        assert!(is_quiet(Some(since), None, Some(found), two_days));
        assert!(!is_quiet(None, None, Some(found), two_days));
        assert!(!is_quiet(Some(since), None, None, two_days));
        assert!(!is_quiet(
            Some(since),
            None,
            Some(found),
            at("2027-01-07T09:59:00Z")
        ));
        // The last notice starts the wait again.
        assert!(!is_quiet(Some(since), Some(later), Some(found), two_days));
        assert!(is_quiet(
            Some(since),
            Some(later),
            Some(found),
            at("2027-01-07T12:00:00Z")
        ));
        // A booking found before the last notice says nothing about that wait.
        let before_last = at("2027-01-05T11:00:00Z");
        assert!(!is_quiet(
            Some(since),
            Some(later),
            Some(before_last),
            at("2027-01-07T12:00:00Z")
        ));
    }

    #[test]
    fn debug_prints_no_ids() {
        let shown = format!(
            "{:?}",
            notice(NoticeKind::Booked, Timestamp::UNIX_EPOCH, None)
        );
        assert!(shown.contains("Booked"));
        assert!(!shown.contains("p1") && !shown.contains("c1") && !shown.contains("b1"));
    }
}
