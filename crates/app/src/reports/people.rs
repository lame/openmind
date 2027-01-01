//! The clients behind a number.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::problem::FieldCode;
use openmind_contract::reports::{ListReportPeople, ReportPeople, ReportPerson};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Person, Service};
use openmind_core::report::PeopleBehind;
use openmind_ports::apart::Numbers;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::{Behind, BehindRow, Holders};
use serde::{Deserialize, Serialize};

use super::questions::{self, Asked, Counted};
use super::{Counter, Reader, Wanted, What, about_report, sees_reports};
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::pieces::Pieces;

const PAGE: u32 = 100;

/// Whether each of these clients came to one session, so that it can be narrowed down to a service
/// or an instructor.
fn is_about_sessions(number: PeopleBehind) -> bool {
    match number {
        PeopleBehind::Visits
        | PeopleBehind::ClassVisits
        | PeopleBehind::PrivateVisits
        | PeopleBehind::NoShows
        | PeopleBehind::LateCancels
        | PeopleBehind::NewClients
        | PeopleBehind::CameBack
        | PeopleBehind::DidNotComeBack
        | PeopleBehind::StillOpen => true,
        PeopleBehind::MembersJoined | PeopleBehind::MembersLeft | PeopleBehind::PassEnded => false,
    }
}

fn line(row: BehindRow) -> ReportPerson {
    ReportPerson {
        person_id: row.person,
        given_name: row.name.given,
        family_name: row.name.family,
        times: row.times,
        on_day: row.on_day,
    }
}

fn check(asked: &ListReportPeople) -> Result<(), Refusal> {
    let sessions = is_about_sessions(asked.number);
    let wrong = [
        ("service_id", asked.service_id.is_some() && !sessions),
        ("instructor_id", asked.instructor_id.is_some() && !sessions),
        (
            "after_day",
            asked.after_day.is_some() != asked.after_person_id.is_some(),
        ),
    ];
    let wrong: Vec<_> = wrong
        .into_iter()
        .filter(|(_, is_wrong)| *is_wrong)
        .map(|(field, _)| (field, FieldCode::WrongForm))
        .collect();
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(Refusal::fields(&wrong))
    }
}

/// The latest of all, and each person once. Someone may be in two parts if a visit was marked anew while
/// they were read.
fn add_latest(all: &mut Vec<BehindRow>, more: Vec<BehindRow>, most: u32) {
    all.extend(more);
    all.sort_by(|one, other| (other.on_day, &other.person).cmp(&(one.on_day, &one.person)));
    let mut seen = BTreeSet::new();
    all.retain(|row| seen.insert(row.person.clone()));
    all.truncate(usize::try_from(most).unwrap_or(usize::MAX));
}

/// How often each came, and when last.
type Came = BTreeMap<Id<Person>, BehindRow>;

/// The same person may be in two parts, so nobody is left out before all parts are read.
fn add_visits(all: &mut Came, more: Vec<BehindRow>) {
    for row in more {
        let Some(known) = all.get_mut(&row.person) else {
            all.insert(row.person.clone(), row);
            continue;
        };
        known.times = known.times.saturating_add(row.times);
        known.on_day = known.on_day.max(row.on_day);
    }
}

/// Those who come after the last one of the page before.
fn page(all: &Came, behind: Behind<'_>) -> Vec<BehindRow> {
    let left = all.values().filter(|row| {
        let is_after = |after| (row.on_day, &row.person) < after;
        behind.after.is_none_or(is_after)
    });
    let mut some = Vec::new();
    add_latest(&mut some, left.cloned().collect(), behind.most);
    some
}

