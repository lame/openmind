//! Time cards: the hours someone works outside of classes and the front desk, week by week.

use jiff::civil::{Date, Weekday};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Hours are written down in steps of this many minutes.
pub const STEP: u16 = 15;
/// All that a day has.
pub const DAY: u16 = 24 * 60;

const WEEK: i32 = 7;

/// Seven days from a Monday on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Week(Date);

impl Week {
    pub fn of(day: Date) -> Self {
        let back = i32::from(day.weekday().to_monday_zero_offset());
        Self(after(day, back.saturating_neg()))
    }

    /// The week that begins on this day, which must be a Monday.
    pub fn from(monday: Date) -> Option<Self> {
        (monday.weekday() == Weekday::Monday).then_some(Self(monday))
    }

    pub fn monday(self) -> Date {
        self.0
    }

    pub fn sunday(self) -> Date {
        after(self.0, 6)
    }

    pub fn has(self, day: Date) -> bool {
        Self::of(day) == self
    }
}

/// So many days later. A day that no calendar has stays the last one that it has.
pub fn after(day: Date, days: i32) -> Date {
    day.saturating_add(jiff::Span::new().days(days))
}

/// Whether one line can have this length.
pub fn is_length(minutes: u16) -> bool {
    (STEP..=DAY).contains(&minutes) && minutes.is_multiple_of(STEP)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WeekState {
    /// The person still writes in it.
    Open,
    /// It waits for a manager.
    Sent,
    /// It is right, and nobody changes it any more.
    Approved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeekStep {
    /// A line was added, changed or taken away.
    Write,
    Send,
    Approve,
    GiveBack,
}

/// What a week is after a step. `None` where the step does not fit.
pub fn stepped(state: WeekState, step: WeekStep) -> Option<WeekState> {
    match (state, step) {
        // Whoever changes a week that was sent has to send it again.
        (WeekState::Open | WeekState::Sent, WeekStep::Write)
        | (WeekState::Sent | WeekState::Approved, WeekStep::GiveBack) => Some(WeekState::Open),
        (WeekState::Open, WeekStep::Send) => Some(WeekState::Sent),
        (WeekState::Sent, WeekStep::Approve) => Some(WeekState::Approved),
        _ => None,
    }
}

/// How much someone should work in a week. Nothing means that nobody said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HourLimits {
    /// A normal week.
    #[serde(default)]
    #[schemars(range(min = 15, max = 10080))]
    pub usual_minutes: Option<u16>,
    /// More than this needs a reason.
    #[serde(default)]
    #[schemars(range(min = 15, max = 10080))]
    pub most_minutes: Option<u16>,
}

impl HourLimits {
    pub fn is_over(self, minutes: u32) -> bool {
        self.most_minutes
            .is_some_and(|most| minutes > u32::from(most))
    }

    /// A normal week is no longer than the longest one.
    pub fn is_in_order(self) -> bool {
        let both = self.usual_minutes.zip(self.most_minutes);
        both.is_none_or(|(usual, most)| usual <= most)
    }
}

/// Whether a week can be this long. Nothing means that nobody said it.
pub fn is_week(minutes: Option<u16>) -> bool {
    let longest = WEEK.unsigned_abs().saturating_mul(u32::from(DAY));
    minutes.is_none_or(|minutes| minutes >= STEP && u32::from(minutes) <= longest)
}

/// What is left to do of a task: what was planned, without what it took so far.
pub fn left(planned: Option<u16>, spent: u32) -> u32 {
    planned.map_or(0, u32::from).saturating_sub(spent)
}

/// How often the studio pays: every so many weeks, counted from a Monday.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayPeriod {
    /// The first day of any one of them.
    #[schemars(with = "String")]
    pub first_monday: Date,
    #[schemars(range(min = 1, max = 5))]
    pub weeks: u8,
}

impl PayPeriod {
    pub fn is_sound(self) -> bool {
        self.first_monday.weekday() == Weekday::Monday && (1..=5).contains(&self.weeks)
    }

