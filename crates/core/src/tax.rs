//! Which tax rate holds on a day. A rate that changes gets a new version under the same name, and
//! what is sold goes on naming the first one. So a change can be planned.

use jiff::civil::Date;

use crate::order::TaxRate;

/// One version of a rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateDays {
    pub rate: TaxRate,
    pub from: Date,
    /// The last day it holds. A day before `from` means that it was taken back.
    pub until: Option<Date>,
}

impl RateDays {
    fn stands(&self) -> bool {
        self.until.is_none_or(|until| self.from <= until)
    }
}

/// The version that began last. Those before it do not come back when it ends.
fn begun_last(versions: &[RateDays], day: Date) -> Option<&RateDays> {
    let begun = versions
        .iter()
        .filter(|one| one.stands() && one.from <= day);
    begun.max_by_key(|one| one.from)
}

/// `NONE` on a day without any.
pub fn rate_on(versions: &[RateDays], day: Date) -> TaxRate {
    begun_last(versions, day)
        .filter(|one| one.until.is_none_or(|until| day <= until))
        .map_or(TaxRate::NONE, |one| one.rate)
}

/// Whether nothing of it is left, today or later.
pub fn is_over(versions: &[RateDays], today: Date) -> bool {
    let last = begun_last(versions, Date::MAX).and_then(|one| one.until);
    last.is_some_and(|until| until < today)
}

/// Whether a version can begin on this day without changing what was sold already.
pub fn can_begin(versions: &[RateDays], from: Date, today: Date) -> bool {
    let taken = versions.iter().any(|one| one.stands() && one.from == from);
    versions.is_empty() || (today <= from && !taken)
}

/// Whether this can become the last day of a version. What was sold today was taxed with it, and
/// one that is over stays as it was. One that has not begun is taken back with the day before it.
pub fn can_end(version: &RateDays, until: Date, today: Date) -> bool {
    let takes_back = today < version.from && until.tomorrow().is_ok_and(|day| day == version.from);
    let ends = today <= until && version.from <= until;
    let is_over = version.until.is_some_and(|until| until < today);
    (takes_back || ends) && !is_over
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn version(rate: u32, from: Date, until: Option<Date>) -> RateDays {
        RateDays {
            rate: TaxRate::new(rate).unwrap(),
            from,
            until,
        }
    }

    #[test]
    fn a_planned_version_takes_the_place_of_the_one_before_it_on_its_day() {
        let new_year = date(2027, 1, 1);
        let mut versions = [
            version(80_000, date(2020, 1, 1), None),
            version(90_000, new_year, None),
        ];
        let on = |versions: &[RateDays], day| rate_on(versions, day).get();
        assert_eq!(on(&versions, date(2019, 12, 31)), 0);
        assert_eq!(on(&versions, date(2026, 12, 31)), 80_000);
        assert_eq!(on(&versions, new_year), 90_000);
        versions[1].until = Some(date(2027, 6, 30));
        assert_eq!(on(&versions, date(2027, 6, 30)), 90_000);
        assert_eq!(on(&versions, date(2027, 7, 1)), 0);
        assert!(!is_over(&versions, date(2027, 6, 30)));
        assert!(is_over(&versions, date(2027, 7, 1)));
        // Taken back, so the first one goes on.
        versions[1].until = Some(date(2026, 12, 31));
        assert_eq!(on(&versions, date(2027, 7, 1)), 80_000);
        assert!(!is_over(&versions, date(2027, 7, 1)));
    }

    #[test]
    fn a_version_begins_no_earlier_than_today_and_once_a_day() {
        let today = date(2027, 1, 5);
        let old = version(80_000, date(2020, 1, 1), None);
        let taken_back = version(90_000, date(2027, 2, 1), Some(date(2027, 1, 31)));
        assert!(can_begin(&[], date(2020, 1, 1), today));
        assert!(!can_begin(&[old], date(2027, 1, 4), today));
        assert!(can_begin(&[old], today, today));
        assert!(!can_begin(&[version(80_000, today, None)], today, today));
        assert!(can_begin(&[old, taken_back], date(2027, 2, 1), today));
    }

    #[test]
    fn an_end_never_reaches_back_to_what_was_sold() {
        let today = date(2027, 1, 5);
        let running = version(80_000, date(2020, 1, 1), None);
        let over = version(80_000, date(2020, 1, 1), Some(date(2027, 1, 4)));
        let planned = version(80_000, date(2027, 2, 1), None);
        for (version, until, fits) in [
            (running, date(2027, 1, 4), false),
            (running, today, true),
            (over, date(2027, 12, 31), false),
            (planned, date(2027, 1, 31), true),
            (planned, date(2027, 1, 30), false),
            (planned, date(2027, 2, 1), true),
        ] {
            assert_eq!(can_end(&version, until, today), fits, "{until}");
        }
    }
}
