//! When things are held: one time, and the rule of a series such as "Tuesdays and Thursdays at 9:30".

use jiff::civil::{Date, Time, Weekday};
use jiff::{SignedDuration, Timestamp, ToSpan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::zone::{ClockChange, LocalSlot, Zone};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// Only staff see it.
    Draft,
    Open,
    Cancelled,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Day {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Day {
    pub const ALL: [Self; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    fn bit(self) -> u8 {
        match self {
            Self::Monday => 1,
            Self::Tuesday => 2,
            Self::Wednesday => 4,
            Self::Thursday => 8,
            Self::Friday => 16,
            Self::Saturday => 32,
            Self::Sunday => 64,
        }
    }
}

impl From<Weekday> for Day {
    fn from(day: Weekday) -> Self {
        match day {
            Weekday::Monday => Self::Monday,
            Weekday::Tuesday => Self::Tuesday,
            Weekday::Wednesday => Self::Wednesday,
            Weekday::Thursday => Self::Thursday,
            Weekday::Friday => Self::Friday,
            Weekday::Saturday => Self::Saturday,
            Weekday::Sunday => Self::Sunday,
        }
    }
}

/// Some days of the week, never none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Days(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoDays;

impl Days {
    pub fn of(days: &[Day]) -> Result<Self, NoDays> {
        let bits = days.iter().fold(0, |bits, day| bits | day.bit());
        Self::from_bits(bits)
    }

    /// Bit 0 is Monday.
    pub fn from_bits(bits: u8) -> Result<Self, NoDays> {
        (1..=127)
            .contains(&bits)
            .then_some(Self(bits))
            .ok_or(NoDays)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn has(self, day: Day) -> bool {
        self.0 & day.bit() != 0
    }

    pub fn list(self) -> Vec<Day> {
        Day::ALL.into_iter().filter(|day| self.has(*day)).collect()
    }

    /// The same days, moved by so many days of the week, around Sunday and back.
    #[must_use]
    pub fn shifted(self, by: i32) -> Self {
        let bits = Day::ALL.into_iter().zip(0_u8..);
        let bits = bits.filter(|(day, _)| self.has(*day));
        let bits = bits.fold(0_u8, |bits, (_, at)| {
            let day = Day::ALL.get(usize::from(moved_day(at, by)));
            let bit = day.map_or(0, |day| day.bit());
            bits | bit
        });
        Self(bits)
    }
}

/// Which day of the week a day moves to, counting from Monday.
fn moved_day(at: u8, by: i32) -> u8 {
    let from = i32::from(at);
    let moved = from
        .checked_add(by)
        .and_then(|day| day.checked_rem_euclid(7));
    let moved = moved.and_then(|day| u8::try_from(day).ok());
    moved.unwrap_or(at)
}

/// One time that something is held: what the clock on the wall shows, and when that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub day: Date,
    pub time: Time,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

impl Slot {
    /// The slot that begins at this moment.
    pub fn at(zone: &Zone, starts_at: Timestamp, minutes: u32) -> Self {
        let long = SignedDuration::from_mins(i64::from(minutes));
        Self {
            day: zone.day(starts_at),
            time: zone.time(starts_at),
            starts_at,
            ends_at: starts_at.checked_add(long).unwrap_or(Timestamp::MAX),
        }
    }
}

/// The slot of a day. A time that the clock skips or shows twice on that day is refused.
pub fn slot(zone: &Zone, day: Date, time: Time, minutes: u32) -> Result<Slot, ClockChange> {
    let local = LocalSlot {
        day,
        time,
        zone: zone.clone(),
    };
    let starts_at = local.instant()?;
    let long = SignedDuration::from_mins(i64::from(minutes));
    let ends_at = starts_at
        .checked_add(long)
        .map_err(|_| ClockChange::OutOfRange)?;
    Ok(Slot {
        day,
        time,
        starts_at,
        ends_at,
    })
}

/// When a series is held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub days: Days,
    /// 1 is every week. Weeks are counted from the week of the first day, and begin on Monday.
    pub every_weeks: u8,
    pub time: Time,
    pub from_on: Date,
    /// The last day it can be held. `None`: until someone ends it.
    pub until_on: Option<Date>,
}

impl Rule {
    /// The days it is held from `from` to `to`, both included.
    pub fn days_between(&self, from: Date, to: Date) -> Vec<Date> {
        let from = from.max(self.from_on);
        let to = self.until_on.map_or(to, |until| until.min(to));
        from.series(1.days())
            .take_while(|day| *day <= to)
            .filter(|day| self.is_held(*day))
            .collect()
    }

    fn is_held(&self, day: Date) -> bool {
        let weeks = monday(self.from_on)
            .duration_until(monday(day))
            .as_hours()
            .checked_div(24 * 7);
        let in_turn = weeks.and_then(|weeks| weeks.checked_rem(i64::from(self.every_weeks)));
        in_turn == Some(0) && self.days.has(day.weekday().into())
    }

    /// The first day after moving by `by` that the moved rule does not hold, from `from` to `to`.
    pub fn first_lost(&self, moved: &Rule, (from, to): (Date, Date), by: i32) -> Option<Date> {
        self.days_between(from, to)
            .into_iter()
            .map(|day| day.saturating_add(by.days()))
            .find(|day| moved.days_between(*day, *day).is_empty())
    }
}

fn monday(day: Date) -> Date {
    let since = i64::from(day.weekday().to_monday_zero_offset());
    day.saturating_sub(since.days())
}

/// What a person changed on one session of a series, so the series no longer does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed(u8);

impl Changed {
    pub const TIME: Self = Self(1);
    pub const ROOM: Self = Self(2);
    pub const INSTRUCTOR: Self = Self(4);
    pub const PLACES: Self = Self(8);

    pub fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn has(self, what: Self) -> bool {
        self.0 & what.0 != 0
    }

    #[must_use]
    pub fn and(self, what: Self, is_so: bool) -> Self {
        if is_so { Self(self.0 | what.0) } else { self }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};
    use proptest::prelude::*;

    use super::*;

    fn rule(days: &[Day], every_weeks: u8) -> Rule {
        Rule {
            days: Days::of(days).unwrap(),
            every_weeks,
            time: time(9, 30, 0, 0),
            from_on: date(2027, 1, 6),
            until_on: None,
        }
    }

    #[test]
    fn a_series_is_held_on_its_days_from_the_first_one_on() {
        let rule = rule(&[Day::Tuesday, Day::Thursday], 1);
        let days = rule.days_between(date(2027, 1, 1), date(2027, 1, 14));
        assert_eq!(
            days,
            [date(2027, 1, 7), date(2027, 1, 12), date(2027, 1, 14)]
        );
        let ended = Rule {
            until_on: Some(date(2027, 1, 12)),
            ..rule
        };
        let days = ended.days_between(date(2027, 1, 12), date(2027, 2, 14));
        assert_eq!(days, [date(2027, 1, 12)]);
    }

    #[test]
    fn every_second_week_counts_weeks_from_monday() {
        // The first day is a Wednesday. The Tuesday after it is in the second week.
        let rule = rule(&[Day::Tuesday, Day::Friday], 2);
        let days = rule.days_between(date(2027, 1, 1), date(2027, 1, 31));
        assert_eq!(
            days,
            [date(2027, 1, 8), date(2027, 1, 19), date(2027, 1, 22)]
        );
    }

    #[test]
    fn where_a_look_begins_does_not_change_the_days() {
        proptest!(|(bits in 1_u8..=127, every in 1_u8..=8, cut in 0_i64..200)| {
            let rule = Rule { days: Days::from_bits(bits).unwrap(), ..rule(&[Day::Monday], every) };
            let (first, last) = (date(2027, 1, 1), date(2027, 7, 31));
            let middle = first.saturating_add(cut.days());
            let mut parts = rule.days_between(first, middle);
            parts.extend(rule.days_between(middle.tomorrow().unwrap(), last));
            prop_assert_eq!(parts, rule.days_between(first, last));
        });
    }

    #[test]
    fn a_class_keeps_its_time_on_the_wall_when_the_clocks_change() {
        let zone: Zone = "America/New_York".parse().unwrap();
        let at = |day| slot(&zone, day, time(9, 30, 0, 0), 60).unwrap();
        let (before, after) = (at(date(2027, 3, 13)), at(date(2027, 3, 14)));
        assert_eq!(before.starts_at.to_string(), "2027-03-13T14:30:00Z");
        assert_eq!(after.starts_at.to_string(), "2027-03-14T13:30:00Z");
        assert_eq!(after.ends_at.to_string(), "2027-03-14T14:30:00Z");
        let skipped = slot(&zone, date(2027, 3, 14), time(2, 30, 0, 0), 60);
        assert_eq!(skipped, Err(ClockChange::Skipped));
        // It lasts an hour, whatever the clock does meanwhile.
        let across = slot(&zone, date(2027, 3, 14), time(1, 30, 0, 0), 60).unwrap();
        assert_eq!(across.ends_at.to_string(), "2027-03-14T07:30:00Z");
    }

    #[test]
    fn days_of_the_week_are_kept_as_bits_from_monday() {
        let days = Days::of(&[Day::Sunday, Day::Monday, Day::Monday]).unwrap();
        assert_eq!(days.bits(), 65);
        assert_eq!(days.list(), [Day::Monday, Day::Sunday]);
        assert_eq!(Days::of(&[]), Err(NoDays));
        assert_eq!(Days::from_bits(128), Err(NoDays));
    }

    #[test]
    fn what_a_person_changed_adds_up() {
        let changed = Changed::default()
            .and(Changed::ROOM, true)
            .and(Changed::TIME, false)
            .and(Changed::PLACES, true);
        assert!(changed.has(Changed::ROOM) && changed.has(Changed::PLACES));
        assert!(!changed.has(Changed::TIME) && !changed.has(Changed::INSTRUCTOR));
        assert_eq!(Changed::from_bits(changed.bits()), changed);
    }

    #[test]
    fn days_move_around_the_week_and_back() {
        let days = Days::of(&[Day::Monday, Day::Friday, Day::Sunday]).unwrap();
        assert_eq!(
            days.shifted(1).list(),
            [Day::Monday, Day::Tuesday, Day::Saturday]
        );
        assert_eq!(
            days.shifted(-1).list(),
            [Day::Thursday, Day::Saturday, Day::Sunday]
        );
        assert_eq!(days.shifted(7), days);
        assert_eq!(days.shifted(-13), days.shifted(1));
        let all = Days::from_bits(127).unwrap();
        assert_eq!(all.shifted(3), all);
    }

    #[test]
    fn a_week_of_days_moved_then_moved_back_is_the_same() {
        proptest!(|(bits in 1_u8..=127, by in -20_i32..=20)| {
            let days = Days::from_bits(bits).unwrap();
            let back = by.checked_neg().unwrap();
            prop_assert_eq!(days.shifted(by).shifted(back), days);
            prop_assert_eq!(
                days.shifted(by).bits().count_ones(),
                days.bits().count_ones()
            );
        });
    }

    #[test]
    fn a_weekly_rule_that_moves_never_loses_a_day() {
        proptest!(|(bits in 1_u8..=127, by in -6_i32..=6)| {
            let old = Rule {
                days: Days::from_bits(bits).unwrap(),
                ..rule(&[Day::Monday], 1)
            };
            let moved = Rule {
                days: old.days.shifted(by),
                from_on: old.from_on.saturating_add(by.days()),
                ..old.clone()
            };
            let days = (old.from_on, old.from_on.saturating_add(150.days()));
            prop_assert_eq!(old.first_lost(&moved, days, by), None);
        });
    }

    #[test]
    fn a_move_that_finds_no_day_says_which() {
        let old = rule(&[Day::Saturday, Day::Sunday], 2);
        let moved = Rule {
            days: old.days.shifted(1),
            from_on: date(2027, 1, 10),
            ..old.clone()
        };
        let days = (date(2027, 1, 9), date(2027, 2, 28));
        assert_eq!(old.first_lost(&moved, days, 1), Some(date(2027, 1, 11)));
    }
}
