//! What a plan brought in: visits, new accounts, bookings and sales, by where its links stand.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::arrivals::{
    GetPlanResult, Income, NoteArrival, PlanResult, ResultCounts, SourceResult,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, MarketingPlan};
use openmind_core::money::Cents;
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::arrivals::{Origin, SoldRow, SourceRow};

use super::choosing::is_staff;
use super::{makes, own_studios};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};

const DAY: SignedDuration = SignedDuration::from_hours(24);
/// How long after an arrival a booking still counts for it.
const COUNTS_FOR: SignedDuration = SignedDuration::from_hours(30 * 24);
/// Signing in for the first time takes minutes, so an older account was there before the visit.
const NEW_FOR: SignedDuration = SignedDuration::from_hours(1);
/// Of one person.
const MOST_A_DAY: usize = 10;
/// As long as visits to a site are kept.
const KEPT_FOR: SignedDuration = SignedDuration::from_hours(400 * 24);

fn ago(now: Timestamp, time: SignedDuration) -> Timestamp {
    now.checked_sub(time).unwrap_or(Timestamp::MIN)
}

pub(crate) fn forget_old(repos: &dyn Repos, now: Timestamp) -> Result<(), DbFault> {
    repos.arrivals().forget_before(ago(now, KEPT_FOR))
}

/// Where one of the links of the plan stands, or `other`. The words come from a browser, so they are
/// not shown to the studio when none of its links has them.
fn origin(plan: Id<MarketingPlan>, said: &NoteArrival, repos: &dyn Repos) -> Result<Origin, Stop> {
    let mut links = repos.links().list()?.into_iter();
    let link = links.find(|link| {
        link.plan.as_ref() == Some(&plan)
            && link.source.as_str() == said.source
            && link.medium.as_str() == said.medium
    });
    let other: Slug = "other".parse().map_err(|_| ProblemCode::Unavailable)?;
    let (source, medium) = link.map_or((other.clone(), other), |link| (link.source, link.medium));
    Ok(Origin {
        plan,
        source,
        medium,
    })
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
        let is_staff = is_staff(repos, ask)?;
        let Some(plan) = plan.filter(|_| !is_staff) else {
            return Ok(Done {});
        };
        let origin = origin(plan, self, repos)?;
        let today = repos.arrivals().since(person, ago(ask.now, DAY))?;
        if today.first() != Some(&origin) && today.len() < MOST_A_DAY {
            let new_since = ago(ask.now, NEW_FOR);
            repos.arrivals().add(person, &origin, ask.now, new_since)?;
        }
        Ok(Done {})
    }
}

fn counts(row: &SourceRow) -> ResultCounts {
    ResultCounts {
        visits: row.visits,
        sign_ups: row.sign_ups,
        bookings: row.bookings,
        ..ResultCounts::default()
    }
}

fn both(one: ResultCounts, other: ResultCounts) -> ResultCounts {
    ResultCounts {
        visits: one.visits.saturating_add(other.visits),
        sign_ups: one.sign_ups.saturating_add(other.sign_ups),
        bookings: one.bookings.saturating_add(other.bookings),
        sales: one.sales.saturating_add(other.sales),
        new_clients: one.new_clients.saturating_add(other.new_clients),
    }
}

fn came_in(income: &mut Vec<Income>, currency: &str, amount: Cents) -> Result<(), DbFault> {
    if let Some(same) = income.iter_mut().find(|one| one.currency == currency) {
        same.amount = same.amount.plus(amount).map_err(|_| DbFault::TooLarge)?;
        return Ok(());
    }
    income.push(Income {
        currency: currency.to_owned(),
        amount,
    });
    Ok(())
}

/// Adds sales to the source they came from.
fn sell(sources: &mut Vec<SourceResult>, sold: &SoldRow) -> Result<(), DbFault> {
    let (source, medium) = (sold.source.as_str(), sold.medium.as_str());
    let is_it = |one: &SourceResult| one.source == source && one.medium == medium;
    let place = sources.iter().position(is_it).unwrap_or_else(|| {
        sources.push(SourceResult {
            source: source.to_owned(),
            medium: medium.to_owned(),
            counts: ResultCounts::default(),
            income: Vec::new(),
        });
        sources.len().saturating_sub(1)
    });
    let Some(one) = sources.get_mut(place) else {
        return Ok(());
    };
    let sales = ResultCounts {
        sales: sold.sales,
        new_clients: sold.new_clients,
        ..ResultCounts::default()
    };
    one.counts = both(one.counts, sales);
    came_in(&mut one.income, &sold.currency.to_string(), sold.income)
}

impl Query for GetPlanResult {
    type Answer = PlanResult;
    const FACTS: Facts = Facts {
        name: "plan_result",
        path: "/api/v1/marketing/plans/result",
        title: "What a marketing plan brought in",
        description: "How often the links of a plan were opened, and how many new accounts, bookings, sales and new clients came from people who followed them, by where the links stand. Sales with a discount code of the plan count too, with the money that came in. Sales are those of the studios where the caller does marketing.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            plan_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PlanResult, Stop> {
        let tag = repos.marketing().plan_tag(&self.plan_id)?;
        tag.ok_or(ProblemCode::NotFound)?;
        let rows = repos.arrivals().result(&self.plan_id, COUNTS_FOR)?;
        let mut by_source: Vec<_> = rows
            .into_iter()
            .map(|row| SourceResult {
                counts: counts(&row),
                source: row.source.as_str().to_owned(),
                medium: row.medium.as_str().to_owned(),
                income: Vec::new(),
            })
            .collect();
        let mut income = Vec::new();
        let studios = own_studios(repos, ask)?;
        for sold in repos.arrivals().sold(&self.plan_id, COUNTS_FOR, &studios)? {
            sell(&mut by_source, &sold)?;
            came_in(&mut income, &sold.currency.to_string(), sold.income)?;
        }
        let all = by_source.iter().map(|one| one.counts);
        Ok(PlanResult {
            all: all.fold(ResultCounts::default(), both),
            income,
            by_source,
        })
    }
}
