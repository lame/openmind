//! Calendar days and studio time. A day is a [`jiff::civil::Date`], which has no time zone.

use jiff::civil::{Date, Time};
use jiff::{Error, Timestamp, tz::TimeZone};

/// The calendar day of an instant on a studio's own clock. `zone` is an IANA name, such as
/// `America/New_York`.
pub fn day_in(zone: &str, now: Timestamp) -> Result<Date, Error> {
    Ok(now.in_tz(zone)?.date())
}

/// The instant a studio's clock shows `time` on `day`.
///
/// A time that a clock change skips or repeats is refused, so a class is never quietly moved
/// by an hour.
pub fn instant_in(zone: &str, day: Date, time: Time) -> Result<Timestamp, Error> {
    TimeZone::get(zone)?
        .to_ambiguous_timestamp(day.to_datetime(time))
        .unambiguous()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, time};

    const NEW_YORK: &str = "America/New_York";

    #[test]
    fn the_day_is_the_studios_not_utcs() {
        let late_evening: Timestamp = "2027-01-02T03:30:00Z".parse().unwrap();
        assert_eq!(day_in(NEW_YORK, late_evening).unwrap(), date(2027, 1, 1));
        assert_eq!(
            day_in("Europe/Madrid", late_evening).unwrap(),
            date(2027, 1, 2)
        );
    }

    #[test]
    fn a_class_keeps_its_wall_clock_time_across_a_clock_change() {
        let nine = time(9, 0, 0, 0);
        let before = instant_in(NEW_YORK, date(2027, 3, 13), nine).unwrap();
        let after = instant_in(NEW_YORK, date(2027, 3, 14), nine).unwrap();
        assert_eq!(before.to_string(), "2027-03-13T14:00:00Z");
        assert_eq!(after.to_string(), "2027-03-14T13:00:00Z");
    }

    #[test]
    fn a_skipped_or_repeated_time_is_refused() {
        assert!(instant_in(NEW_YORK, date(2027, 3, 14), time(2, 30, 0, 0)).is_err());
        assert!(instant_in(NEW_YORK, date(2027, 11, 7), time(1, 30, 0, 0)).is_err());
    }

    #[test]
    fn an_unknown_zone_is_refused() {
        assert!(day_in("Miami", Timestamp::UNIX_EPOCH).is_err());
    }
}
