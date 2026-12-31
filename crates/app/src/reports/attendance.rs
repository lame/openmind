//! How many came, and how full the classes were.

use std::collections::BTreeMap;

use jiff::civil::{Date, Time};
use openmind_contract::reports::{
    AttendanceAt, AttendanceBefore, AttendanceInMonth, AttendanceOf, AttendanceReport,
    AttendanceSum, BroughtVisits, GetAttendance,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::report::AttendanceCounts;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::AttendanceRow;

use super::{Reader, Sums, Wanted, about_report, add, named, sees_reports};
use crate::action::{Ask, CalledFrom, Facts, Query, Risk, RuledBy, Stop};

fn sum(counts: AttendanceCounts) -> AttendanceSum {
    AttendanceSum {
        filled_percent: counts.filled(),
        counts,
    }
}

fn total(rows: &[AttendanceRow]) -> AttendanceSum {
    let counts = rows.iter().map(|row| row.counts);
    sum(counts.fold(AttendanceCounts::default(), AttendanceCounts::plus))
}

fn of(sums: Sums<AttendanceCounts>, repos: &dyn Repos) -> Result<Vec<AttendanceOf>, DbFault> {
    let lines = named(sums, repos)?.into_iter();
    let lines = lines.map(|(id, name, counts)| AttendanceOf {
        id,
        name,
        sum: sum(counts),
    });
    Ok(lines.collect())
}

/// The same rows, added up in several ways.
#[derive(Default)]
struct Ways {
    service: Sums<AttendanceCounts>,
    instructor: Sums<AttendanceCounts>,
    time: BTreeMap<(u8, Time), AttendanceCounts>,
    month: BTreeMap<Date, AttendanceCounts>,
}

impl Ways {
    fn of(rows: &[AttendanceRow]) -> Self {
        let mut ways = Self::default();
        for row in rows {
            let plus = AttendanceCounts::plus;
            add(&mut ways.service, row.service.as_str(), row.counts, plus);
            if let Some(instructor) = &row.instructor {
                add(&mut ways.instructor, instructor.as_str(), row.counts, plus);
            }
            let month = ways.month.entry(row.month).or_default();
            *month = month.plus(row.counts);
            if row.counts.classes > 0 || row.counts.called_off > 0 {
                let time = ways.time.entry((row.weekday, row.time)).or_default();
                *time = time.plus(row.counts);
            }
        }
        ways
    }
}

pub(crate) fn report(wanted: &Wanted, repos: &dyn Repos) -> Result<AttendanceReport, Stop> {
    let before = wanted.before()?;
    let reports = repos.reports();
    let rows = reports.attendance(wanted.asked(wanted.days))?;
    let rows_before = reports.attendance(wanted.asked(before))?;
    let brought = reports.brought(wanted.asked(wanted.days))?;
    let ways = Ways::of(&rows);
    let by_time = ways.time.into_iter();
    let by_month = ways.month.into_iter();
    Ok(AttendanceReport {
        from: wanted.days.from(),
        until: wanted.days.until(),
        total: total(&rows),
        before: AttendanceBefore {
            from: before.from(),
            until: before.until(),
            sum: total(&rows_before),
        },
        by_service: of(ways.service, repos)?,
        by_instructor: of(ways.instructor, repos)?,
        by_time: by_time
            .map(|((weekday, time), counts)| AttendanceAt {
                weekday,
                time: time.strftime("%H:%M").to_string(),
                sum: sum(counts),
            })
            .collect(),
        by_month: by_month
            .map(|(month, counts)| AttendanceInMonth {
                month: month.strftime("%Y-%m").to_string(),
                sum: sum(counts),
            })
            .collect(),
        brought: BroughtVisits {
            visits: brought.visits,
            no_shows: brought.no_shows,
            late_cancels: brought.late_cancels,
        },
    })
}

impl Query for GetAttendance {
    type Answer = AttendanceReport;
    const FACTS: Facts = Facts {
        name: "attendance_report",
        path: "/api/v1/reports/attendance",
        title: "How many came",
        description: "Classes, visits, no-shows, late cancels and how full the classes were, over at most a year, by service, instructor, time of the week and month, beside the days before.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::TakesThere;

    fn example() -> Self {
        Self {
            studio_id: None,
            from: Date::constant(2026, 1, 1),
            until: Date::constant(2026, 1, 31),
        }
    }

    fn needs(&self) -> Need {
        sees_reports()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let needed = [Permission::ReportsView];
        about_report(self.studio_id.as_ref(), &needed, Risk::Draft, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AttendanceReport, Stop> {
        let (days, needed) = ((self.from, self.until), [Permission::ReportsView]);
        let wanted = Wanted::read(
            self.studio_id.as_ref(),
            days,
            &needed,
            repos,
            Reader::of(ask),
        )?;
        report(&wanted, repos)
    }
}
