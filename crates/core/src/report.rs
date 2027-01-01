//! What reports count, and how one stretch of days is held against another.

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::{Span, Unit};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Someone came back if they came again on a later day, at most this many days after their first.
pub const COMES_BACK_WITHIN: i32 = 30;
const LONGEST: i32 = 366;
const LONGEST_PART: i32 = 31;

/// Some days in a row. Both ends count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Days {
    from: Date,
    until: Date,
}

impl Days {
    /// At least one day, and at most a year.
    pub fn new(from: Date, until: Date) -> Option<Self> {
        let days = days_between(from, until)?;
        (0..LONGEST).contains(&days).then_some(Self { from, until })
    }

    pub fn from(self) -> Date {
        self.from
    }

    pub fn until(self) -> Date {
        self.until
    }

    /// The days to hold these against. For days from the first of a month on, the same days as many
    /// months earlier, so December is held against November and a year against the year before. For
    /// any others, as many days right before them.
    pub fn before(self) -> Option<Self> {
        let earlier = if self.from.day() == 1 {
            self.months_before()
        } else {
            let length = days_between(self.from, self.until)?.checked_add(1)?;
            let back = Span::new().try_days(length).ok()?;
            let [from, until] = [self.from, self.until].map(|day| day.checked_sub(back).ok());
            from.zip(until)
        };
        earlier.map(|(from, until)| Self { from, until })
    }

    fn months_before(self) -> Option<(Date, Date)> {
        let begun = months_between(self.from, self.until)?.checked_add(1)?;
        let back = Span::new().try_months(begun).ok()?;
        let from = self.from.checked_sub(back).ok()?;
        let until = self.until.checked_sub(back).ok()?;
        let is_whole = self.until == self.until.last_of_month();
        Some((
            from,
            if is_whole {
                until.last_of_month()
            } else {
                until
            },
        ))
    }
}

/// Some days that are read in one go, and how much there is to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub days: Days,
    pub size: u32,
}

/// Cuts days into parts of at most `most`, by how much there is on each day. A busier day is a part of
/// its own, and none is longer than a month.
pub fn cut(from: Date, until: Date, busy: &BTreeMap<Date, u32>, most: u32) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut day = Some(from).filter(|from| *from <= until);
    while let Some(this) = day {
        let size = busy.get(&this).copied().unwrap_or_default();
        let last = parts.last_mut().filter(|part| part.takes(this, size, most));
        if let Some(part) = last {
            part.days.until = this;
            part.size = part.size.saturating_add(size);
        } else {
            let (from, until) = (this, this);
            let days = Days { from, until };
            parts.push(Part { days, size });
        }
        day = this.tomorrow().ok().filter(|next| *next <= until);
    }
    parts
}

impl Part {
    fn takes(&self, day: Date, size: u32, most: u32) -> bool {
        self.size.saturating_add(size) <= most
            && days_between(self.days.from, day).is_some_and(|days| days < LONGEST_PART)
    }
}

fn days_between(from: Date, until: Date) -> Option<i32> {
    let span = from.until((Unit::Day, until)).ok()?;
    Some(span.get_days())
}

fn months_between(from: Date, until: Date) -> Option<i32> {
    let span = from.until((Unit::Month, until)).ok()?;
    Some(span.get_months())
}

/// The last day on which this person can still come back.
pub fn last_chance(first: Date) -> Option<Date> {
    let within = Span::new().try_days(COMES_BACK_WITHIN).ok()?;
    first.checked_add(within).ok()
}

/// How many of `all` these are, of a hundred, rounded. `None` without any.
pub fn percent(some: u32, all: u32) -> Option<u32> {
    let twice = u64::from(all).checked_mul(2)?;
    let some = u64::from(some).checked_mul(200)?;
    let rounded = some.checked_add(u64::from(all))?.checked_div(twice)?;
    u32::try_from(rounded).ok()
}

/// What happened in the sessions of some days that are over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceCounts {
    /// Classes and course times that took place.
    pub classes: u32,
    /// Private sessions that took place.
    pub private_sessions: u32,
    /// Places that these classes had, in the room and online.
    pub places: u32,
    /// Visits to these classes. The same client counts each time.
    pub class_visits: u32,
    /// Visits to the private sessions.
    pub private_visits: u32,
    /// Clients who had a place, did not cancel and did not come.
    pub no_shows: u32,
    /// Places that were cancelled after the time for free cancelling was over.
    pub late_cancels: u32,
    /// Bookings of the last day that nobody has marked yet. They are in no other number.
    pub not_marked: u32,
    /// Classes that the studio called off.
    pub called_off: u32,
}

