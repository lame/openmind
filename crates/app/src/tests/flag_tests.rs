//! Tests on a flag, from the marketer who plans one to the visitors who are counted.

use std::collections::BTreeMap;

use jiff::ToSpan as _;
use openmind_contract::flag_tests::{
    ChangeFlagTest, ChangeMetric, CreateFlagTest, CreateMetric, FlagTestCreated, FlagTestFound,
    FlagTestInfo, FlagTestPlan, FlagTestResults, FlagTestState, FlagTestVisitors, NoteFlagSeen,
    StartFlagTest, StopFlagTest, TrackFlagEvent, WhenWorse, WhyEnded,
};
use openmind_contract::flags::{
    CreateFlag, FlagState, FlagUse, FlagValues, NoteFlagsShown, SetFlag, SetFlagState,
};
use openmind_core::flag::{By, Environment, Serve, Who};
use openmind_core::id::FlagTest;
use openmind_core::measure::{Counting, Measure, Method, Says};
use openmind_testkit::messages::Mailbox;
use serde_json::{Value, json};

use super::flags::{Site, everyone, sent};
use super::office::{ANA, BO, CY, wrong};
use super::second_factor::read;
use super::*;
use crate::flags::asking::EvaluateFlags;
use crate::flags::comparing::GetFlagTestResults;
use crate::flags::using::GetFlagUse;
use crate::flags::visitors::ListFlagTestVisitors;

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

/// The page says where they are, and more than it should.
fn country_of(visitor: &str) -> Who {
    let country = if visitor.len().is_multiple_of(2) {
        "US"
    } else {
        "CA"
    };
    let who = json!({ "visitor": { "key": visitor, "country": country, "name": "Somebody" },
        "person": { "key": "x", "level": "Made up" } });
    serde_json::from_value(who).unwrap()
}

fn by(kind: &str, attribute: &str) -> By {
    By {
        kind: kind.to_owned(),
        attribute: Some(attribute.to_owned()),
    }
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
            who: Some(country_of(visitor)),
        };
        assert!(self.0.act(by, &seen).is_ok());
        if does(&given.variation) {
            self.sends(by, visitor);
        }
        Some(given.variation)
    }

    fn sends(&self, by: u8, visitor: &str) {
        let event = TrackFlagEvent {
            event_id: format!("event-of-{visitor}"),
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

/// Sends what waits, and answers to whom and about what.
fn told(site: &Site) -> Vec<String> {
    let address = "INSERT OR IGNORE INTO contact_points
        (contact_point_id, person_id, kind, value, is_primary)
        VALUES ('cpt_ana', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1)";
    site.0.studio.script(address);
    let mail = Mailbox::default();
    super::marketing::runs_at(&site.0, &site.0.now.to_string(), &mail);
    let sent = mail.sent.borrow();
    let lines = sent
        .iter()
        .map(|one| format!("{} {}", one.to.as_str(), one.subject));
    lines.collect()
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
    assert_eq!(
        told(&site),
        ["ana@example.com New heading: the change was taken back"]
    );
}

#[test]
fn an_email_that_helps_no_one_any_more_is_not_sent() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::GoBack)));
    site.crowd(10, "nobody");
    site.passes(55);
    site.set(&json!([{ "type": "go_on" }]));
    assert_eq!(told(&site), [""; 0], "a person let it go on already");
    site.passes(5);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::TooFew));
    let gone = "DELETE FROM role_grants WHERE person_id = 'per_00000000010000000000000000'";
    site.0.studio.script(gone);
    assert_eq!(told(&site), [""; 0], "they do no marketing any more");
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
    assert_eq!(
        told(&site),
        ["ana@example.com New heading: the change stands still"]
    );
    // It goes on counting.
    site.passes(60);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.crowd(150, "nobody");
    site.set(&json!([{ "type": "go_on" }]));
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.passes(4);
    assert_ne!(site.heading("anyone", &json!({})), None);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.passes(5);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::Finished));
}

#[test]
fn a_release_stands_still_when_a_measure_gets_worse() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::Hold)));
    site.crowd(150, "off");
    site.passes(5);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::GotWorse));
    let held_at = Some(site.0.now);
    assert!(matches!(site.serves(), Serve::Gradual(gradual) if gradual.held_at == held_at));
}

