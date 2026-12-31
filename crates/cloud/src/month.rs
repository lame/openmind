//! A month of the year, as `YYYY-MM` text.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month {
    year: i16,
    month: i8,
}

impl Month {
    pub fn parse(text: &str) -> Option<Self> {
        let (year, month) = text.split_once('-')?;
        let is_shape = year.len() == 4
            && month.len() == 2
            && year.bytes().all(|byte| byte.is_ascii_digit())
            && month.bytes().all(|byte| byte.is_ascii_digit());
        if !is_shape {
            return None;
        }
        let year = year.parse().ok()?;
        let month = month.parse().ok()?;
        let _ = Date::new(year, month, 1).ok()?;
        Some(Self { year, month })
    }

    pub fn of(day: Date) -> Self {
        Self {
            year: day.year(),
            month: day.month(),
        }
    }

    pub fn text(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    pub fn first(self) -> Date {
        Date::new(self.year, self.month, 1).unwrap_or(Date::MIN)
    }

    pub fn last(self) -> Date {
        self.first().last_of_month()
    }

    #[must_use]
    pub fn next(self) -> Self {
        if self.month == 12 {
            Self {
                year: self.year.checked_add(1).unwrap_or(self.year),
                month: 1,
            }
        } else {
            Self {
                year: self.year,
                month: self.month.checked_add(1).unwrap_or(self.month),
            }
        }
    }

    pub fn days(self) -> Vec<Date> {
        let last = self.last();
        let mut days = Vec::new();
        let mut day = self.first();
        while day <= last {
            days.push(day);
            let Some(next) = day.tomorrow().ok() else {
                break;
            };
            day = next;
        }
        days
    }

    pub fn starts_at(self) -> Timestamp {
        midnight(self.first())
    }

    pub fn ends_at(self) -> Timestamp {
        midnight(self.next().first())
    }
}

pub fn midnight(day: Date) -> Timestamp {
    let moment = day.to_datetime(Time::midnight());
    TimeZone::UTC.to_timestamp(moment).unwrap_or(Timestamp::MIN)
}

pub fn today_utc(now: Timestamp) -> Date {
    TimeZone::UTC.to_datetime(now).date()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn reads_months_and_walks_their_days() {
        let month = Month::parse("2027-02").unwrap();
        assert_eq!(month.text(), "2027-02");
        assert_eq!(month.first(), date(2027, 2, 1));
        assert_eq!(month.last(), date(2027, 2, 28));
        assert_eq!(month.days().len(), 28);
        assert_eq!(month.next().text(), "2027-03");
        assert_eq!(Month::parse("2027-12").unwrap().next().text(), "2028-01");
        for bad in [
            "", "2027", "2027-13", "2027-00", "2027-1", "2027-1-1", "abcd-01",
        ] {
            assert_eq!(Month::parse(bad), None, "{bad}");
        }
    }
}
