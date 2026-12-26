//! Plans: something to promote, with a goal and dates.

use jiff::civil::Date;
use openmind_contract::marketing::{
    ArchiveMarketingPlan, ChangeMarketingPlan, CreateMarketingPlan, MarketingPlanCreated,
    MarketingPlanInfo, MarketingPlans, PlanGoal, PlanMeasure,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, MarketingPlan};
use openmind_core::slug::Slug;
use openmind_ports::repos::marketing::PlanRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{kept, makes};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};

const MOST: u32 = 1_000_000;

fn note(plan: Id<MarketingPlan>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::MarketingPlanChanged { plan };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

pub(super) fn info(row: PlanRow) -> MarketingPlanInfo {
    MarketingPlanInfo {
        plan_id: row.id,
        name: row.name,
        tag: row.tag.as_str().to_owned(),
        goal: row.goal,
        first_day: row.first_day,
        last_day: row.last_day,
        version: row.version,
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMarketingPlans {}

impl Query for ListMarketingPlans {
    type Answer = MarketingPlans;
    const FACTS: Facts = Facts {
        name: "list_marketing_plans",
        path: "/api/v1/marketing/plans",
        title: "Marketing plans",
        description: "The plans with their goals and dates, by their first day.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<MarketingPlans, Stop> {
        let rows = repos.marketing().plans()?.into_iter();
        Ok(MarketingPlans {
            items: rows.map(info).collect(),
        })
    }
}

/// What a person says about a plan.
struct Said<'a> {
    name: &'a str,
    goal: Option<PlanGoal>,
    first_day: &'a str,
    last_day: &'a str,
}

struct Described {
    name: String,
    first_day: Date,
    last_day: Date,
}

fn checked(said: &Said<'_>) -> Result<Described, Refusal> {
    let mut form = Form::default();
    let name = form.text("name", said.name, LONGEST_NAME);
    let first_day = form.read::<Date>("first_day", said.first_day);
    let last_day = form.read::<Date>("last_day", said.last_day);
    if let (Ok(first), Ok(last)) = (&first_day, &last_day) {
        form.check("last_day", first <= last);
    }
    let fits = said
        .goal
        .is_none_or(|goal| (1..=MOST).contains(&goal.target));
    form.check("goal.target", fits);
    form.finish()?;
    Ok(Described {
        name,
        first_day: first_day?,
        last_day: last_day?,
    })
}

fn plan(id: &Id<MarketingPlan>, repos: &dyn Repos) -> Result<PlanRow, Stop> {
    let mut rows = repos.marketing().plans()?.into_iter();
    Ok(rows
        .find(|row| row.id == *id)
        .ok_or(ProblemCode::NotFound)?)
}

const EXAMPLE_GOAL: PlanGoal = PlanGoal {
    measure: PlanMeasure::Bookings,
    target: 40,
};

impl Command for CreateMarketingPlan {
    type Done = MarketingPlanCreated;
    const FACTS: Facts = Facts {
        name: "create_marketing_plan",
        path: "/api/v1/marketing/plans/create",
        title: "Make a marketing plan",
        description: "Makes a plan with a goal and dates, to which posts can belong.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            name: "January launch".to_owned(),
            goal: Some(EXAMPLE_GOAL),
            first_day: "2027-01-04".to_owned(),
            last_day: "2027-01-31".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MarketingPlanCreated, Stop> {
        let described = checked(&Said {
            name: &self.name,
            goal: self.goal,
            first_day: &self.first_day,
            last_day: &self.last_day,
        })?;
        let otherwise: Slug = "plan".parse().map_err(|_| ProblemCode::Unavailable)?;
        let taken = repos.marketing().plan_tags()?;
        let row = PlanRow {
            id: ask.new_id()?,
            tag: Slug::of(&described.name, &otherwise).apart_from(&taken),
            name: described.name,
            goal: self.goal,
            first_day: described.first_day,
            last_day: described.last_day,
            version: 1,
        };
        repos.marketing().add_plan(&row)?;
        note(row.id.clone(), repos, ask)?;
        Ok(MarketingPlanCreated { plan_id: row.id })
    }
}

impl Command for ChangeMarketingPlan {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_marketing_plan",
        path: "/api/v1/marketing/plans/change",
        title: "Change a marketing plan",
        description: "Replaces the name, goal and dates of a plan. The tag in its links stays.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            plan_id: Id::example(1),
            name: "January launch".to_owned(),
            goal: Some(EXAMPLE_GOAL),
            first_day: "2027-01-04".to_owned(),
            last_day: "2027-02-14".to_owned(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = plan(&self.plan_id, repos)?;
        let described = checked(&Said {
            name: &self.name,
            goal: self.goal,
            first_day: &self.first_day,
            last_day: &self.last_day,
        })?;
        let row = PlanRow {
            name: described.name,
            goal: self.goal,
            first_day: described.first_day,
            last_day: described.last_day,
            version: self.version,
            ..row
        };
        kept(repos.marketing().change_plan(&row)?)?;
        note(row.id, repos, ask)
    }
}

impl Command for ArchiveMarketingPlan {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_marketing_plan",
        path: "/api/v1/marketing/plans/archive",
        title: "Put a marketing plan away",
        description: "Takes a plan off the list. Its posts stay as they are.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            plan_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = plan(&self.plan_id, repos)?;
        repos.marketing().archive_plan(&row.id, ask.now)?;
        note(row.id, repos, ask)
    }
}
