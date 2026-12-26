//! Tests on a flag, from the marketer who plans one to the visitors who are counted.

use jiff::ToSpan as _;
use openmind_contract::flag_tests::{
    ChangeFlagTest, ChangeMetric, CreateFlagTest, CreateMetric, FlagTestCreated, FlagTestFound,
    FlagTestInfo, FlagTestPlan, FlagTestResults, FlagTestState, NoteFlagSeen, StartFlagTest,
    StopFlagTest, TrackFlagEvent, WhenWorse, WhyEnded,
};
use openmind_contract::flags::FlagValues;
use openmind_core::flag::{Environment, Serve};
use openmind_core::id::FlagTest;
use openmind_core::measure::{Counting, Method, Says};
use serde_json::{Value, json};

use super::flags::{Site, everyone, sent};
use super::office::{ANA, BO, CY, wrong};
use super::second_factor::read;
use super::*;
use crate::flags::asking::EvaluateFlags;
use crate::flags::comparing::GetFlagTestResults;

const EVENT: &str = "trial-form-sent";

fn half() -> Value {
    json!({ "type": "set_otherwise", "serve": { "type": "split", "shares": [
        { "variation": "off", "share_bps": 5_000 }, { "variation": "on", "share_bps": 5_000 },
    ]}})
}

/// 40% for an hour, then everyone.
fn gradual(site: &Site, share: u16) -> Value {
    json!({ "type": "set_otherwise", "serve": { "type": "gradual", "from": "off", "to": "on",
        "starts_at": site.0.now, "steps": [{ "share_bps": share, "minutes": 60 }],
    }})
}

fn plan(change: impl FnOnce(&mut FlagTestPlan)) -> FlagTestPlan {
    let mut plan = CreateFlagTest::example().plan;
    plan.judging.method = Method::Sequential;
    plan.visitors = 20;
    change(&mut plan);
    plan
}

impl Site {
    fn testing(serve: &Value) -> Self {
        let site = Self::new();
        site.set(&json!([{ "type": "turn_on" }, serve]));
        assert!(site.0.act(BO, &CreateMetric::example()).is_ok());
        site
    }

    fn makes(&self, plan: FlagTestPlan) -> Id<FlagTest> {
        let test = CreateFlagTest {
            plan,
            ..CreateFlagTest::example()
        };
        read::<FlagTestCreated>(self.0.act(BO, &test)).flag_test_id
    }

    fn start(&self, test: &Id<FlagTest>) -> Outcome {
        let flag_test_id = test.clone();
        let version = self.result(test).test.version;
        self.0.act(
            BO,
            &StartFlagTest {
                flag_test_id,
                version,
            },
        )
    }

    fn runs(&self, plan: FlagTestPlan) -> Id<FlagTest> {
        let test = self.makes(plan);
        let started = self.start(&test);
        assert!(started.is_ok(), "{started:?}");
        test
    }

    fn result(&self, test: &Id<FlagTest>) -> FlagTestResults {
        let flag_test_id = test.clone();
        let query = GetFlagTestResults { flag_test_id };
        read(sent(&query, |sent| {
            self.0.ask::<GetFlagTestResults>(BO, sent)
        }))
    }

    fn test(&self, test: &Id<FlagTest>) -> FlagTestInfo {
        self.result(test).test
    }

    fn found(&self, test: &Id<FlagTest>) -> FlagTestFound {
        self.result(test).found.unwrap()
    }

    /// The page shows the flag to someone who is not signed in, and they do it or not.
    fn visits(&self, by: u8, visitor: &str, does: impl FnOnce(&str) -> bool) -> Option<String> {
        let query = EvaluateFlags {
            visitor: Some(visitor.to_owned()),
            who: None,
            ..EvaluateFlags::example()
        };
        let given: FlagValues = read(sent(&query, |sent| self.0.ask::<EvaluateFlags>(by, sent)));
        let given = given.flags.into_values().next().unwrap();
        let seen = NoteFlagSeen {
            flag_test_id: given.flag_test_id?,
            variation: given.variation.clone(),
            visitor: Some(visitor.to_owned()),
        };
        assert!(self.0.act(by, &seen).is_ok());
        if does(&given.variation) {
            self.sends(by, visitor);
        }
        Some(given.variation)
    }

    fn sends(&self, by: u8, visitor: &str) {
        let event = TrackFlagEvent {
            visitor: Some(visitor.to_owned()),
            ..TrackFlagEvent::example()
        };
        assert_eq!(event.event, EVENT);
        assert!(self.0.act(by, &event).is_ok());
    }