#[test]
fn a_release_is_held_when_the_shares_are_wrong() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::GoBack)));
    // The page fails for those who have the new one, before it can say so.
    for visitor in 0..150 {
        let visitor = format!("visitor-{visitor}");
        if site.heading(&visitor, &json!({})).as_deref() == Some("off") {
            site.visits(CY, &visitor, |_| false);
        }
    }
    site.passes(5);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::SharesWrong));
    assert!(matches!(site.serves(), Serve::Gradual(gradual) if gradual.held_at.is_some()));
}

#[test]
fn a_job_that_comes_late_says_that_too_few_came() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|plan| plan.when_worse = Some(WhenWorse::GoBack)));
    site.crowd(10, "nobody");
    site.passes(61);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::TooFew));
}

#[test]
fn a_test_that_nobody_watches_ends_with_the_change_or_after_92_days() {
    let mut site = Site::testing(&half());
    site.set(&json!([gradual(&site, 4_000)]));
    let test = site.runs(plan(|_| {}));
    site.passes(5);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.passes(55);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::Finished));
    site.set(&json!([half()]));
    let test = site.runs(plan(|_| {}));
    site.passes(60 * 24 * 91);
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.passes(60 * 24);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::Finished));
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

fn from_the_us(id: &str, serve: &Value) -> Value {
    json!({ "id": id, "serve": serve["serve"], "all": [
        { "attribute": "country", "is": "one_of", "values": [id] },
    ]})
}

#[test]
fn whoever_changes_who_comes_to_what_is_tested_ends_the_test() {
    let site = Site::testing(&everyone("off"));
    let rule =
        |id: &str, serve: &Value| json!({ "type": "add_rule", "rule": from_the_us(id, serve) });
    site.set(&json!([rule("us", &half())]));
    let of_rule = |site: &Site| {
        let test = CreateFlagTest {
            plan: plan(|_| {}),
            rule_id: Some("us".to_owned()),
            ..CreateFlagTest::example()
        };
        let test = read::<FlagTestCreated>(site.0.act(BO, &test)).flag_test_id;
        assert!(site.start(&test).is_ok());
        test
    };
    let test = of_rule(&site);
    // What comes after the rule is none of its business.
    site.set(&json!([rule("ca", &everyone("on")), everyone("on")]));
    assert_eq!(site.test(&test).state, FlagTestState::Running);
    site.set(&json!([{ "type": "move_rule", "rule_id": "ca", "place": 0 }]));
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::FlagChanged));
    let test = of_rule(&site);
    let mut other = from_the_us("us", &half());
    other["all"][0]["values"] = json!(["mx"]);
    site.set(&json!([{ "type": "change_rule", "rule": other }]));
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::FlagChanged));
}

#[test]
fn a_flag_that_pages_can_not_ask_for_is_not_tested() {
    let site = Site::testing(&half());
    let shows = |for_sites: bool| {
        let command = SetFlagState {
            key: "new-heading".to_owned(),
            state: FlagState::Active,
            for_sites,
            version: site.flag("new-heading").version,
        };
        assert!(site.0.act(ANA, &command).is_ok());
    };
    let test = site.runs(plan(|_| {}));
    shows(false);
    assert_eq!(site.test(&test).why_ended, Some(WhyEnded::FlagChanged));
    let test = site.makes(plan(|_| {}));
    assert_eq!(code(site.start(&test)), Some(ProblemCode::WrongMoment));
    shows(true);
    assert!(site.start(&test).is_ok());
}

