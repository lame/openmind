//! Videos of the studio: who may watch one, and how it gets ready.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Person, Product};

/// The most that the service takes for one file.
pub const MOST_BYTES: u64 = 30_000_000_000;
/// It has to be told how long a video can be, and sets so much of the room aside meanwhile.
pub const LONGEST: SignedDuration = SignedDuration::from_hours(10);
/// For so long an upload can go on, also after the page was closed.
pub const UPLOAD_LASTS: SignedDuration = SignedDuration::from_hours(5);
/// Then what never came, or never got ready, is given up.
const GETS_READY_WITHIN: SignedDuration = SignedDuration::from_hours(24);
/// Someone may stop in between, so an address lasts so much longer than the video.
const TIME_TO_SPARE: SignedDuration = SignedDuration::from_hours(1);

pub const MOST_PRODUCTS: usize = 100;
pub const MOST_PEOPLE: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VideoState {
    /// The file is on its way.
    Uploading,
    /// The file is there, and is being made ready.
    Processing,
    Ready,
    /// The file could not be read, or never came.
    Failed,
    /// Taken away by staff.
    Archived,
}

impl VideoState {
    pub fn is_on_its_way(self) -> bool {
        matches!(self, Self::Uploading | Self::Processing)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Also someone who has not signed in.
    Everyone,
    /// Only whoever was chosen. With nobody chosen, nobody.
    Chosen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VideoAccess {
    pub access: Access,
    /// Whoever has one of these now: a membership that is paid, or a pass with a visit left.
    pub product_ids: Vec<Id<Product>>,
    /// And these people.
    pub person_ids: Vec<Id<Person>>,
}

/// Who wants to watch, and what they have today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viewer {
    pub person: Id<Person>,
    pub has: BTreeSet<Id<Product>>,
}

/// What someone sees of a video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    ToWatch,
    /// That it is there, and what would open it.
    Closed,
    No,
}

impl VideoAccess {
    pub fn nobody() -> Self {
        Self {
            access: Access::Chosen,
            product_ids: Vec::new(),
            person_ids: Vec::new(),
        }
    }

    pub fn may_watch(&self, viewer: Option<&Viewer>) -> bool {
        self.access == Access::Everyone
            || viewer.is_some_and(|viewer| {
                self.person_ids.contains(&viewer.person)
                    || self.product_ids.iter().any(|one| viewer.has.contains(one))
            })
    }

    /// A video that is only for some people by name says to nobody else that it is there: its title
    /// can hold what is private.
    pub fn shown_to(&self, viewer: Option<&Viewer>) -> Shown {
        if self.may_watch(viewer) {
            Shown::ToWatch
        } else if viewer.is_some() && !self.product_ids.is_empty() {
            Shown::Closed
        } else {
            Shown::No
        }
    }
}

/// Until when an address to watch a video works.
pub fn watch_until(seconds: Option<u32>, now: Timestamp) -> Timestamp {
    let length = seconds.map_or(LONGEST, |seconds| {
        SignedDuration::from_secs(i64::from(seconds))
    });
    let lasts = length.saturating_add(TIME_TO_SPARE);
    now.saturating_add(lasts).unwrap_or(Timestamp::MAX)
}

/// When to ask again how a video is doing. `None`: it had its time.
pub fn look_again(asked: u32, created_at: Timestamp, now: Timestamp) -> Option<Timestamp> {
    let minutes = (1_i64 << asked.min(4)).min(15);
    let next = now
        .saturating_add(SignedDuration::from_mins(minutes))
        .ok()?;
    let end = created_at.saturating_add(GETS_READY_WITHIN).ok()?;
    (next < end).then_some(next)
}

/// The longest that the service has to take, which sets so much of the room aside until it has the
/// file. Another program may measure the same file a little longer.
pub fn set_aside(seconds: Option<u32>, minutes_left: Option<u64>) -> SignedDuration {
    let wanted = seconds.map_or(LONGEST, |seconds| {
        let seconds = i64::from(seconds);
        let spare = seconds.checked_div(20).unwrap_or(0).saturating_add(60);
        SignedDuration::from_secs(seconds.saturating_add(spare))
    });
    let left = minutes_left.map_or(LONGEST, |minutes| {
        SignedDuration::from_secs(i64::try_from(minutes.saturating_mul(60)).unwrap_or(i64::MAX))
    });
    wanted.min(left).min(LONGEST)
}

