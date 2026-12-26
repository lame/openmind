//! Changes to flags that wait for a time or a second person, and addresses that pull a flag.

use jiff::ToSpan as _;
use openmind_contract::flags::{
    ApproveFlagPlan, CancelFlagPlan, ChangeFlag, CreateFlagTrigger, FlagChangePlanned, FlagHistory,
    FlagPlanInfo, FlagPlanState, FlagPlans, FlagState, FlagTriggers, GetFlagHistory,
    PlanFlagChange, RemoveFlagTrigger, SetFlagState,
};
use openmind_core::flag::{Environment, FlagStep};
use openmind_core::id::{FlagPlan, FlagTrigger, Id};
use serde_json::json;

use super::flags::{Site, sent, steps};
use super::office::{ANA, BO, wrong};
use super::second_factor::read;
use super::*;
use crate::action::Stop;
use crate::flags::plans::ListFlagPlans;
use crate::flags::triggers::{ListFlagTriggers, PULLED_AT, pull_at};
use crate::sign_in::Caller;

impl Site {
    fn plan(&self, by: u8, plan: &PlanFlagChange) -> Id<FlagPlan> {
        let made: FlagChangePlanned = read(self.0.act(by, plan));
        made.flag_plan_id
    }

    fn approve(&self, by: u8, plan: &Id<FlagPlan>) -> Option<ProblemCode> {
        let flag_plan_id = plan.clone();
        code(self.0.act(by, &ApproveFlagPlan { flag_plan_id }))
    }

    fn cancel(&self, by: u8, plan: &Id<FlagPlan>) -> Option<ProblemCode> {
        let flag_plan_id = plan.clone();
        code(self.0.act(by, &CancelFlagPlan { flag_plan_id }))
    }

    fn planned(&self, plan: &Id<FlagPlan>) -> FlagPlanInfo {
        let all: FlagPlans = read(self.0.look::<ListFlagPlans>(BO));
        let mut items = all.items.into_iter();
        items.find(|one| one.flag_plan_id == *plan).unwrap()
    }

    fn is_on(&self, environment: Environment) -> bool {
        let flag = self.flag("new-heading");
        match environment {
            Environment::Live => flag.live.setting.is_on,
            Environment::Test => flag.test.setting.is_on,
        }
    }

    fn two_people(&self, by: u8, needs: bool) -> Option<ProblemCode> {
        let change = ChangeFlag {
            two_people: Some(needs),
            version: self.flag("new-heading").version,
            ..ChangeFlag::example()
        };
        code(self.0.act(by, &change))
    }

    fn turn(&self, by: u8, step: FlagStep) -> Option<ProblemCode> {
        let steps = serde_json::to_value([step]).unwrap();
        code(self.0.act(by, &self.setting(Environment::Live, &steps)))
    }

    fn last_change(&self) -> openmind_contract::flags::FlagChange {
        let history: FlagHistory = read(sent(&GetFlagHistory::example(), |sent| {
            self.0.ask::<GetFlagHistory>(BO, sent)
        }));
        history.items.into_iter().next().unwrap()
    }

    fn trigger(&self, turns_on: bool) -> TriggerAnswer {
        let ask = CreateFlagTrigger {
            turns_on,
            ..CreateFlagTrigger::example()
        };
        let made = self.0.act(ANA, &ask).unwrap();
        serde_json::from_str(&made.body).unwrap()
    }

    fn pull(&self, address: &str) -> Option<ProblemCode> {
        let ask = Ask {
            now: self.0.now,
            ..self.0.studio.ask(&Caller::TRIGGER.actor)
        };
        let (_, secret) = address.split_once(PULLED_AT).unwrap();
        match pull_at(&self.0.studio.store, &ask, secret) {
            Ok(()) => None,
            Err(Stop::Refused(refusal)) => Some(refusal.code),
            Err(other) => panic!("{other:?}"),
        }
    }
}

/// What the answer that is shown once holds.
#[derive(serde::Deserialize)]
struct TriggerAnswer {
    flag_trigger_id: Id<FlagTrigger>,
    address: String,
}

fn at(site: &Site, hours: i64) -> Timestamp {
    site.0.now.checked_add(hours.hours()).unwrap()
}

