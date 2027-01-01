//! A studio's own clock. A day is a [`jiff::civil::Date`], which has no time zone.

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::{AmbiguousOffset, TimeZone};
use serde::{Deserialize, Serialize};

/// A time zone by its IANA name, such as `America/New_York`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Zone(TimeZone);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownZone;

impl fmt::Display for UnknownZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a time zone name")
    }
}

impl std::error::Error for UnknownZone {}

impl FromStr for Zone {
    type Err = UnknownZone;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        TimeZone::get(name).map(Self).map_err(|_| UnknownZone)
    }
}

impl TryFrom<String> for Zone {
    type Error = UnknownZone;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        name.parse()
    }
}

impl From<Zone> for String {
    fn from(zone: Zone) -> Self {
        zone.name().to_owned()
    }
}

impl Zone {
    pub fn name(&self) -> &str {
        self.0.iana_name().unwrap_or("UTC")
    }

    /// The calendar day of an instant on this clock.
    pub fn day(&self, at: Timestamp) -> Date {
        self.0.to_datetime(at).date()
    }

    /// What this clock shows at an instant.
    pub fn time(&self, at: Timestamp) -> Time {
        self.0.to_datetime(at).time()
    }

    /// An instant as this clock shows it, with its distance to UTC: `2027-01-06T09:30:00-05:00`.
    pub fn stamp(&self, at: Timestamp) -> String {
        at.display_with_offset(self.0.to_offset(at)).to_string()
    }

    /// How far this clock is ahead of UTC at an instant, in milliseconds.
    pub fn ahead_ms(&self, at: Timestamp) -> i64 {
        i64::from(self.0.to_offset(at).seconds()).saturating_mul(1_000)
    }

    /// The first instant of a day. Where the clock skips midnight, that is a little later.
    pub fn start_of(&self, day: Date) -> Option<Timestamp> {
        let midnight = self
            .0
            .to_ambiguous_timestamp(day.to_datetime(Time::midnight()));
        midnight.compatible().ok()
    }

    /// When this clock is past a time of a day. A skipped time is over as soon as the clock jumps
    /// over it, and one that is shown twice only after the second.
    pub fn end_at(&self, day: Date, time: Time) -> Option<Timestamp> {
        let end = self.0.to_ambiguous_timestamp(day.to_datetime(time));
        end.later().ok()
    }

    /// The next time this clock shows three at night, when a studio is asleep. On a night that
    /// skips the hour it is a little later. For our own work, never for what people plan.
    pub fn next_night(&self, now: Timestamp) -> Option<Timestamp> {
        let today = self.day(now);
        let nights = [Some(today), today.tomorrow().ok()];
        let nights = nights.into_iter().flatten();
        nights
            .filter_map(|day| self.0.to_timestamp(day.at(3, 0, 0, 0)).ok())
            .find(|night| *night > now)
    }
}

/// What a clock on the studio's wall shows: a day and a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSlot {
    pub day: Date,
    pub time: Time,
    pub zone: Zone,
}

/// Why a wall clock time is not one instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockChange {
    /// The clock jumps over this time.
    Skipped,
    /// The clock shows this time twice.
    Repeated,
    /// Before or after every date the calendar can hold.
    OutOfRange,
}

impl fmt::Display for ClockChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Skipped => "the clock skips this time on that day",
            Self::Repeated => "the clock shows this time twice on that day",
            Self::OutOfRange => "the date is out of range",
        })
    }
}

impl std::error::Error for ClockChange {}

impl LocalSlot {
    /// The one instant of this slot. A time that a clock change skips or repeats is refused, so a
    /// class is never quietly moved by an hour.
    pub fn instant(&self) -> Result<Timestamp, ClockChange> {
        let found = self
            .zone
            .0
            .to_ambiguous_timestamp(self.day.to_datetime(self.time));
        match found.offset() {
            AmbiguousOffset::Unambiguous { .. } => {
                found.unambiguous().map_err(|_| ClockChange::OutOfRange)
            }
            AmbiguousOffset::Gap { .. } => Err(ClockChange::Skipped),
            AmbiguousOffset::Fold { .. } => Err(ClockChange::Repeated),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const NEW_YORK: &str = "America/New_York";

    fn instant(day: Date, hour: i8, minute: i8) -> Result<String, ClockChange> {
        let slot = LocalSlot {
            day,
            time: Time::constant(hour, minute, 0, 0),
            zone: NEW_YORK.parse().unwrap(),
        };
        slot.instant().map(|at| at.to_string())
    }

    #[test]
    fn a_night_is_three_by_the_wall_or_just_after_a_skipped_hour() {
        for (zone, now, night) in [
            (
                "America/New_York",
                "2027-01-05T07:59:00Z",
                "2027-01-05T08:00:00Z",
            ),
            (
                "America/New_York",
                "2027-01-05T08:00:00Z",
                "2027-01-06T08:00:00Z",
            ),
            (
                "America/New_York",
                "2027-03-14T05:00:00Z",
                "2027-03-14T07:00:00Z",
            ),
            // Here the clock goes from two to three, and in the next one from three to four.
            (
                "Europe/Paris",
                "2027-03-27T12:00:00Z",
                "2027-03-28T01:00:00Z",
            ),
            (
                "Europe/Athens",
                "2027-03-27T12:00:00Z",
                "2027-03-28T01:00:00Z",
            ),
        ] {
            let zone: Zone = zone.parse().unwrap();
            let next = zone.next_night(now.parse().unwrap());
            assert_eq!(next, night.parse().ok(), "{now}");
        }
    }

    #[test]
    fn the_day_is_the_studios_not_utcs() {
        let late_evening = "2027-01-02T03:30:00Z".parse().unwrap();
        let day = |zone: &str| zone.parse::<Zone>().unwrap().day(late_evening);
        assert_eq!(day(NEW_YORK), date(2027, 1, 1));
        assert_eq!(day("Europe/Madrid"), date(2027, 1, 2));
    }

    #[test]
    fn a_class_keeps_its_wall_clock_time_across_a_clock_change() {
        assert_eq!(
            instant(date(2027, 3, 13), 9, 0).unwrap(),
            "2027-03-13T14:00:00Z"
        );
        assert_eq!(
            instant(date(2027, 3, 14), 9, 0).unwrap(),
            "2027-03-14T13:00:00Z"
        );
    }

    #[test]
    fn a_skipped_or_repeated_time_is_refused_by_name() {
        assert_eq!(instant(date(2027, 3, 14), 2, 30), Err(ClockChange::Skipped));
        assert_eq!(
            instant(date(2027, 11, 7), 1, 30),
            Err(ClockChange::Repeated)
        );
        assert_eq!(instant(Date::MAX, 23, 0), Err(ClockChange::OutOfRange));
    }

    #[test]
    fn a_day_starts_when_its_clock_says_so() {
        let start = |zone: &str, day| {
            let start = zone.parse::<Zone>().unwrap().start_of(day);
            start.unwrap().to_string()
        };
        assert_eq!(start(NEW_YORK, date(2027, 7, 1)), "2027-07-01T04:00:00Z");
        // The clocks of Lebanon skip from midnight to one.
        assert_eq!(
            start("Asia/Beirut", date(2027, 3, 28)),
            "2027-03-27T22:00:00Z"
        );
    }

    #[test]
    fn an_unknown_zone_is_refused() {
        assert_eq!("Miami".parse::<Zone>(), Err(UnknownZone));
    }
}