    /// Many visitors, of whom all with this variation do it and the others never.
    fn crowd(&self, number: u32, who_does: &str) {
        for visitor in 0..number {
            self.visits(CY, &format!("visitor-{visitor}"), |given| given == who_does);
        }
    }

    fn serves(&self) -> Serve {
        self.flag("new-heading").live.setting.otherwise
    }

    fn passes(&mut self, minutes: i64) {
        self.0.now = self.0.now.checked_add(minutes.minutes()).unwrap();
        self.0.run_jobs();
    }
}

fn fields(outcome: Outcome) -> Vec<String> {
    wrong(outcome).into_iter().map(|(field, _)| field).collect()
}

#[test]
fn a_test_counts_who_saw_what_and_finds_the_better_one() {
    let mut site = Site::testing(&half());
    assert_eq!(site.visits(CY, "early", |_| true), None, "nothing runs yet");
    let test = site.runs(plan(|_| {}));
    site.crowd(80, "on");
    let found = site.found(&test);
    assert_eq!(found.seen.iter().sum::<u32>(), 80);
    let on = "on".to_owned();
    assert_eq!(found.says, Says::Better { variation: on });
    let metric = &found.metrics[0];
    assert_eq!(metric.readings[1].value, Some(1.0));
    // The same visitor again changes nothing, and neither does staff.
    site.crowd(5, "on");
    assert_eq!(site.visits(BO, "at-work", |_| true), None);
    assert_eq!(site.found(&test), found);
    // Too late, and not seen before.
    site.passes(60 * 24 * 7 + 1);
    let off = (0..80).map(|visitor| format!("visitor-{visitor}"));
    off.for_each(|visitor| site.sends(CY, &visitor));
    site.sends(CY, "never-seen");
    assert_eq!(site.found(&test).metrics, found.metrics);
}

#[test]
fn what_was_found_stays_when_the_marks_of_the_visitors_go() {
    let mut site = Site::testing(&half());
    let test = site.runs(plan(|_| {}));
    site.crowd(60, "on");
    let stop = |keep: Option<&str>| StopFlagTest {
        flag_test_id: test.clone(),
        keep: keep.map(str::to_owned),
        version: site.test(&test).version,
    };
    let refused = site.0.act(BO, &stop(Some("on")));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert_eq!(fields(site.0.act(ANA, &stop(Some("blue")))), ["keep"]);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    let found = site.found(&test);
    assert!(site.0.act(ANA, &stop(Some("on"))).is_ok());
    assert_eq!(site.visits(CY, "late", |_| true), None);
    let variation = "on".to_owned();
    assert_eq!(site.serves(), Serve::One { variation });
    site.passes(60 * 24 * 31);
    let marks = "SELECT (SELECT count(*) FROM flag_test_units)
        + (SELECT count(*) FROM flag_test_values) AS n";
    assert_eq!(site.0.studio.count(marks), 0);
    let over = site.result(&test);
    assert_eq!(over.test.why_ended, Some(WhyEnded::Stopped));
    assert_eq!(over.found, Some(found));
}

#[test]
fn a_release_goes_back_by_itself_when_a_measure_gets_worse() {
    let site = Site::testing(&half());
    let mut site = Site { ..site };
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::GoBack)));
    site.crowd(150, "off");
    let seen = site.found(&test).seen;
    assert!(seen.iter().all(|seen| (40..=80).contains(seen)), "{seen:?}");
    site.passes(5);
    let over = site.test(&test);
    assert_eq!(over.why_ended, Some(WhyEnded::GotWorse));
    assert_eq!(over.worse_metric.as_deref(), Some("trial-booked"));
    let variation = "off".to_owned();
    assert_eq!(site.serves(), Serve::One { variation });
}

#[test]
fn a_release_without_harm_reaches_everyone_and_its_test_ends() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::GoBack)));
    site.crowd(150, "nobody");
    site.passes(55);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.passes(6);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::Finished));
    assert_eq!(site.heading("anyone", &json!({})).unwrap(), "on");
}

#[test]
fn a_release_that_hardly_anyone_saw_is_held_before_it_reaches_everyone() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::GoBack)));
    site.crowd(10, "nobody");
    site.passes(55);
    let held_at = Some(site.0.now);
    assert!(matches!(site.serves(), Serve::Gradual(gradual) if gradual.held_at == held_at));
    // It goes on counting.
    site.passes(60);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
}

