//! How many came, and how full the classes were.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use openmind_contract::reports::{
    AttendanceAt, AttendanceBefore, AttendanceInMonth, AttendanceOf, AttendanceReport,
    AttendanceSum, BroughtVisits, GetAttendance,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Person, Service};
use openmind_core::report::AttendanceCounts;
use openmind_ports::apart::Numbers;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::{AttendanceRow, Brought};
use serde::{Deserialize, Serialize};

use super::questions::{self, Asked, Counted};
use super::{Counter, Reader, Sums, Wanted, What, about_report, add, sees_reports};
use crate::action::{Ask, CalledFrom, Facts, Query, Risk, RuledBy, Stop};
use crate::pieces::Pieces;

fn sum(counts: AttendanceCounts) -> AttendanceSum {
    AttendanceSum {
        filled_percent: counts.filled(),
        counts,
    }
}

fn of(sums: Sums<AttendanceCounts>, counter: Counter<'_>) -> Result<Vec<AttendanceOf>, DbFault> {
    let lines = counter.named(sums)?.into_iter();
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
    fn of(rows: &Rows) -> Self {
        let mut ways = Self::default();
        for ((service, instructor, month, weekday, time), counts) in &rows.0 {
            let (counts, plus) = (*counts, AttendanceCounts::plus);
            add(&mut ways.service, service.as_str(), counts, plus);
            if let Some(instructor) = instructor {
                add(&mut ways.instructor, instructor.as_str(), counts, plus);
            }
            let month = ways.month.entry(*month).or_default();
            *month = month.plus(counts);
            if counts.classes > 0 || counts.called_off > 0 {
                let time = ways.time.entry((*weekday, *time)).or_default();
                *time = time.plus(counts);
            }
        }
        ways
    }
}

/// The same rows as if all these days were read in one go.
#[derive(Default)]
struct Rows(BTreeMap<AtOneTime, AttendanceCounts>);

/// The service, who taught it, and the month, day of the week and time.
type AtOneTime = (Id<Service>, Option<Id<Person>>, Date, u8, Time);

impl Rows {
    fn add(&mut self, rows: Vec<AttendanceRow>) {
        for row in rows {
            let at = (
                row.service,
                row.instructor,
                row.month,
                row.weekday,
                row.time,
            );
            let sum = self.0.entry(at).or_default();
            *sum = sum.plus(row.counts);
        }
    }

    fn total(&self) -> AttendanceSum {
        let counts = self.0.values().copied();
        sum(counts.fold(AttendanceCounts::default(), AttendanceCounts::plus))
    }
}

fn report(counter: Counter<'_>) -> Result<AttendanceReport, DbFault> {
    let wanted = counter.wanted;
    let before = wanted.before;
    let reports = counter.numbers.reports();
    let read = |days| {
        let what = What::of("attendance", days);
        let read = |days| reports.attendance(wanted.asked(days));
        counter.by_parts(what, read, |all: &mut Rows, rows| {
            all.add(rows);
            Ok(())
        })
    };
    let (rows, rows_before) = (read(wanted.days)?, read(before)?);
    let brought = counter.by_parts(
        What::of("brought", wanted.days),
        |days| reports.brought(wanted.asked(days)),
        |all: &mut Brought, more| {
            *all = all.plus(more);
            Ok(())
        },
    )?;
    let brought = brought.sum;
    let ways = Ways::of(&rows.sum);
    let by_time = ways.time.into_iter();
    let by_month = ways.month.into_iter();
    Ok(AttendanceReport {
        from: wanted.days.from(),
        until: wanted.days.until(),
        counted_until: wanted.now,
        total: rows.sum.total(),
        before: AttendanceBefore {
            from: before.from(),
            until: before.until(),
            sum: rows_before.sum.total(),
        },
        by_service: of(ways.service, counter)?,
        by_instructor: of(ways.instructor, counter)?,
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

/// How many came in these days.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct HowMany {
    pub wanted: Wanted,
}

impl From<HowMany> for Asked {
    fn from(asked: HowMany) -> Self {
        Self::Attendance(asked)
    }
}

impl Counted for HowMany {
    type Answer = AttendanceReport;

    fn count(
        &self,
        numbers: &dyn Numbers,
        pieces: Option<&Pieces>,
    ) -> Result<AttendanceReport, DbFault> {
        let wanted = &self.wanted;
        report(Counter {
            wanted,
            numbers,
            pieces,
        })
    }

    fn stood_at(answer: &mut AttendanceReport, until: Timestamp) {
        answer.counted_until = until;
    }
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
        Ok(questions::ask(&HowMany { wanted }, repos, ask.pieces)?)
    }
}
