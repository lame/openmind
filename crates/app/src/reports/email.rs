//! The numbers of the last week or month, by email, for staff who want them.

use jiff::civil::{Date, time};
use jiff::{SignedDuration, Span, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::reports::{GetMyReportEmail, ReportEmail, SetMyReportEmail};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Studio};
use openmind_core::report::Every;
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::report_emails::ReportEmailRow;

use super::{about_report, sees_reports, studios};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};

/// Whoever booked and was not marked counts a day after the end. So the last day has all its visits
/// two mornings later.
const DAYS_AFTER: i64 = 2;
const HOUR_OF_DAY: i8 = 7;
/// If the email service is away for longer, the next one is near enough.
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(3 * 24);

/// The clock that says when a week is over: that of the studio, or that of the company.
pub(crate) fn clock(studio: Option<&Id<Studio>>, repos: &dyn Repos) -> Result<Zone, DbFault> {
    let mut studios = repos.places().studios()?.into_iter();
    match studios.find(|one| Some(&one.id) == studio) {
        Some(studio) => Ok(studio.time_zone),
        None => repos.company().time_zone(),
    }
}

fn last_day(every: Every, zone: &Zone, now: Timestamp) -> Option<Date> {
    Some(every.last(zone.day(now))?.until())
}

fn morning_after(last: Date, zone: &Zone) -> Option<Timestamp> {
    let later = Span::new().try_days(DAYS_AFTER).ok()?;
    let day = last.checked_add(later).ok()?;
    zone.end_at(day, time(HOUR_OF_DAY, 0, 0, 0))
}

/// Plans one email for each who wants one and whose week or month is over.
pub fn plan(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    // Each is counted on its own, so they come a minute after one another and bookings never wait long.
    for (place, row) in (0..60).cycle().zip(repos.report_emails().all()?) {
        let zone = clock(row.studio.as_ref(), repos)?;
        let last = last_day(row.every, &zone, ask.now).filter(|last| *last > row.sent_until);
        let Some((last, at)) = last.and_then(|last| Some((last, morning_after(last, &zone)?)))
        else {
            continue;
        };
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("numbers:{}:{last}", row.person),
            lane: format!("numbers:{}", row.person),
            effect: Effect::SendNumbers {
                person: row.person.clone(),
                until: last,
            },
            merchant: None,
            run_after: after(at, SignedDuration::from_mins(place)),
            give_up_at: after(at.max(ask.now), HELPS_FOR),
        };
        repos.effects().add(&effect, ask.now)?;
        repos.report_emails().set(&ReportEmailRow {
            sent_until: last,
            ..row
        })?;
    }
    Ok(())
}

impl Query for GetMyReportEmail {
    type Answer = ReportEmail;
    const FACTS: Facts = Facts {
        name: "get_my_report_email",
        path: "/api/v1/me/report-email",
        title: "Whether I get the numbers by email",
        description: "How often the person who asks gets the numbers of the reports by email, and of which studio.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        sees_reports()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ReportEmail, Stop> {
        let row = repos.report_emails().of(ask.person()?)?;
        Ok(ReportEmail {
            every: row.as_ref().map(|row| row.every),
            studio_id: row.and_then(|row| row.studio),
        })
    }
}

impl Command for SetMyReportEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_report_email",
        path: "/api/v1/me/report-email/set",
        title: "Get the numbers by email",
        description: "Sends the person who asks the totals of the reports each week or month, for one studio or all they may see. The email names no client. Without `every`, it stops.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::TakesThere;

    fn example() -> Self {
        Self {
            every: Some(Every::Week),
            studio_id: None,
        }
    }

    fn needs(&self) -> Need {
        sees_reports()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let needed = [Permission::ReportsView];
        let studio = if self.every.is_some() {
            self.studio_id.as_ref()
        } else {
            None
        };
        about_report(studio, &needed, self.risk(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let Some(every) = self.every else {
            repos.report_emails().stop(person)?;
            return Ok(Done {});
        };
        let studio = self.studio_id.as_ref();
        studios(studio, &[Permission::ReportsView], repos, ask.actor)?;
        let zone = clock(studio, repos)?;
        // The first one is about the week or month that this day is in.
        let last = last_day(every, &zone, ask.now).ok_or_else(|| Refusal::wrong("every"))?;
        let before = repos.report_emails().of(person)?;
        // Whoever only chooses another studio still gets the one that is due.
        let before = before.filter(|row| row.every == every);
        repos.report_emails().set(&ReportEmailRow {
            person: person.clone(),
            every,
            studio: self.studio_id.clone(),
            sent_until: before.map_or(last, |row| row.sent_until),
        })?;
        Ok(Done {})
    }
}