fn rows(counter: Counter<'_>, behind: Behind<'_>) -> Result<Vec<BehindRow>, DbFault> {
    let reports = counter.numbers.reports();
    let wanted = counter.wanted;
    match behind.number {
        PeopleBehind::PassEnded => {
            let all = counter.by_holders(
                "passes",
                |asked, holders| reports.people(asked, Behind { holders, ..behind }),
                |all: &mut Vec<_>, more| add_latest(all, more, behind.most),
            )?;
            Ok(all.sum.clone())
        }
        PeopleBehind::NewClients
        | PeopleBehind::CameBack
        | PeopleBehind::DidNotComeBack
        | PeopleBehind::StillOpen => {
            let all = counter.by_parts(
                What::of_first_visits("new", wanted.days),
                |days| reports.people(wanted.asked(days), behind),
                |all: &mut Vec<_>, more| {
                    add_latest(all, more, behind.most);
                    Ok(())
                },
            )?;
            Ok(all.sum.clone())
        }
        PeopleBehind::Visits
        | PeopleBehind::ClassVisits
        | PeopleBehind::PrivateVisits
        | PeopleBehind::NoShows
        | PeopleBehind::LateCancels => {
            let everyone = Behind {
                after: None,
                most: u32::MAX,
                ..behind
            };
            let all = counter.by_parts(
                What::of("came", wanted.days),
                |days| reports.people(wanted.asked(days), everyone),
                |all: &mut Came, more| {
                    add_visits(all, more);
                    Ok(())
                },
            )?;
            Ok(page(&all.sum, behind))
        }
        PeopleBehind::MembersJoined | PeopleBehind::MembersLeft => {
            reports.people(wanted.asked(wanted.days), behind)
        }
    }
}

/// The people behind a number of these days.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct WhoIs {
    wanted: Wanted,
    number: PeopleBehind,
    service: Option<Id<Service>>,
    instructor: Option<Id<Person>>,
    after: Option<(Date, Id<Person>)>,
}

impl From<WhoIs> for Asked {
    fn from(asked: WhoIs) -> Self {
        Self::People(asked)
    }
}

impl Counted for WhoIs {
    type Answer = ReportPeople;

    fn count(
        &self,
        numbers: &dyn Numbers,
        pieces: Option<&Pieces>,
    ) -> Result<ReportPeople, DbFault> {
        let behind = Behind {
            number: self.number,
            service: self.service.as_ref(),
            instructor: self.instructor.as_ref(),
            after: self.after.as_ref().map(|(day, person)| (*day, person)),
            most: PAGE.saturating_add(1),
            holders: Holders::default(),
        };
        let counter = Counter {
            wanted: &self.wanted,
            numbers,
            pieces,
        };
        let rows = rows(counter, behind)?;
        let page = usize::try_from(PAGE).unwrap_or(usize::MAX);
        Ok(ReportPeople {
            counted_until: self.wanted.now,
            has_more: rows.len() > page,
            items: rows.into_iter().take(page).map(line).collect(),
        })
    }

    fn stood_at(answer: &mut ReportPeople, until: Timestamp) {
        answer.counted_until = until;
    }
}

impl Query for ListReportPeople {
    type Answer = ReportPeople;
    const FACTS: Facts = Facts {
        name: "report_people",
        path: "/api/v1/reports/people",
        title: "The clients behind a number",
        description: "The names behind one number of the reports, such as the new clients who did not come back, the latest first, a hundred at a time. Only for those who may see clients.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    const RULED_BY: RuledBy = RuledBy::TakesThere;

    fn example() -> Self {
        Self {
            number: PeopleBehind::DidNotComeBack,
            studio_id: None,
            from: Date::constant(2026, 1, 1),
            until: Date::constant(2026, 1, 31),
            service_id: None,
            instructor_id: None,
            after_day: None,
            after_person_id: None,
        }
    }

    fn needs(&self) -> Need {
        sees_reports()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let needed = [Permission::ReportsView, Permission::PeopleView];
        about_report(self.studio_id.as_ref(), &needed, Risk::Draft, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ReportPeople, Stop> {
        check(self)?;
        let needed = [Permission::ReportsView, Permission::PeopleView];
        let days = (self.from, self.until);
        let wanted = Wanted::read(
            self.studio_id.as_ref(),
            days,
            &needed,
            repos,
            Reader::of(ask),
        )?;
        let asked = WhoIs {
            wanted,
            number: self.number,
            service: self.service_id.clone(),
            instructor: self.instructor_id.clone(),
            after: self.after_day.zip(self.after_person_id.clone()),
        };
        Ok(questions::ask(&asked, repos, ask.pieces)?)
    }
}