impl AttendanceCounts {
    #[must_use]
    pub fn plus(self, more: Self) -> Self {
        Self {
            classes: self.classes.saturating_add(more.classes),
            private_sessions: self.private_sessions.saturating_add(more.private_sessions),
            places: self.places.saturating_add(more.places),
            class_visits: self.class_visits.saturating_add(more.class_visits),
            private_visits: self.private_visits.saturating_add(more.private_visits),
            no_shows: self.no_shows.saturating_add(more.no_shows),
            late_cancels: self.late_cancels.saturating_add(more.late_cancels),
            not_marked: self.not_marked.saturating_add(more.not_marked),
            called_off: self.called_off.saturating_add(more.called_off),
        }
    }

    /// How many of a hundred places in classes were used.
    pub fn filled(&self) -> Option<u32> {
        percent(self.class_visits, self.places)
    }
}

/// Clients whose first visit was in some days, and what became of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstVisitCounts {
    /// Clients who came for the first time in their life, to any studio of the company.
    pub new_clients: u32,
    /// Those who came again on a later day, within 30 days.
    pub came_back: u32,
    /// Those who have not come again, and whose 30 days are not over yet.
    pub still_open: u32,
}

impl FirstVisitCounts {
    #[must_use]
    pub fn plus(self, more: Self) -> Self {
        Self {
            new_clients: self.new_clients.saturating_add(more.new_clients),
            came_back: self.came_back.saturating_add(more.came_back),
            still_open: self.still_open.saturating_add(more.still_open),
        }
    }

    /// How many of a hundred came back, among those of whom it is known.
    pub fn returned(&self) -> Option<u32> {
        percent(
            self.came_back,
            self.new_clients.saturating_sub(self.still_open),
        )
    }
}

/// A number of a report that has people behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PeopleBehind {
    /// Those who came to a class or a private session.
    Visits,
    ClassVisits,
    PrivateVisits,
    NoShows,
    LateCancels,
    NewClients,
    CameBack,
    /// New clients who did not come again within 30 days.
    DidNotComeBack,
    /// New clients who have not come again, and still have time to.
    StillOpen,
    MembersJoined,
    MembersLeft,
    /// Whose last pass ended, with nothing that lasted longer.
    PassEnded,
}

/// A number of the sales that has orders behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SalesBehind {
    Sold,
    Discounts,
    GiftCards,
    Tips,
    Refunded,
}

/// How often someone gets the numbers by email.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Every {
    Week,
    Month,
}