/// Whether a file of this length still fits. `None`: we do not know how much room there is.
pub fn fits(seconds: Option<u32>, minutes_left: Option<u64>) -> bool {
    match (seconds, minutes_left) {
        (Some(seconds), Some(left)) => u64::from(seconds.div_ceil(60)) <= left,
        (None, Some(left)) => left > 0,
        (_, None) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_more_room_is_set_aside_than_needed_or_there() {
        let minutes = |seconds, left| set_aside(seconds, left).as_mins();
        assert_eq!(minutes(Some(1_200), Some(500)), 22);
        assert_eq!(minutes(Some(1_200), Some(20)), 20);
        assert_eq!(minutes(None, Some(90)), 90);
        assert_eq!(minutes(None, None), 600);
        assert_eq!(minutes(Some(u32::MAX), None), 600);
    }

    fn viewer(person: u8, has: &[u8]) -> Viewer {
        Viewer {
            person: Id::example(person),
            has: has.iter().map(|product| Id::example(*product)).collect(),
        }
    }

    fn chosen(products: &[u8], people: &[u8]) -> VideoAccess {
        VideoAccess {
            access: Access::Chosen,
            product_ids: products.iter().map(|one| Id::example(*one)).collect(),
            person_ids: people.iter().map(|one| Id::example(*one)).collect(),
        }
    }

    #[test]
    fn whoever_was_chosen_in_one_way_may_watch() {
        let some = chosen(&[1, 2], &[7]);
        for (viewer, may) in [
            (viewer(5, &[2]), true),
            (viewer(7, &[]), true),
            (viewer(5, &[3]), false),
            (viewer(5, &[]), false),
        ] {
            assert_eq!(some.may_watch(Some(&viewer)), may, "{viewer:?}");
        }
        assert!(!some.may_watch(None));
        assert!(!VideoAccess::nobody().may_watch(Some(&viewer(7, &[1]))));
    }

    #[test]
    fn one_for_everyone_needs_no_sign_in() {
        let open = VideoAccess {
            access: Access::Everyone,
            ..VideoAccess::nobody()
        };
        assert_eq!(open.shown_to(None), Shown::ToWatch);
    }

    #[test]
    fn a_video_for_people_by_name_is_a_secret() {
        let stranger = viewer(5, &[]);
        assert_eq!(chosen(&[], &[7]).shown_to(Some(&stranger)), Shown::No);
        assert_eq!(chosen(&[1], &[7]).shown_to(Some(&stranger)), Shown::Closed);
        assert_eq!(chosen(&[1], &[7]).shown_to(None), Shown::No);
        assert_eq!(VideoAccess::nobody().shown_to(Some(&stranger)), Shown::No);
    }

    #[test]
    fn an_address_outlives_its_video_by_an_hour() {
        let now = Timestamp::UNIX_EPOCH;
        assert_eq!(watch_until(Some(5_400), now).as_second(), 9_000);
        assert_eq!(watch_until(None, now).as_second(), 11 * 3_600);
    }

    #[test]
    fn a_video_is_looked_at_less_and_less_often_and_not_for_ever() {
        let start = Timestamp::UNIX_EPOCH;
        let after = |asked| look_again(asked, start, start).map(Timestamp::as_second);
        assert_eq!(after(0), Some(60));
        assert_eq!(after(2), Some(240));
        assert_eq!(after(60), Some(900));
        let late = start
            .saturating_add(SignedDuration::from_hours(24))
            .unwrap();
        assert_eq!(look_again(9, start, late), None);
    }

    #[test]
    fn a_video_needs_room_for_each_minute_that_it_begins() {
        assert!(fits(Some(120), Some(2)));
        assert!(!fits(Some(121), Some(2)));
        assert!(!fits(None, Some(0)));
        assert!(fits(Some(9_999), None));
    }
}