#[test]
fn whoever_changes_what_is_tested_ends_the_test() {
    let site = Site::testing(&half());
    let test = site.runs(plan(|_| {}));
    site.crowd(10, "on");
    site.set(&json!([{ "type": "turn_off" }]));
    site.set(
        &json!([{ "type": "turn_on" }, { "type": "choose", "chosen": {
        "kind": "visitor", "key": "a", "variation": "on" } }]),
    );
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.set(&json!([everyone("on")]));
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::FlagChanged));
    assert_eq!(site.found(&test).seen.iter().sum::<u32>(), 10);
}

#[test]
fn a_test_needs_something_to_compare() {
    let site = Site::testing(&everyone("on"));
    let test = site.makes(plan(|_| {}));
    assert_eq!(fields(site.start(&test)), ["rule_id"]);
    // More than half can't be compared with as many who have the old one.
    site.set(&json!([gradual(&site, 6_000)]));
    assert_eq!(fields(site.start(&test)), ["rule_id"]);
    site.set(&json!([half()]));
    let hold = site.makes(plan(|plan| plan.when_worse = Some(WhenWorse::Hold)));
    assert_eq!(fields(site.start(&hold)), ["plan.when_worse"]);
    let no_present = site.makes(plan(|plan| plan.present = "blue".to_owned()));
    assert_eq!(fields(site.start(&no_present)), ["plan.present"]);
    assert!(site.start(&test).is_ok());
    let second = site.makes(plan(|_| {}));
    assert_eq!(fields(site.start(&second)), ["rule_id"]);
    let change = ChangeFlagTest {
        flag_test_id: test.clone(),
        plan: plan(|_| {}),
        version: site.test(&test).version,
    };
    let refused = site.0.act(BO, &change);
    assert_eq!(code(refused), Some(ProblemCode::WrongMoment));
}

#[test]
fn a_metric_must_be_there_and_counts_the_same_for_ever() {
    let site = Site::testing(&half());
    let without = |metrics: &[&str]| CreateFlagTest {
        plan: plan(|plan| plan.metrics = metrics.iter().map(|&key| key.to_owned()).collect()),
        ..CreateFlagTest::example()
    };
    for metrics in [&[][..], &["nothing"], &["trial-booked", "trial-booked"]] {
        assert_eq!(fields(site.0.act(BO, &without(metrics))), ["plan.metrics"]);
    }
    let again = site.0.act(BO, &CreateMetric::example());
    assert_eq!(fields(again), ["key"]);
    let mut odd = CreateMetric::example();
    odd.measure.counting = Counting::Steps {
        events: vec![EVENT.to_owned()],
    };
    assert_eq!(fields(site.0.act(BO, &odd)), ["counting.event"]);
    let archive = ChangeMetric {
        is_archived: true,
        ..ChangeMetric::example()
    };
    assert!(site.0.act(BO, &archive).is_ok());
    let refused = site.0.act(BO, &without(&["trial-booked"]));
    assert_eq!(fields(refused), ["plan.metrics"]);
}

#[test]
fn a_page_can_not_say_what_only_openmind_knows() {
    let site = Site::testing(&half());
    let paid = TrackFlagEvent {
        event: "order-paid".to_owned(),
        amount: Some(1_000_000),
        visitor: None,
    };
    assert_eq!(fields(site.0.act(CY, &paid)), ["event"]);
}

#[test]
fn an_agent_plans_and_starts_a_test_but_does_not_pick_the_winner() {
    let site = Site::testing(&half());
    let test = site.runs(plan(|_| {}));
    let agent = super::flags::agent_of_ana();
    let ask = Ask {
        now: site.0.now,
        ..site.0.studio.ask(&agent)
    };
    let stop = |keep: Option<&str>, key: &str| {
        let command = StopFlagTest {
            flag_test_id: test.clone(),
            keep: keep.map(str::to_owned),
            version: 2,
        };
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(&command).unwrap()),
            idempotency_key: Some(key),
        };
        code(execute::<StopFlagTest>(&site.0.studio.store, &ask, sent))
    };
    let refused = stop(Some("on"), "an-agent-keeps-it");
    assert_eq!(refused, Some(ProblemCode::NeedsPerson));
    assert_eq!(stop(None, "an-agent-stops-it"), None);
    assert_eq!(site.flag("new-heading").test.version, 1);
    assert_eq!(site.test(&test).environment, Environment::Live);
}
