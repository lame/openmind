//! When someone can be booked: the hours of a usual week, and the days that differ.

use jiff::ToSpan;
use jiff::civil::{Date, Time};

use crate::schedule::Day;

const DAY: u16 = 24 * 60;

/// Part of a day, by the clock on the wall. Never empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hours {
    from: u16,
    /// The end of the day is 1440.
    until: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoHours;

impl Hours {
    pub const ALL_DAY: Self = Self {
        from: 0,
        until: DAY,
    };

    /// `until` midnight is the end of the day.
    pub fn new(from: Time, until: Time) -> Result<Self, NoHours> {
        let (from, until) = (minute(from)?, minute(until)?);
        let until = if until == 0 { DAY } else { until };
        Self::of(from, until).ok_or(NoHours)
    }

    fn of(from: u16, until: u16) -> Option<Self> {
        (from < until).then_some(Self { from, until })
    }

    pub fn from(self) -> Time {
        clock(self.from)
    }

    /// Midnight when it lasts to the end of the day.
    pub fn until(self) -> Time {
        clock(self.until)
    }

    /// Whether something that begins in these hours on `day` is over when they are, by the clock at
    /// its end.
    pub(super) fn hold(self, day: Date, end: (Date, Time)) -> bool {
        let (end_day, time) = end;
        let minute = minute(time).unwrap_or(DAY);
        end_day == day && minute <= self.until
            || self.until == DAY && minute == 0 && end_day == day.saturating_add(1.days())
    }

    /// Every start that leaves enough time, from the beginning of these hours on.
    pub(super) fn starts(self, minutes: u32, every: u16) -> impl Iterator<Item = Time> {
        let last = u32::from(self.until).checked_sub(minutes);
        let starts = (self.from..self.until).step_by(usize::from(every.max(1)));
        starts
            .take_while(move |start| last.is_some_and(|last| u32::from(*start) <= last))
            .map(clock)
    }
}

/// When a line of the opening times counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenOn {
    Every(Day),
    Only(Date),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Open,
    /// Only for one day: these hours are taken out of the usual ones.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenLine {
    pub on: OpenOn,
    pub hours: Hours,
    pub opening: Opening,
}

/// The hours of a usual week, with what is added and taken out on single days.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenTimes(pub Vec<OpenLine>);

impl OpenTimes {
    /// The open hours of a day, by time. None of them touch.
    pub fn on(&self, day: Date) -> Vec<Hours> {
        let mut open = joined(self.of(day, Opening::Open));
        for closed in self.of(day, Opening::Closed) {
            open = open
                .into_iter()
                .flat_map(|one| one.without(closed))
                .collect();
        }
        open
    }

    fn of(&self, day: Date, opening: Opening) -> Vec<Hours> {
        let lines = self.0.iter().filter(|line| line.opening == opening);
        let counts = lines.filter(|line| match line.on {
            OpenOn::Every(weekday) => weekday == Day::from(day.weekday()),
            OpenOn::Only(only) => only == day,
        });
        counts.map(|line| line.hours).collect()
    }
}

impl Hours {
    fn without(self, closed: Self) -> impl Iterator<Item = Self> {
        let first = Self::of(self.from, self.until.min(closed.from));
        let second = Self::of(self.from.max(closed.until), self.until);
        [first, second].into_iter().flatten()
    }
}

fn joined(mut all: Vec<Hours>) -> Vec<Hours> {
    all.sort_by_key(|one| (one.from, one.until));
    let mut out: Vec<Hours> = Vec::with_capacity(all.len());
    for next in all {
        match out.last_mut() {
            Some(last) if next.from <= last.until => last.until = last.until.max(next.until),
            Some(_) | None => out.push(next),
        }
    }
    out
}

fn minute(time: Time) -> Result<u16, NoHours> {
    if time.second() != 0 || time.subsec_nanosecond() != 0 {
        return Err(NoHours);
    }
    let minutes = i16::from(time.hour())
        .saturating_mul(60)
        .saturating_add(i16::from(time.minute()));
    u16::try_from(minutes).map_err(|_| NoHours)
}

fn clock(minute: u16) -> Time {
    let part = |number: Option<u16>| number.and_then(|part| i8::try_from(part).ok()).unwrap_or(0);
    let hour = minute.checked_div(60).and_then(|hour| hour.checked_rem(24));
    Time::new(part(hour), part(minute.checked_rem(60)), 0, 0).unwrap_or(Time::midnight())
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};

    use super::*;

    fn hours(from: i8, until: i8) -> Hours {
        Hours::new(time(from, 0, 0, 0), time(until, 0, 0, 0)).unwrap()
    }

    fn line(on: OpenOn, hours: Hours, opening: Opening) -> OpenLine {
        OpenLine { on, hours, opening }
    }

    #[test]
    fn hours_go_to_midnight_and_are_never_empty() {
        assert_eq!(hours(18, 0).until(), Time::midnight());
        assert_eq!(hours(0, 0), Hours::ALL_DAY);
        let backwards = Hours::new(time(9, 0, 0, 0), time(8, 0, 0, 0));
        assert_eq!(backwards, Err(NoHours));
        let odd = Hours::new(time(9, 0, 5, 0), time(10, 0, 0, 0));
        assert_eq!(odd, Err(NoHours));
    }

    #[test]
    fn a_start_leaves_enough_time_before_the_end() {
        let starts = |minutes| hours(9, 11).starts(minutes, 30).collect::<Vec<_>>();
        assert_eq!(starts(90), [time(9, 0, 0, 0), time(9, 30, 0, 0)]);
        assert_eq!(starts(120), [time(9, 0, 0, 0)]);
        assert_eq!(starts(121), Vec::new());
        let late: Vec<_> = hours(23, 0).starts(60, 30).collect();
        assert_eq!(late, [time(23, 0, 0, 0)]);
    }

    #[test]
    fn single_days_add_to_the_usual_week_and_take_out_of_it() {
        // A Tuesday.
        let day = date(2027, 1, 5);
        let usual = OpenOn::Every(Day::Tuesday);
        let times = OpenTimes(vec![
            line(usual, hours(14, 18), Opening::Open),
            line(usual, hours(9, 12), Opening::Open),
            line(OpenOn::Only(day), hours(12, 13), Opening::Open),
            line(OpenOn::Only(day), hours(15, 16), Opening::Closed),
        ]);
        assert_eq!(times.on(day), [hours(9, 13), hours(14, 15), hours(16, 18)]);
        assert_eq!(times.on(date(2027, 1, 12)), [hours(9, 12), hours(14, 18)]);
        assert_eq!(times.on(date(2027, 1, 6)), Vec::new());
        let mut away = times.clone();
        let all = line(OpenOn::Only(day), Hours::ALL_DAY, Opening::Closed);
        away.0.push(all);
        assert_eq!(away.on(day), Vec::new());
    }
}