    /// The first and the last day of the period that has this day.
    pub fn around(self, day: Date) -> (Date, Date) {
        let long = i32::from(self.weeks.max(1)).saturating_mul(WEEK);
        let since = day.duration_since(self.first_monday).as_hours() / 24;
        let into = since.rem_euclid(i64::from(long));
        let back = i32::try_from(into).unwrap_or(0).saturating_neg();
        let first = after(day, back);
        (first, after(first, long.saturating_sub(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn a_week_goes_from_monday_to_sunday() {
        for inside in ["2027-01-04", "2027-01-07", "2027-01-10"] {
            let week = Week::of(day(inside));
            assert_eq!(week.monday(), day("2027-01-04"));
            assert_eq!(week.sunday(), day("2027-01-10"));
            assert!(week.has(day(inside)));
        }
        assert!(!Week::of(day("2027-01-04")).has(day("2027-01-11")));
        assert_eq!(Week::from(day("2027-01-05")), None);
        assert!(Week::from(day("2027-01-04")).is_some());
    }

    #[test]
    fn a_line_is_a_number_of_quarters_and_at_most_a_day() {
        for fits in [15, 30, 105, 1440] {
            assert!(is_length(fits), "{fits}");
        }
        for not in [0, 10, 20, 1455] {
            assert!(!is_length(not), "{not}");
        }
    }

    #[test]
    fn a_week_is_sent_approved_and_given_back() {
        use WeekState::{Approved, Open, Sent};
        use WeekStep::{Approve, GiveBack, Send, Write};
        for (state, step, then) in [
            (Open, Write, Some(Open)),
            (Open, Send, Some(Sent)),
            (Open, Approve, None),
            (Open, GiveBack, None),
            (Sent, Write, Some(Open)),
            (Sent, Send, None),
            (Sent, Approve, Some(Approved)),
            (Sent, GiveBack, Some(Open)),
            (Approved, Write, None),
            (Approved, Send, None),
            (Approved, Approve, None),
            (Approved, GiveBack, Some(Open)),
        ] {
            assert_eq!(stepped(state, step), then, "{state:?} {step:?}");
        }
    }

    #[test]
    fn only_more_than_the_most_is_over() {
        let limits = HourLimits {
            usual_minutes: Some(600),
            most_minutes: Some(900),
        };
        assert!(!limits.is_over(900));
        assert!(limits.is_over(915));
        assert!(!HourLimits::default().is_over(10_000));
        assert!(limits.is_in_order());
        let turned = HourLimits {
            usual_minutes: Some(901),
            ..limits
        };
        assert!(!turned.is_in_order());
        for (minutes, fits) in [
            (None, true),
            (Some(0), false),
            (Some(10_080), true),
            (Some(10_081), false),
        ] {
            assert_eq!(is_week(minutes), fits, "{minutes:?}");
        }
    }

    #[test]
    fn what_took_longer_than_planned_has_nothing_left() {
        assert_eq!(left(Some(120), 45), 75);
        assert_eq!(left(Some(120), 200), 0);
        assert_eq!(left(None, 0), 0);
    }

    #[test]
    fn pay_periods_follow_each_other_in_both_directions() {
        let period = PayPeriod {
            first_monday: day("2027-01-04"),
            weeks: 2,
        };
        assert!(period.is_sound());
        for (inside, first, last) in [
            ("2027-01-04", "2027-01-04", "2027-01-17"),
            ("2027-01-17", "2027-01-04", "2027-01-17"),
            ("2027-01-18", "2027-01-18", "2027-01-31"),
            ("2027-01-03", "2026-12-21", "2027-01-03"),
        ] {
            assert_eq!(period.around(day(inside)), (day(first), day(last)));
        }
        let tuesday = PayPeriod {
            first_monday: day("2027-01-05"),
            ..period
        };
        assert!(!tuesday.is_sound());
        assert!(!PayPeriod { weeks: 0, ..period }.is_sound());
    }
}
