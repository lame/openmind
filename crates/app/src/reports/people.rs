//! The clients behind a number.

use jiff::civil::Date;
use openmind_contract::problem::FieldCode;
use openmind_contract::reports::{ListReportPeople, ReportPeople, ReportPerson};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::report::PeopleBehind;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::{Behind, BehindRow};

use super::{Reader, Wanted, about_report, sees_reports};
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Risk, RuledBy, Stop};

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
        let behind = Behind {
            number: self.number,
            service: self.service_id.as_ref(),
            instructor: self.instructor_id.as_ref(),
            after: self.after_day.zip(self.after_person_id.as_ref()),
            most: PAGE.saturating_add(1),
        };
        let asked = wanted.asked(wanted.days);
        let rows = repos.reports().people(asked, behind)?;
        let page = usize::try_from(PAGE).unwrap_or(usize::MAX);
        Ok(ReportPeople {
            has_more: rows.len() > page,
            items: rows.into_iter().take(page).map(line).collect(),
        })
    }
}
