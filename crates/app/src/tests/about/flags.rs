//! Feature flags, their segments, plans and tests, and the emails that send themselves.

use jiff::SignedDuration;
use openmind_contract::auto_emails::TurnAutoEmail;
use openmind_contract::flag_tests::{
    CreateFlagTest, CreateMetric, FlagTestCreated, FlagTestPlan, StopFlagTest,
};
use openmind_contract::flags::{
    ApproveFlagPlan, CancelFlagPlan, ChangeFlag, CreateFlag, FlagChangePlanned, ListInSegment,
    PlanFlagChange, SaveFlagSegment, SetFlag,
};
use openmind_contract::media::ChangeMedia;
use openmind_core::auto_email::Occasion;
use openmind_core::flag::{Environment, FlagStep};
use openmind_core::id::{FlagPlan, FlagTest, MediaItem, Person};
use openmind_core::measure::{Counting, Measure};
use openmind_core::social::PeopleShown;
use serde_json::json;

use super::super::booking::EVE;
use super::super::office::{ANA, BO, CY, Office};
use super::super::second_factor::read;
use super::super::*;
use super::{Case, Scene, missing, staff_command, staff_query};
use crate::flags::asking::TryFlags;
use crate::flags::visitors::ListFlagTestVisitors;

/// A flag, its segments, plans and tests, an email with an offer, and a picture.
const THINGS: &str = r#"
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
  ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
  ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
  ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0);
INSERT INTO api_clients VALUES ('app', 'Helper', 'registered', '[]',
  'per_00000000010000000000000000', 0, NULL);
