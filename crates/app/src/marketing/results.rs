//! What a plan brought in: visits, new accounts and bookings, by where its links stand.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::arrivals::{
    GetPlanResult, NoteArrival, PlanResult, ResultCounts, SourceResult,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::Id;
use openmind_core::slug::Slug;
use openmind_ports::repos::Repos;
use openmind_ports::repos::arrivals::{Origin, SourceRow};

use super::choosing::is_staff;
use super::makes;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};

const DAY: SignedDuration = SignedDuration::from_hours(24);
/// How long after an arrival a booking still counts for it.
const COUNTS_FOR: SignedDuration = SignedDuration::from_hours(30 * 24);
/// Signing in for the first time takes minutes, so an older account was there before the visit.
const NEW_FOR: SignedDuration = SignedDuration::from_hours(1);
/// As long as visits to a site are kept.
const KEPT_FOR: SignedDuration = SignedDuration::from_hours(400 * 24);

fn ago(now: Timestamp, time: SignedDuration) -> Timestamp {
    now.checked_sub(time).unwrap_or(Timestamp::MIN)
}

/// Written by hand in an address, so it may have capitals and spaces.
fn tag(text: &str) -> Result<Slug, Stop> {
    let otherwise: Slug = "other".parse().map_err(|_| ProblemCode::Unavailable)?;
    Ok(Slug::of(text, &otherwise))
}

impl Command for NoteArrival {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_arrival",
        path: "/api/v1/me/arrivals/note",
        title: "Say which link I came from",
        description: "Remembers the marketing plan whose link brought the person who asks, so that the studio sees what the plan brought in.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            campaign: "january-launch".to_owned(),
            source: "instagram".to_owned(),
            medium: "social".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    /// Says nothing about what it left out, because the page can do nothing about it.
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let plan = repos.arrivals().plan_of_tag(&self.campaign)?;
        let Some(plan) = plan.filter(|_| !is_staff(ask)) else {
            return Ok(Done {});
        };
        let origin = Origin {
            plan,
            source: tag(&self.source)?,
            medium: tag(&self.medium)?,
        };
        let last = repos.arrivals().last(person)?;
        let is_same = last.is_some_and(|(last, at)| last == origin && at > ago(ask.now, DAY));
        if !is_same {
            let new_since = ago(ask.now, NEW_FOR);
            repos.arrivals().add(person, &origin, ask.now, new_since)?;
            repos.arrivals().forget_before(ago(ask.now, KEPT_FOR))?;
        }
        Ok(Done {})
    }
}

fn counts(row: &SourceRow) -> ResultCounts {
    ResultCounts {
        visits: row.visits,
        sign_ups: row.sign_ups,
        bookings: row.bookings,
    }
}

fn both(one: ResultCounts, other: ResultCounts) -> ResultCounts {
    ResultCounts {
        visits: one.visits.saturating_add(other.visits),
        sign_ups: one.sign_ups.saturating_add(other.sign_ups),
        bookings: one.bookings.saturating_add(other.bookings),
    }
}

impl Query for GetPlanResult {
    type Answer = PlanResult;
    const FACTS: Facts = Facts {
        name: "plan_result",
        path: "/api/v1/marketing/plans/result",
        title: "What a marketing plan brought in",
        description: "How often the links of a plan were opened, and how many new accounts and bookings came from people who followed them, by where the links stand.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            plan_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<PlanResult, Stop> {
        let tag = repos.marketing().plan_tag(&self.plan_id)?;
        tag.ok_or(ProblemCode::NotFound)?;
        let rows = repos.arrivals().result(&self.plan_id, COUNTS_FOR)?;
        Ok(PlanResult {
            all: rows.iter().map(counts).fold(ResultCounts::default(), both),
            by_source: rows
                .into_iter()
                .map(|row| SourceResult {
                    counts: counts(&row),
                    source: row.source.as_str().to_owned(),
                    medium: row.medium.as_str().to_owned(),
                })
                .collect(),
        })
    }
}
