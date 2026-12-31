//! Reading daily use from the providers, and storing what operators send.

use std::collections::BTreeSet;
use std::fmt;

use async_trait::async_trait;
use jiff::Timestamp;
use jiff::ToSpan;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use openmind_ports::ambient::Clock;
use openmind_ports::database::Database;

use crate::book::{Book, BookFault};
use crate::invoice::Meter;
use crate::month::today_utc;
use crate::run::{HostFault, Hosted};

const AFTER_HOUR: i8 = 3;
const CATCH_UP_AT_MOST: usize = 7;
/// Cloudflare tells the size of a bucket for 31 days back, so the first of 31 would be cut.
pub(crate) const UNREAD_DAYS_BEFORE: u32 = 30;
pub(crate) const PROVIDER_METERS: [Meter; 2] = [Meter::Requests, Meter::FileMb];

/// Daily use of some instances on one UTC day.
#[async_trait(?Send)]
pub trait Meters {
    async fn day(
        &self,
        instances: &[(String, String)],
        on: Date,
    ) -> Hosted<Vec<(String, Meter, u64)>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageFault {
    Book(BookFault),
    Host(HostFault),
}

impl fmt::Display for UsageFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Book(fault) => fault.fmt(f),
            Self::Host(_) => f.write_str("the meters did not answer"),
        }
    }
}

impl std::error::Error for UsageFault {}

impl From<BookFault> for UsageFault {
    fn from(fault: BookFault) -> Self {
        Self::Book(fault)
    }
}

impl From<HostFault> for UsageFault {
    fn from(fault: HostFault) -> Self {
        Self::Host(fault)
    }
}

fn is_after_three(now: Timestamp) -> bool {
    TimeZone::UTC.to_datetime(now).time().hour() >= AFTER_HOUR
}

/// Yesterday and the day before, and the oldest unread days of the last month, at most seven.
pub fn days_to_read(today: Date, last_run: Option<Date>, unread_days: &[Date]) -> Vec<Date> {
    if last_run == Some(today) {
        return Vec::new();
    }
    let yesterday = today.yesterday().unwrap_or(today);
    let day_before = yesterday.yesterday().unwrap_or(yesterday);
    let mut days = BTreeSet::new();
    days.insert(day_before);
    days.insert(yesterday);
    let earliest = today
        .checked_sub(i64::from(UNREAD_DAYS_BEFORE).days())
        .unwrap_or(Date::MIN);
    let mut unread: Vec<Date> = unread_days
        .iter()
        .copied()
        .filter(|day| *day >= earliest && *day < today)
        .collect();
    unread.sort();
    unread.dedup();
    let mut added = 0_usize;
    for day in unread {
        if added >= CATCH_UP_AT_MOST {
            break;
        }
        if days.insert(day) {
            added = added.saturating_add(1);
        }
    }
    days.into_iter().collect()
}

fn with_zeros(
    instances: &[crate::book::UsageInstance],
    rows: Vec<(String, Meter, u64)>,
) -> Vec<(String, Meter, u64)> {
    let mut found: Vec<(String, Meter, u64)> = Vec::new();
    for instance in instances {
        for meter in PROVIDER_METERS {
            let amount = rows
                .iter()
                .find(|(script, other, _)| *script == instance.script && *other == meter)
                .map_or(0, |(_, _, amount)| *amount);
            found.push((instance.instance_id.clone(), meter, amount));
        }
    }
    for (script, meter, amount) in rows {
        let is_known = instances.iter().find(|one| one.script == script);
        let is_provider = PROVIDER_METERS.contains(&meter);
        if let Some(instance) = is_known
            && !is_provider
        {
            found.push((instance.instance_id.clone(), meter, amount));
        }
    }
    found
}

/// Reads the use of `days_to_read` after 03:00 UTC, once a day. A day that faults stops no other
/// day, but the next sweep then reads again.
pub async fn read_usage<D: Database>(
    book: &Book<D>,
    meters: &dyn Meters,
    clock: &dyn Clock,
) -> Result<(), UsageFault> {
    let now = clock.now();
    if !is_after_three(now) {
        return Ok(());
    }
    let today = today_utc(now);
    let last_run = book.sweep_day("usage")?;
    if last_run == Some(today) {
        return Ok(());
    }
    let unread = book.unread_days(today)?;
    let mut fault = None;
    for day in days_to_read(today, last_run, &unread) {
        if let Err(new) = read_day(book, meters, day).await {
            fault = fault.or(Some(new));
        }
    }
    if let Some(fault) = fault {
        return Err(fault);
    }
    book.mark_sweep_day("usage", today)?;
    Ok(())
}

async fn read_day<D: Database>(
    book: &Book<D>,
    meters: &dyn Meters,
    day: Date,
) -> Result<(), UsageFault> {
    let instances = book.usage_instances(day)?;
    if instances.is_empty() {
        return Ok(());
    }
    let pairs: Vec<(String, String)> = instances
        .iter()
        .map(|one| (one.script.clone(), one.bucket.clone()))
        .collect();
    let rows = meters.day(&pairs, day).await?;
    book.write_usage_day(day, &with_zeros(&instances, rows))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_gap_in_the_middle_is_filled_after_yesterday_and_the_day_before() {
        let today = date(2027, 1, 20);
        let unread = [date(2027, 1, 10), date(2027, 1, 12)];
        assert_eq!(
            days_to_read(today, None, &unread),
            [
                date(2027, 1, 10),
                date(2027, 1, 12),
                date(2027, 1, 18),
                date(2027, 1, 19)
            ]
        );
    }

    #[test]
    fn ten_unread_days_need_two_runs_and_a_future_day_changes_nothing() {
        let today = date(2027, 1, 25);
        let unread: Vec<_> = (4..=13).map(|day| date(2027, 1, day)).collect();
        let mut with_future = unread.clone();
        with_future.push(date(2027, 2, 2));
        with_future.push(date(2026, 11, 1));
        let first = days_to_read(today, None, &with_future);
        let caught: Vec<_> = first
            .iter()
            .copied()
            .filter(|day| unread.contains(day))
            .collect();
        assert_eq!(caught, unread[..CATCH_UP_AT_MOST].to_vec());
        let left: Vec<_> = unread
            .into_iter()
            .filter(|day| !first.contains(day))
            .collect();
        assert_eq!(left.len(), 3);
        let second = days_to_read(today, Some(today), &left);
        assert_eq!(second, Vec::<Date>::new());
        let second = days_to_read(today, None, &left);
        for day in left {
            assert!(second.contains(&day), "{day}");
        }
        assert!(!second.contains(&date(2027, 2, 2)));
    }

    #[test]
    fn a_run_already_made_today_reads_nothing() {
        let today = date(2027, 1, 20);
        let unread = [date(2027, 1, 10)];
        assert_eq!(
            days_to_read(today, Some(today), &unread),
            Vec::<Date>::new()
        );
    }
}
