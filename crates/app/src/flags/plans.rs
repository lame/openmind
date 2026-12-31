//! Changes to a flag that wait for a time, for approval, or for both.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::flags::{
    ApproveFlagPlan, CancelFlagPlan, FlagChangePlanned, FlagPlanState, FlagPlans, PlanFlagChange,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission};
use openmind_core::flag::{Environment, FlagStep, Gradual, Serve, Setting, Variation};
use openmind_core::id::{Id, Person};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flag_plans::PlanRow;
use openmind_ports::repos::flags::{FlagRow, SettingRow};
use openmind_ports::repos::jobs::JobName;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::setting::{MOST_STEPS, change, stepped};
use super::watching::serve_at;
use super::{approves, makes, setting_of, tell};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_SUMMARY};

/// Of all flags together.
const MOST_WAITING: u32 = 200;
/// Those that are over, in a list.
const OVER: u32 = 100;
/// How many earlier settings are looked at.
const LOOKED_BACK: u32 = 50;
const HOUR: SignedDuration = SignedDuration::from_hours(1);

/// Whether what people saw when they planned it is still what the variations give.
fn same_values(then: &[Variation], flag: &FlagRow) -> bool {
    then.iter().all(|before| {
        let mut now = flag.variations.iter();
        now.any(|now| now.key == before.key && now.value == before.value)
    })
}

/// The gradual change that a step puts in the place of what is there, with its rule.
fn edited(step: &FlagStep) -> Option<(&Gradual, Option<&str>)> {
    let (serve, rule) = if let FlagStep::SetOtherwise { serve } = step {
        (serve, None)
    } else if let FlagStep::ChangeRule { rule } = step {
        (&rule.serve, Some(&*rule.id))
    } else {
        return None;
    };
    match serve {
        Serve::Gradual(gradual) => Some((gradual, rule)),
        Serve::One { .. } | Serve::Split { .. } => None,
    }
}

