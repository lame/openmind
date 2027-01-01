//! Who came back, who became a member, who left, and whose pass ended without a new one.

use std::collections::BTreeMap;
use std::rc::Rc;

use jiff::civil::Date;
use openmind_contract::reports::{
    FirstVisits, FirstVisitsOf, GetRetention, RetentionBefore, RetentionReport, RetentionSum,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Person, Service};
use openmind_core::report::{Days, FirstVisitCounts};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;

use super::{Reader, Sums, Through, Wanted, What, about_report, add, named, sees_reports};
use crate::action::{Ask, CalledFrom, Facts, Query, Risk, RuledBy, Stop};

/// What it costs to look at every membership, in sessions.
const MEMBERS: u32 = 300;

fn first_visits(counts: FirstVisitCounts) -> FirstVisits {
    FirstVisits {
        came_back_percent: counts.returned(),
        counts,
    }
}

fn total(counts: impl Iterator<Item = FirstVisitCounts>) -> FirstVisits {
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
    rows: &Rows,
    days: Days,
    wanted: &Wanted<'_>,
    repos: &dyn Repos,
) -> Result<RetentionSum, DbFault> {
    let members = wanted.piece("members", days, MEMBERS, |asked| {
        repos.reports().members(asked)
    })?;
    Ok(RetentionSum {
        first_visits: total(rows.0.values().copied()),
        members_joined: members.joined,
        members_left: members.left,
        members_at_end: members.at_end,
    })
}

/// New clients by what they came to first, and by whom.
#[derive(Default)]
struct Rows(BTreeMap<CameTo, FirstVisitCounts>);

type CameTo = (Option<Id<Service>>, Option<Id<Person>>);

fn first(
    wanted: &Wanted<'_>,
    days: Days,
    repos: &dyn Repos,
) -> Result<Rc<Through<usize, Rows>>, DbFault> {
    wanted.by_parts(
        What::of_first_visits("first visits", days),
        repos,
        |days| repos.reports().first_visits(wanted.asked(days)),
        |all: &mut Rows, rows| {
            for row in rows {
                let sum = all.0.entry((row.service, row.instructor)).or_default();
                *sum = sum.plus(row.counts);
            }
            Ok(())
        },
    )
}

/// The sums of these days and of those before, without the passes that ended, which take the longest.
pub(crate) fn sums(wanted: &Wanted<'_>, repos: &dyn Repos) -> Result<[RetentionSum; 2], Stop> {
    let of = |days| sum(&first(wanted, days, repos)?.sum, days, wanted, repos);
    Ok([of(wanted.days)?, of(wanted.before()?)?])
}

pub(crate) fn report(wanted: &Wanted<'_>, repos: &dyn Repos) -> Result<RetentionReport, Stop> {
    let before = wanted.before()?;
    let rows = first(wanted, wanted.days, repos)?;
    let rows_before = first(wanted, before, repos)?;
    let ended = wanted.by_holders(
        "passes ended",
        repos,
        |asked, holders| repos.reports().without_a_pass(asked, holders),
        |all: &mut u32, more| *all = all.saturating_add(more),
    )?;
    let rows = &rows.sum;
    let (mut services, mut instructors) = (Sums::new(), Sums::new());
    for ((service, instructor), counts) in &rows.0 {
        let plus = FirstVisitCounts::plus;
        if let Some(service) = service {
            add(&mut services, service.as_str(), *counts, plus);
        }
        if let Some(instructor) = instructor {
            add(&mut instructors, instructor.as_str(), *counts, plus);
        }
    }
    let brought = rows.0.iter().filter(|((service, _), _)| service.is_none());
    Ok(RetentionReport {
        from: wanted.days.from(),
        until: wanted.days.until(),
        total: sum(rows, wanted.days, wanted, repos)?,
        passes_ended: ended.sum,
        before: RetentionBefore {
            from: before.from(),
            until: before.until(),
            sum: sum(&rows_before.sum, before, wanted, repos)?,
        },
        by_service: of(services, repos)?,
        by_instructor: of(instructors, repos)?,
        brought: total(brought.map(|(_, counts)| *counts)),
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