INSERT INTO api_grants VALUES
  ('grt_00000000020000000000000000', 'app', 'per_00000000020000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL),
  ('grt_00000000050000000000000000', 'app', 'per_00000000050000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL),
  ('grt_00000000060000000000000000', 'app', 'per_00000000060000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL),
  ('grt_00000000070000000000000000', 'app', 'per_00000000070000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL);
INSERT INTO auto_emails (studio_id, occasion, is_on, number, link, letters_json, origin,
  approved_by, version)
VALUES ('stu_00000000010000000000000000', 'pass_ends_soon', 0, 21, NULL,
  '{"en":{"subject":"Hi","text":"Hi {name}","button":"See","answers":[]}}', NULL, NULL, 1);
INSERT INTO auto_email_offers (studio_id, occasion, product_id, more_days)
VALUES ('stu_00000000010000000000000000', 'pass_ends_soon', NULL, 7);
INSERT INTO files (file_id, r2_key, purpose, media_type, bytes, sha256, visibility, created_at)
VALUES ('fil_00000000010000000000000000', 'fil_00000000010000000000000000', 'image',
  'image/png', 100, 'hash', 'staff', 0),
  ('fil_00000000020000000000000000', 'fil_00000000020000000000000000', 'image',
  'image/png', 100, 'hash2', 'staff', 0);
INSERT INTO media_items (media_item_id, file_id, title, alt_text, people, credit, width, height,
  created_at, version)
VALUES ('med_00000000010000000000000000', 'fil_00000000010000000000000000', 'Morning light',
  '', 'nobody', '', 2, 2, 0, 1),
  ('med_00000000020000000000000000', 'fil_00000000020000000000000000', 'Morning light',
  'An empty room', 'nobody', '', 2, 2, 0, 1);
INSERT INTO auto_emails (studio_id, occasion, is_on, number, link, letters_json, origin,
  approved_by, version)
VALUES ('stu_00000000010000000000000000', 'stayed_away', 1, 21, NULL,
  '{"en":{"subject":"Hi","text":"Hi {name}","button":"See","answers":[]}}',
  'https://studio.example', 'per_00000000010000000000000000', 1);
INSERT INTO auto_email_pictures (studio_id, occasion, place, media_item_id)
VALUES ('stu_00000000010000000000000000', 'stayed_away', 1, 'med_00000000020000000000000000');"#;

/// A flag with one segment used live, one not, plans by Bo and Eve, a test with and one without
/// money, an email with an offer and a picture.
pub fn scene() -> Scene {
    let office = Office::open();
    office.studio.script(THINGS);
    setup_flags(&office);
    let (test, money_test) = setup_tests(&office);
    let plans = setup_plans(&office);
    let cases = cases(&test.flag_test_id, &money_test.flag_test_id, &plans);
    Scene {
        office,
        cases,
        who: &[BO, EVE],
    }
}

fn setup_flags(office: &Office) {
    assert!(office.give(ANA, BO, Role::Marketer, None).is_ok());
    assert!(office.give(ANA, EVE, Role::Marketer, None).is_ok());
    assert!(office.act(ANA, &CreateFlag::example()).is_ok());
    let guarded = CreateFlag {
        key: "guarded".to_owned(),
        name: "Guarded".to_owned(),
        ..CreateFlag::example()
    };
    assert!(office.act(ANA, &guarded).is_ok());
    office
        .studio
        .script("INSERT INTO flag_two_people (flag_key) VALUES ('guarded');");
    assert!(office.act(ANA, &SaveFlagSegment::example()).is_ok());
    let unused = SaveFlagSegment {
        key: "unused".to_owned(),
        name: "Unused".to_owned(),
        ..SaveFlagSegment::example()
    };
    assert!(office.act(ANA, &unused).is_ok());
    let steps: Vec<FlagStep> = serde_json::from_value(json!([
        { "type": "turn_on" },
        { "type": "set_otherwise", "serve": { "type": "one", "variation": "off" } },
        { "type": "add_rule", "rule": {
            "id": "us", "serve": { "type": "one", "variation": "on" },
            "all": [{ "is": "in_segment", "values": ["from-the-us"] }],
        }},
    ]))
    .unwrap();
    let set = SetFlag {
        key: "new-heading".to_owned(),
        environment: Environment::Live,
        steps,
        note: String::new(),
        version: 1,
        flag_version: 1,
    };
    assert!(office.act(ANA, &set).is_ok());
}

fn setup_tests(office: &Office) -> (FlagTestCreated, FlagTestCreated) {
    assert!(office.act(ANA, &CreateMetric::example()).is_ok());
    let test: FlagTestCreated = read(office.act(ANA, &CreateFlagTest::example()));
    let paid = CreateMetric {
        key: "paid".to_owned(),
        name: "Paid".to_owned(),
        description: "An order was paid.".to_owned(),
        measure: Measure {
            counting: Counting::HowOften {
                event: "order-paid".to_owned(),
            },
            ..CreateMetric::example().measure
        },
    };
    assert!(office.act(ANA, &paid).is_ok());
    let plan = FlagTestPlan {
        metrics: vec!["paid".to_owned()],
        ..CreateFlagTest::example().plan
    };
    let money_test = CreateFlagTest {
        plan,
        ..CreateFlagTest::example()
    };
    let money_test: FlagTestCreated = read(office.act(ANA, &money_test));
    (test, money_test)
}

fn setup_plans(office: &Office) -> Vec<Id<FlagPlan>> {
    let soon = office
        .now
        .checked_add(SignedDuration::from_hours(1))
        .unwrap();
    let waiting_bo = plan_of(office, BO, &PlanFlagChange::example());
    let waiting_eve = plan_of(office, EVE, &PlanFlagChange::example());
    let later = PlanFlagChange {
        at: Some(soon),
        ..PlanFlagChange::example()
    };
    let approved_bo = plan_of(office, BO, &later);
    let approve = ApproveFlagPlan {
        flag_plan_id: approved_bo.clone(),
    };
    assert!(office.act(ANA, &approve).is_ok());
    let test_plan = PlanFlagChange {
        environment: Environment::Test,
        at: Some(soon),
        ..PlanFlagChange::example()
    };
    let test_plan = plan_of(office, BO, &test_plan);
    vec![waiting_bo, waiting_eve, approved_bo, test_plan]
}

fn plan_of(office: &Office, by: u8, plan: &PlanFlagChange) -> Id<FlagPlan> {
    let made: FlagChangePlanned = read(office.act(by, plan));
    made.flag_plan_id
}

fn cases(test: &Id<FlagTest>, money_test: &Id<FlagTest>, plans: &[Id<FlagPlan>]) -> Vec<Case> {
    let mut cases = Vec::new();
    cases.extend(create_and_change());
    cases.extend(setting(test));
    cases.extend(segments());
    cases.extend(cancel(plans));
    cases.extend(trying_and_visitors(test, money_test));
    cases.extend(auto_email_and_media());
    cases
}

fn create_and_change() -> Vec<Case> {
    let create = |for_sites| {
        staff_command(&CreateFlag {
            for_sites,
            key: if for_sites {
                "for-sites"
            } else {
                "not-for-sites"
            }
            .to_owned(),
            ..CreateFlag::example()
        })
    };
    let guard = ChangeFlag {
        key: "guarded".to_owned(),
        two_people: Some(false),
        version: 1,
        ..ChangeFlag::example()
    };
    let absent = ChangeFlag {
        key: "not-there".to_owned(),
        ..ChangeFlag::example()
    };
    vec![
        create(true),
        create(false),
        staff_command(&ChangeFlag::example()),
        staff_command(&guard),
        missing(staff_command(&absent)),
    ]
}

fn setting(test: &Id<FlagTest>) -> Vec<Case> {
    let live_on = SetFlag {
        environment: Environment::Live,
        steps: vec![FlagStep::TurnOn],
        ..SetFlag::example()
    };
    let live_off = SetFlag {
        environment: Environment::Live,
        steps: vec![FlagStep::TurnOff],
        ..SetFlag::example()
    };
    let test_on = SetFlag {
        environment: Environment::Test,
        steps: vec![FlagStep::TurnOn],
        ..SetFlag::example()
    };
    let absent = SetFlag {
        key: "not-there".to_owned(),
        ..live_on.clone()
    };
    let stop = |keep: Option<&str>, flag_test_id: Id<FlagTest>| StopFlagTest {
        flag_test_id,
        keep: keep.map(str::to_owned),
        version: 1,
    };
    vec![
        staff_command(&live_on),
        staff_command(&live_off),
        staff_command(&test_on),
        missing(staff_command(&absent)),
        staff_command(&stop(Some("on"), test.clone())),
        staff_command(&stop(None, test.clone())),
        missing(staff_command(&stop(Some("on"), id(99)))),
    ]
}

fn segments() -> Vec<Case> {
    let save = |key: &str, version| {
        staff_command(&SaveFlagSegment {
            key: key.to_owned(),
            version,
            ..SaveFlagSegment::example()
        })
    };
    let list = |segment: &str| {
        staff_command(&ListInSegment {
            segment: segment.to_owned(),
            ..ListInSegment::example()
        })
    };
    vec![
        save("from-the-us", 1),
        save(" from-the-us ", 1),
        save("unused", 1),
        save("brand-new", 0),
        missing(save("not-there", 1)),
        list("from-the-us"),
        list("unused"),
        missing(list("not-there")),
    ]
}

fn cancel(plans: &[Id<FlagPlan>]) -> Vec<Case> {
    let cancel = |flag_plan_id: Id<FlagPlan>| staff_command(&CancelFlagPlan { flag_plan_id });
    let mut cases: Vec<_> = plans.iter().cloned().map(cancel).collect();
    cases.push(missing(cancel(id(99))));
    cases
}

fn trying_and_visitors(test: &Id<FlagTest>, money_test: &Id<FlagTest>) -> Vec<Case> {
    let visitor = TryFlags {
        environment: Environment::Test,
        who: "{\"visitor\":{\"key\":\"ana\",\"country\":\"US\"}}".to_owned(),
        flags: None,
    };
    let person = TryFlags {
        who: format!("{{\"person\":{{\"key\":\"{}\"}}}}", id::<Person>(CY)),
        ..visitor.clone()
    };
    let visitors = |flag_test_id: &Id<FlagTest>| {
        staff_query(&ListFlagTestVisitors {
            flag_test_id: flag_test_id.clone(),
            after: None,
        })
    };
    vec![
        staff_query(&visitor),
        staff_query(&person),
        visitors(test),
        visitors(money_test),
        missing(visitors(&id(99))),
    ]
}

fn auto_email_and_media() -> Vec<Case> {
    let turn = |occasion, is_on, version| TurnAutoEmail {
        studio_id: id(1),
        occasion,
        is_on,
        version,
    };
    let media = |people| ChangeMedia {
        people,
        ..ChangeMedia::example()
    };
    vec![
        staff_command(&turn(Occasion::FirstVisit, true, 0)),
        staff_command(&turn(Occasion::FirstVisit, false, 0)),
        staff_command(&turn(Occasion::PassEndsSoon, true, 1)),
        missing(staff_command(&TurnAutoEmail {
            studio_id: id(99),
            ..turn(Occasion::FirstVisit, true, 0)
        })),
        staff_command(&media(PeopleShown::Nobody)),
        staff_command(&media(PeopleShown::Agreed)),
        // The one in an email that goes out: described anew, and as it is.
        staff_command(&ChangeMedia {
            media_id: id(2),
            ..media(PeopleShown::Nobody)
        }),
        staff_command(&ChangeMedia {
            media_id: id(2),
            alt_text: "An empty room ".to_owned(),
            ..media(PeopleShown::Nobody)
        }),
        missing(staff_command(&ChangeMedia {
            media_id: id::<MediaItem>(99),
            ..media(PeopleShown::Nobody)
        })),
    ]
}