/// An edit of a gradual change that ran when this was planned must not start it again, if someone or
/// a test ended it since then.
fn check_runs_still(plan: &PlanRow, row: &SettingRow, repos: &dyn Repos) -> Result<(), Stop> {
    let runs = |setting: &Setting, (edited, rule): (&Gradual, Option<&str>)| {
        let there = serve_at(setting, rule);
        matches!(there, Some(Serve::Gradual(one)) if one.starts_at == edited.starts_at)
    };
    let all = plan.steps.iter().filter_map(edited);
    let gone: Vec<_> = all.filter(|one| !runs(&row.setting, *one)).collect();
    if gone.is_empty() {
        return Ok(());
    }
    let flags = repos.flags();
    let earlier = flags.history(&plan.flag, plan.environment, None, LOOKED_BACK)?;
    let ran = |one: &(&Gradual, Option<&str>)| earlier.iter().any(|then| runs(&then.setting, *one));
    if gone.iter().any(ran) {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    Ok(())
}

/// Makes the change. Nothing is written when it is refused.
fn make(plan: &PlanRow, by: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let flag = repos.flags().flag(&plan.flag)?;
    let flag = flag.ok_or(ProblemCode::NotFound)?;
    if *by == plan.made_by {
        // It could need two people only since this was approved.
        check_alone(&flag, plan.environment)?;
    }
    if !same_values(&plan.variations, &flag) {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    let row = setting_of(&plan.flag, plan.environment, repos)?;
    check_runs_still(plan, &row, repos)?;
    let setting = stepped(&flag, &row, &plan.steps, repos, ask)?;
    change(&row, &setting, (&plan.note, Some(by)), repos, ask)
}

/// Makes those whose time has come, and answers when to come back.
pub fn make_due(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    for plan in repos.flag_plans().due(ask.now)? {
        let by = plan.decided_by.as_ref().unwrap_or(&plan.made_by);
        // One that does not fit any more must not stop the others.
        let state = match make(&plan, by, repos, ask) {
            Ok(()) => FlagPlanState::Done,
            Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => {
                tell(&plan.flag, repos, ask)?;
                FlagPlanState::Failed
            }
            Err(Stop::Db(fault)) => return Err(fault),
        };
        repos.flag_plans().end(&plan.id, state, None, ask.now)?;
    }
    let hour = after(ask.now, HOUR);
    Ok(repos
        .flag_plans()
        .next_due()?
        .map_or(hour, |due| due.min(hour)))
}

impl Command for PlanFlagChange {
    type Done = FlagChangePlanned;
    const FACTS: Facts = Facts {
        name: "plan_flag_change",
        path: "/api/v1/flags/plans/create",
        title: "Plan a change to a flag",
        description: "Writes down a change to who gets what, for a time or for as soon as it is approved. In the live environment nothing happens until someone who may approve it does. In the test environment it needs a time, and is made then. The steps are made on whatever the flag is set to at that moment, all or none. The step `replace` can't be planned.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            key: "new-heading".to_owned(),
            environment: Environment::Live,
            steps: vec![FlagStep::TurnOn],
            note: "The new season starts.".to_owned(),
            at: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagChangePlanned, Stop> {
        let flag = repos.flags().flag(&self.key)?;
        let flag = flag.ok_or(ProblemCode::NotFound)?;
        let is_live = self.environment == Environment::Live;
        let mut form = Form::default();
        let note = form.maybe_text("note", &self.note, LONGEST_SUMMARY);
        form.check("steps", (1..=MOST_STEPS).contains(&self.steps.len()));
        // It would undo whatever was changed until then, such as turning it off in a hurry.
        let is_whole = |step: &FlagStep| matches!(step, FlagStep::Replace { .. });
        form.check("steps", !self.steps.iter().any(is_whole));
        form.check("at", self.at.map_or(is_live, |at| at > ask.now));
        form.finish()?;
        if repos.flag_plans().waiting()? >= MOST_WAITING {
            return Err(ProblemCode::WrongMoment.into());
        }
        let row = setting_of(&self.key, self.environment, repos)?;
        stepped(&flag, &row, &self.steps, repos, ask)?;
        let plan = PlanRow {
            id: ask.new_id()?,
            flag: flag.key,
            environment: self.environment,
            steps: self.steps.clone(),
            variations: flag.variations,
            note,
            due_at: self.at,
            state: if is_live {
                FlagPlanState::Asked
            } else {
                FlagPlanState::Planned
            },
            made_by: ask.person()?.clone(),
            made_at: ask.now,
            decided_by: None,
        };
        repos.flag_plans().add(&plan)?;
        if let Some(at) = self.at.filter(|_| !is_live) {
            repos.jobs().wake(JobName::ChangeFlags, at)?;
        }
        tell(&plan.flag, repos, ask)?;
        Ok(FlagChangePlanned {
            flag_plan_id: plan.id,
        })
    }
}

impl Command for ApproveFlagPlan {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "approve_flag_plan",
        path: "/api/v1/flags/plans/approve",
        title: "Approve a planned change to a flag",
        description: "Lets a change to a live flag happen: at its time, or right now if it has none or the time has passed. A flag that needs two people takes this only from someone who did not plan it.",
        from: CalledFrom::OwnPages,
        // A proposal of it would not say what it approves. An agent proposes `set_flag`.
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            flag_plan_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        approves()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let plan = repos.flag_plans().plan(&self.flag_plan_id)?;
        let plan = plan.ok_or(ProblemCode::NotFound)?;
        if plan.state != FlagPlanState::Asked {
            return Err(ProblemCode::WrongMoment.into());
        }
        let flag = repos.flags().flag(&plan.flag)?;
        let flag = flag.ok_or(ProblemCode::NotFound)?;
        let by = ask.person()?;
        if plan.made_by == *by {
            check_alone(&flag, plan.environment)?;
        }
        if let Some(due) = plan.due_at.filter(|due| *due > ask.now) {
            repos.flag_plans().approve(&plan.id, by)?;
            repos.jobs().wake(JobName::ChangeFlags, due)?;
            tell(&plan.flag, repos, ask)?;
        } else {
            make(&plan, by, repos, ask)?;
            let done = FlagPlanState::Done;
            repos.flag_plans().end(&plan.id, done, Some(by), ask.now)?;
        }
        Ok(Done {})
    }
}

/// Whoever planned it takes it back until it is approved. Afterwards others count on it.
fn check_may_cancel(plan: &PlanRow, ask: &Ask<'_>) -> Result<(), Stop> {
    let waits_for_approval = plan.state == FlagPlanState::Asked;
    let is_test = plan.environment == Environment::Test;
    if is_test || waits_for_approval && plan.made_by == *ask.person()? {
        return Ok(());
    }
    if ask.actor.meets(&approves()).is_err() {
        return Err(ProblemCode::NotAllowed.into());
    }
    if matches!(ask.actor, Actor::Agent { .. }) {
        return Err(ProblemCode::NeedsPerson.into());
    }
    Ok(())
}

impl Command for CancelFlagPlan {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "cancel_flag_plan",
        path: "/api/v1/flags/plans/cancel",
        title: "Cancel a planned change to a flag",
        description: "Ends a change before it is made. Whoever planned it can do this until it is approved. After that, and for what others planned, it takes someone who may approve it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            flag_plan_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(plan) = repos.flag_plans().plan(&self.flag_plan_id)? else {
            return Ok(About::default());
        };
        let is_test = plan.environment == Environment::Test;
        let waits_for_the_maker =
            plan.state == FlagPlanState::Asked && ask.person().ok() == Some(&plan.made_by);
        let lets_go = is_test || waits_for_the_maker;
        let mut permissions = vec![Permission::MarketingEdit];
        if !lets_go {
            permissions.push(Permission::MarketingApprove);
        }
        let mut about = about::takes(permissions, self.risk());
        about.needs_person = !lets_go;
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let plan = repos.flag_plans().plan(&self.flag_plan_id)?;
        let plan = plan.ok_or(ProblemCode::NotFound)?;
        if !matches!(plan.state, FlagPlanState::Asked | FlagPlanState::Planned) {
            return Err(ProblemCode::WrongMoment.into());
        }
        check_may_cancel(&plan, ask)?;
        let by = Some(ask.person()?);
        let cancelled = FlagPlanState::Cancelled;
        repos.flag_plans().end(&plan.id, cancelled, by, ask.now)?;
        tell(&plan.flag, repos, ask)?;
        Ok(Done {})
    }
}

/// Of one flag, or of all.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlagPlans {
    #[serde(default)]
    pub key: Option<String>,
}

impl Query for ListFlagPlans {
    type Answer = FlagPlans;
    const FACTS: Facts = Facts {
        name: "list_flag_plans",
        path: "/api/v1/flags/plans",
        title: "Planned changes to flags",
        description: "The changes to flags that wait for approval or for their time, and the last ones that were made, cancelled or did not fit any more.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self { key: None }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagPlans, Stop> {
        let items = repos.flag_plans().plans(self.key.as_deref(), OVER)?;
        Ok(FlagPlans { items })
    }
}

/// A live flag that needs two people is changed by a plan that another one approves.
pub fn check_alone(flag: &FlagRow, environment: Environment) -> Result<(), Refusal> {
    if flag.two_people && environment == Environment::Live {
        return Err(ProblemCode::NeedsSecondPerson.into());
    }
    Ok(())
}