#[test]
fn a_planned_change_waits_for_approval_and_then_for_its_time() {
    let mut site = Site::new();
    let due = at(&site, 2);
    let plan = site.plan(
        BO,
        &PlanFlagChange {
            at: Some(due),
            ..PlanFlagChange::example()
        },
    );
    assert_eq!(site.approve(BO, &plan), Some(ProblemCode::NotAllowed));
    assert_eq!(site.approve(ANA, &plan), None);
    assert_eq!(site.approve(ANA, &plan), Some(ProblemCode::WrongMoment));
    site.0.run_jobs();
    assert_eq!(site.planned(&plan).state, FlagPlanState::Planned);
    assert!(!site.is_on(Environment::Live));
    site.0.now = due;
    site.0.run_jobs();
    assert!(site.is_on(Environment::Live));
    let over = site.planned(&plan);
    assert_eq!(
        (over.state, over.ended_at),
        (FlagPlanState::Done, Some(due))
    );
    let change = site.last_change();
    assert_eq!(change.note, "The new season starts.");
    assert_eq!(change.changed_by, Some(id(ANA)));
}

#[test]
fn a_change_whose_time_passed_is_not_made_until_it_is_approved() {
    let mut site = Site::new();
    let due = at(&site, 1);
    let plan = site.plan(
        BO,
        &PlanFlagChange {
            at: Some(due),
            ..PlanFlagChange::example()
        },
    );
    site.0.now = at(&site, 3);
    site.0.run_jobs();
    assert!(!site.is_on(Environment::Live));
    assert_eq!(site.approve(ANA, &plan), None);
    assert!(site.is_on(Environment::Live));
}

#[test]
fn a_plan_for_the_test_environment_needs_a_time_but_no_approval() {
    let mut site = Site::new();
    let without = PlanFlagChange {
        environment: Environment::Test,
        ..PlanFlagChange::example()
    };
    let fields = wrong(site.0.act(BO, &without));
    let fields: Vec<_> = fields.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["at"]);
    let due = at(&site, 1);
    let plan = site.plan(
        BO,
        &PlanFlagChange {
            at: Some(due),
            ..without
        },
    );
    assert_eq!(site.planned(&plan).state, FlagPlanState::Planned);
    site.0.now = due;
    site.0.run_jobs();
    assert!(site.is_on(Environment::Test));
    assert!(!site.is_on(Environment::Live));
}

#[test]
fn a_plan_that_no_longer_fits_changes_nothing_and_does_not_stop_the_next() {
    let mut site = Site::new();
    let rule = json!([{ "type": "add_rule", "rule": {
        "id": "florida", "serve": { "type": "one", "variation": "on" },
        "all": [{ "attribute": "region", "is": "one_of", "values": ["FL"] }],
    }}]);
    site.set(&rule);
    let due = at(&site, 1);
    let remove = json!([{ "type": "remove_rule", "rule_id": "florida" }]);
    let plans = [steps(&remove), vec![FlagStep::TurnOn]].map(|steps| {
        site.plan(
            BO,
            &PlanFlagChange {
                steps,
                at: Some(due),
                ..PlanFlagChange::example()
            },
        )
    });
    for plan in &plans {
        assert_eq!(site.approve(ANA, plan), None);
    }
    site.set(&remove);
    site.0.now = due;
    site.0.run_jobs();
    let states = plans.map(|plan| site.planned(&plan).state);
    assert_eq!(states, [FlagPlanState::Failed, FlagPlanState::Done]);
    assert!(site.is_on(Environment::Live));
}

#[test]
fn only_who_approves_cancels_what_was_approved() {
    let mut site = Site::new();
    let due = at(&site, 1);
    let later = PlanFlagChange {
        at: Some(due),
        ..PlanFlagChange::example()
    };
    let own = site.plan(BO, &later);
    assert_eq!(site.cancel(BO, &own), None);
    let approved = site.plan(BO, &later);
    assert_eq!(site.approve(ANA, &approved), None);
    assert_eq!(site.cancel(BO, &approved), Some(ProblemCode::NotAllowed));
    assert_eq!(site.cancel(ANA, &approved), None);
    assert_eq!(site.cancel(ANA, &approved), Some(ProblemCode::WrongMoment));
    site.0.now = due;
    site.0.run_jobs();
    assert!(!site.is_on(Environment::Live));
}