#[test]
fn what_a_page_says_twice_or_wrongly_does_not_count() {
    let site = Site::testing(&half());
    let how_often = CreateMetric {
        key: "forms-sent".to_owned(),
        measure: Measure {
            counting: Counting::HowOften {
                event: EVENT.to_owned(),
            },
            ..CreateMetric::example().measure
        },
        ..CreateMetric::example()
    };
    assert!(site.0.act(BO, &how_often).is_ok());
    let test = site.runs(plan(|plan| {
        plan.metrics = vec!["forms-sent".to_owned()];
    }));
    let given = site.visits(CY, "somebody", |_| true).unwrap();
    site.sends(CY, "somebody");
    let times = "SELECT sum(times) AS n FROM flag_test_values";
    assert_eq!(site.0.studio.count(times), 1);
    let event = TrackFlagEvent {
        event_id: "another".to_owned(),
        visitor: Some("somebody".to_owned()),
        ..TrackFlagEvent::example()
    };
    assert!(site.0.act(CY, &event).is_ok());
    assert_eq!(site.0.studio.count(times), 2);
    // A visitor has one number for each metric, so it is counted under the new one alone.
    let values = "SELECT sum(visitors) AS n FROM flag_test_sums";
    assert_eq!(site.0.studio.count(values), 1);
    let other = if given == "on" { "off" } else { "on" };
    for (visitor, variation) in [("somebody", other), ("nobody-yet", "blue")] {
        let seen = NoteFlagSeen {
            flag_test_id: test.clone(),
            variation: variation.to_owned(),
            visitor: Some(visitor.to_owned()),
            who: None,
        };
        assert!(site.0.act(CY, &seen).is_ok());
    }
    assert_eq!(site.found(&test).seen.iter().sum::<u32>(), 1);
}

