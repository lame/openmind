//! Who came back, who became a member, who left, and whose pass ended without a new one.

use jiff::civil::Date;
use openmind_contract::reports::{
    FirstVisits, FirstVisitsOf, GetRetention, RetentionBefore, RetentionReport, RetentionSum,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::report::FirstVisitCounts;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::{Asked, FirstVisitRow};

use super::{Reader, Sums, Wanted, about_report, add, named, sees_reports};
use crate::action::{Ask, CalledFrom, Facts, Query, Risk, RuledBy, Stop};

fn first_visits(counts: FirstVisitCounts) -> FirstVisits {
    FirstVisits {
        came_back_percent: counts.returned(),
        counts,
    }
}

fn total<'a>(rows: impl Iterator<Item = &'a FirstVisitRow>) -> FirstVisits {
    let counts = rows.map(|row| row.counts);
    first_visits(counts.fold(FirstVisitCounts::default(), FirstVisitCounts::plus))
}

fn of(sums: Sums<FirstVisitCounts>, repos: &dyn Repos) -> Result<Vec<FirstVisitsOf>, DbFault> {
    let lines = named(sums, repos)?.into_iter();
    let lines = lines.map(|(id, name, counts)| FirstVisitsOf {
        id,
        name,
        sum: first_visits(counts),
    });
    Ok(lines.collect())
}

fn sum(
    rows: &[FirstVisitRow],
    asked: Asked<'_>,
    repos: &dyn Repos,
) -> Result<RetentionSum, DbFault> {
    let members = repos.reports().members(asked)?;
    Ok(RetentionSum {
        first_visits: total(rows.iter()),
        members_joined: members.joined,
        members_left: members.left,
        members_at_end: members.at_end,
    })
}

/// The sums of these days and of those before, without the passes that ended, which take the longest.
pub(crate) fn sums(wanted: &Wanted, repos: &dyn Repos) -> Result<[RetentionSum; 2], Stop> {
    let of = |days| -> Result<RetentionSum, DbFault> {
        let asked = wanted.asked(days);
        sum(&repos.reports().first_visits(asked)?, asked, repos)
    };
    Ok([of(wanted.days)?, of(wanted.before()?)?])
}

pub(crate) fn report(wanted: &Wanted, repos: &dyn Repos) -> Result<RetentionReport, Stop> {
    let before = wanted.before()?;
    let now = wanted.asked(wanted.days);
    let then = wanted.asked(before);
    let rows = repos.reports().first_visits(now)?;
    let rows_before = repos.reports().first_visits(then)?;
    let (mut services, mut instructors) = (Sums::new(), Sums::new());
    for row in &rows {
        let plus = FirstVisitCounts::plus;
        if let Some(service) = &row.service {
            add(&mut services, service.as_str(), row.counts, plus);
        }
        if let Some(instructor) = &row.instructor {
            add(&mut instructors, instructor.as_str(), row.counts, plus);
        }
    }
    Ok(RetentionReport {
        from: wanted.days.from(),
        until: wanted.days.until(),
        total: sum(&rows, now, repos)?,
        passes_ended: repos.reports().without_a_pass(now)?,
        before: RetentionBefore {
            from: before.from(),
            until: before.until(),
            sum: sum(&rows_before, then, repos)?,
        },
        by_service: of(services, repos)?,
        by_instructor: of(instructors, repos)?,
        brought: total(rows.iter().filter(|row| row.service.is_none())),
    })
}

impl Query for GetRetention {
    type Answer = RetentionReport;
    const FACTS: Facts = Facts {
        name: "retention_report",
        path: "/api/v1/reports/retention",
        title: "Which clients stay",
        description: "New clients and how many of them came back within 30 days, by the service and instructor of their first visit, members who joined and left, and clients whose pass ended without a new one, over at most a year, beside the days before.",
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RetentionReport, Stop> {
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