impl Every {
    /// The last whole week, from Monday to Sunday, or the last whole month before this day.
    pub fn last(self, today: Date) -> Option<Days> {
        let until = match self {
            Self::Week => {
                let since_sunday = today.weekday().to_monday_one_offset();
                today.checked_sub(Span::new().try_days(since_sunday).ok()?)
            }
            Self::Month => today.first_of_month().yesterday(),
        };
        let until = until.ok()?;
        let from = match self {
            Self::Week => until.checked_sub(Span::new().days(6)).ok()?,
            Self::Month => until.first_of_month(),
        };
        Days::new(from, until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn before(from: Date, until: Date) -> (Date, Date) {
        let earlier = Days::new(from, until).unwrap().before().unwrap();
        (earlier.from(), earlier.until())
    }

    #[test]
    fn a_month_is_held_against_the_month_before_and_a_year_against_its_year() {
        for (from, until, earlier) in [
            // A whole month, though February is shorter.
            (
                date(2027, 3, 1),
                date(2027, 3, 31),
                (date(2027, 2, 1), date(2027, 2, 28)),
            ),
            (
                date(2027, 2, 1),
                date(2027, 2, 28),
                (date(2027, 1, 1), date(2027, 1, 31)),
            ),
            (
                date(2027, 1, 1),
                date(2027, 12, 31),
                (date(2026, 1, 1), date(2026, 12, 31)),
            ),
            // A month that is not over, against as much of the one before.
            (
                date(2027, 3, 1),
                date(2027, 3, 12),
                (date(2027, 2, 1), date(2027, 2, 12)),
            ),
            (
                date(2027, 3, 1),
                date(2027, 3, 30),
                (date(2027, 2, 1), date(2027, 2, 28)),
            ),
            (
                date(2027, 1, 1),
                date(2027, 3, 12),
                (date(2026, 10, 1), date(2026, 12, 12)),
            ),
            // Any other days.
            (
                date(2027, 1, 4),
                date(2027, 1, 10),
                (date(2026, 12, 28), date(2027, 1, 3)),
            ),
            (
                date(2027, 1, 5),
                date(2027, 1, 5),
                (date(2027, 1, 4), date(2027, 1, 4)),
            ),
        ] {
            assert_eq!(before(from, until), earlier, "{from} to {until}");
        }
    }

    #[test]
    fn a_report_covers_a_day_to_a_year() {
        let first = date(2028, 1, 1);
        assert!(Days::new(first, first).is_some());
        assert!(Days::new(first, date(2028, 12, 31)).is_some(), "leap year");
        assert_eq!(Days::new(first, date(2029, 1, 1)), None);
        assert_eq!(Days::new(first, date(2027, 12, 31)), None);
        assert_eq!(Days::new(Date::MIN, Date::MAX), None);
        assert_eq!(Days::new(Date::MIN, Date::MIN).unwrap().before(), None);
    }

    #[test]
    fn days_are_cut_where_there_is_much_and_none_is_lost() {
        let day = |day| date(2027, 1, day);
        let busy = BTreeMap::from([
            (day(2), 6),
            (day(3), 4),
            (day(4), 1),
            (day(6), 50),
            (day(7), 1),
        ]);
        let parts = cut(day(1), day(9), &busy, 10);
        let parts: Vec<_> = parts
            .iter()
            .map(|part| (part.days.from().day(), part.days.until().day(), part.size))
            .collect();
        assert_eq!(parts, [(1, 3, 10), (4, 5, 1), (6, 6, 50), (7, 9, 1)]);
        let quiet = cut(date(2027, 1, 1), date(2027, 12, 31), &BTreeMap::new(), 10);
        assert_eq!(quiet.len(), 12);
        for pair in quiet.windows(2) {
            assert_eq!(
                pair[0].days.until().tomorrow().unwrap(),
                pair[1].days.from()
            );
        }
        assert_eq!(quiet[11].days.until(), date(2027, 12, 31));
        assert_eq!(cut(day(2), day(1), &busy, 10), []);
        assert_eq!(cut(Date::MAX, Date::MAX, &busy, 10).len(), 1);
    }

    #[test]
    fn a_share_is_rounded_and_there_is_none_of_nothing() {
        for (some, all, expected) in [
            (0, 0, None),
            (0, 3, Some(0)),
            (1, 3, Some(33)),
            (2, 3, Some(67)),
            (1, 200, Some(1)),
            (3, 2, Some(150)),
            (u32::MAX, u32::MAX, Some(100)),
        ] {
            assert_eq!(percent(some, all), expected, "{some} of {all}");
        }
    }

    #[test]
    fn whoever_still_has_time_is_not_counted_against_the_studio() {
        let counts = FirstVisitCounts {
            new_clients: 10,
            came_back: 3,
            still_open: 4,
        };
        assert_eq!(counts.returned(), Some(50));
        assert_eq!(counts.plus(counts).returned(), Some(50));
        assert_eq!(last_chance(date(2027, 1, 1)), Some(date(2027, 1, 31)));
    }

    #[test]
    fn only_places_in_classes_are_filled() {
        let counts = AttendanceCounts {
            places: 20,
            class_visits: 15,
            private_visits: 40,
            ..AttendanceCounts::default()
        };
        assert_eq!(counts.filled(), Some(75));
        assert_eq!(counts.plus(counts).filled(), Some(75));
        assert_eq!(AttendanceCounts::default().filled(), None);
    }

    #[test]
    fn an_email_is_about_the_last_whole_week_or_month() {
        let last = |every: Every, today| {
            let days = every.last(today).unwrap();
            (days.from(), days.until())
        };
        let week = (date(2027, 1, 4), date(2027, 1, 10));
        assert_eq!(last(Every::Week, date(2027, 1, 11)), week, "a Monday");
        assert_eq!(last(Every::Week, date(2027, 1, 17)), week, "a Sunday");
        let month = (date(2027, 2, 1), date(2027, 2, 28));
        assert_eq!(last(Every::Month, date(2027, 3, 1)), month);
        assert_eq!(last(Every::Month, date(2027, 3, 31)), month);
    }
}