#[test]
fn whoever_works_here_is_not_counted_on_the_website_either() {
    let site = Site::testing(&half());
    let test = site.runs(plan(|_| {}));
    let given = site.heading("a-browser", &json!({})).unwrap();
    let seen = NoteFlagSeen {
        flag_test_id: test.clone(),
        variation: given,
        visitor: Some("a-browser".to_owned()),
        who: None,
    };
    assert!(site.0.act_on_site(BO, &seen).is_ok());
    assert_eq!(site.found(&test).seen, [0, 0]);
    assert!(site.0.act_on_site(CY, &seen).is_ok());
    assert_eq!(site.found(&test).seen.iter().sum::<u32>(), 1);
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
    // Nobody approved that everyone gets one part of a split.
    for does in [WhenWorse::Hold, WhenWorse::GoBack] {
        let watched = site.makes(plan(|plan| plan.when_worse = Some(does)));
        assert_eq!(fields(site.start(&watched)), ["plan.when_worse"]);
    }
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
        event_id: "an-order".to_owned(),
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

#[test]
fn a_test_says_what_each_group_did() {
    let mut site = Site::testing(&half());
    for wrong in [
        vec![by("visitor", "email")],
        vec![by("visitor", "/address/city")],
        vec![by("visitor", "userEmail")],
        vec![by("visitor", "Full_Name")],
        vec![by("visitor", "country"), by("visitor", "country")],
        vec![By::default()],
    ] {
        let test = CreateFlagTest {
            plan: plan(|plan| plan.groups_by = wrong),
            ..CreateFlagTest::example()
        };
        assert_eq!(fields(site.0.act(BO, &test)), ["plan.groups_by"]);
    }
    let test = site.runs(plan(|plan| {
        plan.groups_by = vec![by("visitor", "country"), by("person", "has_pass")];
    }));
    // visitor-0 to visitor-9 are from one country, and the other 90 from the other.
    site.crowd(100, "on");
    let found = site.found(&test);
    let groups: Vec<_> = found
        .groups
        .iter()
        .map(|one| (&*one.by, &*one.group, one.seen.iter().sum::<u32>()))
        .collect();
    let expected = [
        ("person.has_pass", "false", 100),
        ("visitor.country", "CA", 10),
        ("visitor.country", "US", 90),
    ];
    let mut groups = groups;
    groups.sort_unstable();
    assert_eq!(groups, expected);
    let largest = found.groups.iter().find(|one| one.group == "US").unwrap();
    assert_eq!(largest.metrics[0].readings[1].value, Some(1.0));
    // They stay in the result when the visitors go.
    let stop = StopFlagTest {
        flag_test_id: test.clone(),
        keep: None,
        version: site.test(&test).version,
    };
    assert!(site.0.act(BO, &stop).is_ok());
    site.passes(60 * 24 * 31);
    assert_eq!(site.found(&test).groups, found.groups);
    let traits = "SELECT count(*) AS n FROM flag_test_traits";
    assert_eq!(site.0.studio.count(traits), 0);
}

#[test]
fn the_visitors_of_a_test_can_be_taken_elsewhere() {
    let site = Site::testing(&half());
    let test = site.runs(plan(|plan| plan.groups_by = vec![by("visitor", "country")]));
    site.crowd(510, "on");
    let page = |after: Option<String>| -> FlagTestVisitors {
        let query = ListFlagTestVisitors {
            flag_test_id: test.clone(),
            after,
        };
        read(sent(&query, |sent| {
            site.0.ask::<ListFlagTestVisitors>(ANA, sent)
        }))
    };
    let first = page(None);
    assert_eq!(first.items.len(), 500);
    let second = page(first.next);
    assert_eq!((second.items.len(), second.next), (10, None));
    for one in first.items.iter().chain(&second.items) {
        assert_eq!(one.did.contains_key("trial-booked"), one.variation == "on");
        assert!(one.knows.contains_key("visitor.country") && one.knows.len() == 1);
        assert!(!one.visitor.contains("visitor-"));
    }
    // A line can give someone away, so it needs the right to see clients.
    let query = ListFlagTestVisitors {
        flag_test_id: test,
        after: None,
    };
    let refused = sent(&query, |sent| site.0.ask::<ListFlagTestVisitors>(BO, sent));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

/// What someone paid can be found in the list of orders.
#[test]
fn an_agent_needs_money_to_read_what_visitors_paid() {
    let site = Site::testing(&half());
    let paid = CreateMetric {
        key: "paid".to_owned(),
        measure: Measure {
            counting: Counting::HowOften {
                event: "order-paid".to_owned(),
            },
            ..CreateMetric::example().measure
        },
        ..CreateMetric::example()
    };
    assert!(site.0.act(BO, &paid).is_ok());
    let test = site.runs(plan(|plan| plan.metrics.push("paid".to_owned())));
    let reads = |scopes: Vec<ApiScope>| {
        let mut agent = super::flags::agent_of_ana();
        if let Actor::Agent { scopes: held, .. } = &mut agent {
            *held = scopes;
        }
        let ask = Ask {
            now: site.0.now,
            ..site.0.studio.ask(&agent)
        };
        let query = ListFlagTestVisitors {
            flag_test_id: test.clone(),
            after: None,
        };
        code(sent(&query, |sent| {
            answer::<ListFlagTestVisitors>(&site.0.studio.store, &ask, sent)
        }))
    };
    let refused = Some(ProblemCode::NotAllowed);
    assert_eq!(reads(vec![ApiScope::ReadPeople]), refused);
    assert_eq!(reads(vec![ApiScope::ReadPeople, ApiScope::ReadMoney]), None);
}

/// Two tests that exclude each other: a flag deals the visitors out to them.
#[test]
fn nobody_is_in_two_tests_that_exclude_each_other() {
    let site = Site::testing(&half());
    let deals = CreateFlag {
        key: "heading-tests".to_owned(),
        ..CreateFlag::example()
    };
    assert!(site.0.act(ANA, &deals).is_ok());
    let other = CreateFlag {
        key: "new-button".to_owned(),
        ..CreateFlag::example()
    };
    assert!(site.0.act(ANA, &other).is_ok());
    let set = |key: &str, steps: &Value| {
        let set = SetFlag {
            key: key.to_owned(),
            version: 1,
            flag_version: 1,
            ..site.setting(Environment::Live, steps)
        };
        assert!(site.0.act(ANA, &set).is_ok(), "{key}");
    };
    let needs = |variation: &str| {
        json!({ "type": "set_needs",
            "needs": [{ "flag": "heading-tests", "variation": variation }] })
    };
    let turn_on = json!({ "type": "turn_on" });
    set("heading-tests", &json!([turn_on, half()]));
    set("new-button", &json!([turn_on, half(), needs("off")]));
    site.set(&json!([needs("on")]));
    let heading = site.runs(plan(|_| {}));
    let button = CreateFlagTest {
        key: "new-button".to_owned(),
        plan: plan(|_| {}),
        ..CreateFlagTest::example()
    };
    let button: FlagTestCreated = read(site.0.act(BO, &button));
    let button = button.flag_test_id;
    assert!(site.start(&button).is_ok());
    let mut in_each = [0, 0];
    for visitor in 0..100 {
        let query = EvaluateFlags {
            visitor: Some(format!("visitor-{visitor}")),
            who: None,
            flags: None,
            environment: Environment::Live,
        };
        let given: FlagValues = read(sent(&query, |sent| site.0.ask::<EvaluateFlags>(CY, sent)));
        let test_of = |key: &str| given.flags[key].flag_test_id.as_ref();
        match (test_of("new-heading"), test_of("new-button")) {
            (Some(test), None) if *test == heading => in_each[0] += 1,
            (None, Some(test)) if *test == button => in_each[1] += 1,
            both => panic!("{both:?}"),
        }
    }
    assert!(in_each.iter().all(|number| *number > 30), "{in_each:?}");
}

/// Everyone in a small part gets none of the new things, and a test says what all of them bring.
#[test]
fn some_can_be_kept_out_of_everything_new() {
    let site = Site::testing(&half());
    let program = CreateFlag {
        key: "new-things".to_owned(),
        ..CreateFlag::example()
    };
    assert!(site.0.act(ANA, &program).is_ok());
    let turn_on = json!([{ "type": "turn_on" }, half()]);
    let on = SetFlag {
        key: "new-things".to_owned(),
        ..site.setting(Environment::Live, &turn_on)
    };
    let on = SetFlag {
        version: 1,
        flag_version: 1,
        ..on
    };
    assert!(site.0.act(ANA, &on).is_ok());
    let needs = json!([{ "flag": "new-things", "variation": "on" }]);
    site.set(&json!([{ "type": "set_needs", "needs": needs }]));
    let test = site.runs(plan(|_| {}));
    let given = |visitor: &str| -> FlagValues {
        let query = EvaluateFlags {
            visitor: Some(visitor.to_owned()),
            who: None,
            flags: None,
            environment: Environment::Live,
        };
        read(sent(&query, |sent| site.0.ask::<EvaluateFlags>(CY, sent)))
    };
    let mut kept_out = 0;
    for visitor in 0..100 {
        let given = given(&format!("visitor-{visitor}")).flags;
        let heading = &given["new-heading"];
        if given["new-things"].variation == "off" {
            kept_out += 1;
            assert_eq!((&*heading.variation, &heading.flag_test_id), ("off", &None));
        } else {
            assert_eq!(heading.flag_test_id.as_ref(), Some(&test));
        }
    }
    assert!((30..70).contains(&kept_out), "{kept_out}");
}

#[test]
fn pages_say_how_often_they_showed_a_flag() {
    let mut site = Site::testing(&half());
    let says = |site: &Site, by: u8, shown: &Value| {
        let command = NoteFlagsShown {
            environment: Environment::Live,
            shown: serde_json::from_value(shown.clone()).unwrap(),
        };
        site.0.act(by, &command)
    };
    let shown = json!({ "new-heading": { "on": 2, "off": 1, "blue": 5 }, "nothing": { "on": 1 } });
    assert!(says(&site, CY, &shown).is_ok());
    assert!(says(&site, BO, &shown).is_ok(), "staff do not count");
    let many = json!({ "new-heading": { "on": 1_000_000 } });
    assert_eq!(fields(says(&site, CY, &many)), ["shown"]);
    let made_up: BTreeMap<_, _> = (0..101).map(|n| (n.to_string(), 1)).collect();
    let many = json!({ "new-heading": made_up });
    assert_eq!(fields(says(&site, CY, &many)), ["shown"]);
    site.0.now = site.0.now.checked_add(24.hours()).unwrap();
    assert!(says(&site, CY, &json!({ "new-heading": { "on": 4 } })).is_ok());
    let days = |site: &Site, days: u16| {
        let query = GetFlagUse {
            days,
            ..GetFlagUse::example()
        };
        let used: FlagUse = read(sent(&query, |sent| site.0.ask::<GetFlagUse>(BO, sent)));
        assert!(used.for_sites && used.last_said_on.is_some());
        let used = used.items.into_iter();
        used.map(|one| (one.variation, one.times))
            .collect::<Vec<_>>()
    };
    let on = |times| ("on".to_owned(), times);
    assert_eq!(days(&site, 1), [on(4)]);
    assert_eq!(days(&site, 2), [on(4), ("off".to_owned(), 1), on(2)]);
    site.passes(60 * 24 * 366);
    let rows = "SELECT count(*) AS n FROM flag_days";
    assert_eq!(site.0.studio.count(rows), 1, "after a year they go");
}