#[test]
fn a_flag_that_needs_two_people_is_never_changed_by_one() {
    let site = Site::new();
    assert_eq!(site.two_people(BO, true), None);
    // Only whoever runs the company ends it.
    assert_eq!(site.two_people(BO, false), Some(ProblemCode::NotAllowed));
    let alone = Some(ProblemCode::NeedsSecondPerson);
    assert_eq!(site.turn(ANA, FlagStep::TurnOn), alone);
    let own = site.plan(ANA, &PlanFlagChange::example());
    assert_eq!(site.approve(ANA, &own), alone);
    let by_bo = site.plan(BO, &PlanFlagChange::example());
    assert_eq!(site.approve(ANA, &by_bo), None);
    assert!(site.is_on(Environment::Live));
    let states = [&own, &by_bo].map(|plan| site.planned(plan).state);
    assert_eq!(states, [FlagPlanState::Asked, FlagPlanState::Done]);
    // Turning it off must be quick.
    assert_eq!(site.turn(BO, FlagStep::TurnOff), None);
    assert_eq!(site.two_people(ANA, false), None);
}

#[test]
fn one_that_needs_two_people_does_not_come_back_turned_on() {
    let site = Site::new();
    assert_eq!(site.turn(ANA, FlagStep::TurnOn), None);
    assert_eq!(site.two_people(ANA, true), None);
    let state = |state| {
        let change = SetFlagState {
            state,
            version: site.flag("new-heading").version,
            ..SetFlagState::example()
        };
        code(site.0.act(ANA, &change))
    };
    assert_eq!(state(FlagState::Archived), None);
    let alone = Some(ProblemCode::NeedsSecondPerson);
    assert_eq!(state(FlagState::Active), alone);
    assert_eq!(site.turn(ANA, FlagStep::TurnOff), None);
    assert_eq!(state(FlagState::Active), None);
}

#[test]
fn a_service_turns_a_flag_off_at_its_address() {
    let site = Site::new();
    site.set(&json!([{ "type": "turn_on" }]));
    let made = site.trigger(false);
    assert_eq!(site.pull(&made.address), None);
    assert!(!site.is_on(Environment::Live));
    let change = site.last_change();
    assert_eq!(change.changed_by, None);
    assert_eq!(change.note, made.flag_trigger_id.as_str());
    // Again changes nothing, and is no fault.
    assert_eq!(site.pull(&made.address), None);
    assert_eq!(site.last_change().version, change.version);
    let all: FlagTriggers = read(site.0.look::<ListFlagTriggers>(BO));
    let uses: Vec<_> = all
        .items
        .iter()
        .map(|one| (one.uses, one.used_at))
        .collect();
    assert_eq!(uses, [(2, Some(site.0.now))]);
}

#[test]
fn an_address_that_was_ended_or_guessed_does_nothing() {
    let site = Site::new();
    let made = site.trigger(true);
    assert_eq!(site.pull("/t/guessed"), Some(ProblemCode::NotFound));
    let end = RemoveFlagTrigger {
        flag_trigger_id: made.flag_trigger_id,
    };
    assert_eq!(code(site.0.act(BO, &end)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(site.0.act(ANA, &end)), None);
    assert_eq!(site.pull(&made.address), Some(ProblemCode::NotFound));
    assert!(!site.is_on(Environment::Live));
}

#[test]
fn an_address_never_stands_in_for_the_second_person() {
    let site = Site::new();
    let on = site.trigger(true);
    let off = site.trigger(false);
    assert_eq!(site.two_people(ANA, true), None);
    let alone = Some(ProblemCode::NeedsSecondPerson);
    assert_eq!(site.pull(&on.address), alone);
    let another = CreateFlagTrigger {
        turns_on: true,
        ..CreateFlagTrigger::example()
    };
    assert_eq!(code(site.0.act(ANA, &another)), alone);
    assert_eq!(site.pull(&off.address), None);
}
