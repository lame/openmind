//! What someone buys counts in the tests on flags that they saw.

use jiff::ToSpan as _;
use openmind_contract::flag_tests::{
    CreateFlagTest, CreateMetric, FlagTestCreated, FlagTestResults, NoteFlagSeen, StartFlagTest,
};
use openmind_contract::flags::{CreateFlag, FlagValues, SetFlag};
use openmind_core::flag::By;
use openmind_core::id::FlagTest;
use openmind_core::measure::{AmountOf, CLASS_BOOKED, Counting, Measure, ORDER_PAID};

use super::super::flags::{sent, steps};
use super::*;
use crate::flags::asking::EvaluateFlags;
use crate::flags::comparing::GetFlagTestResults;

const VISITOR: &str = "a-browser-of-bo";

fn revenue() -> CreateMetric {
    CreateMetric {
        measure: Measure {
            counting: Counting::Amount {
                event: ORDER_PAID.to_owned(),
                of: AmountOf::Total,
                nothing_is_zero: true,
                percentile: None,
            },
            more_is_better: true,
            hours: 24,
        },
        ..CreateMetric::example()
    }
}

/// How often they booked, however it was.
pub fn booked() -> CreateMetric {
    let how_often = Counting::HowOften {
        event: CLASS_BOOKED.to_owned(),
    };
    let mut metric = revenue();
    metric.measure.counting = how_often;
    metric
}

/// A test on a flag, judged by this metric, that Bo has seen on the website.
pub fn bo_sees_a_test(office: &Office, metric: &CreateMetric) -> Id<FlagTest> {
    let saw = first_view(office, metric);
    assert!(office.act(BO, &saw).is_ok());
    saw.flag_test_id
}

/// What the page of someone's browser says when they first see a test that judges by this metric.
fn first_view(office: &Office, metric: &CreateMetric) -> NoteFlagSeen {
    let does = |outcome: Outcome| assert!(outcome.is_ok(), "{outcome:?}");
    does(office.act(ANA, &CreateFlag::example()));
    let half = serde_json::json!([{ "type": "turn_on" }, { "type": "set_otherwise", "serve": {
        "type": "split", "shares": [
            { "variation": "off", "share_bps": 5_000 }, { "variation": "on", "share_bps": 5_000 },
    ]}}]);
    does(office.act(
        ANA,
        &SetFlag {
            steps: steps(&half),
            flag_version: 1,
            ..SetFlag::example()
        },
    ));
    does(office.act(ANA, metric));
    let mut test = CreateFlagTest::example();
    test.plan.judging.uses_before = true;
    test.plan.groups_by = vec![By {
        kind: "person".to_owned(),
        attribute: Some("has_pass".to_owned()),
    }];
    let made: FlagTestCreated = read(office.act(ANA, &test));
    let flag_test_id = made.flag_test_id;
    does(office.act(
        ANA,
        &StartFlagTest {
            flag_test_id: flag_test_id.clone(),
            version: 1,
        },
    ));
    let asked = EvaluateFlags {
        visitor: Some(VISITOR.to_owned()),
        ..EvaluateFlags::example()
    };
    let given: FlagValues = read(sent(&asked, |sent| office.ask::<EvaluateFlags>(BO, sent)));
    let given = &given.flags["new-heading"];
    assert_eq!(given.flag_test_id.as_ref(), Some(&flag_test_id));
    NoteFlagSeen {
        flag_test_id,
        variation: given.variation.clone(),
        visitor: Some(VISITOR.to_owned()),
        who: None,
    }
}

pub const COUNTED: &str = "SELECT coalesce(sum(value), 0) AS n FROM flag_test_values";

#[test]
fn an_order_counts_for_whoever_saw_the_test_and_signed_in() {
    let mut till = Till::open();
    till.sells(vec![line(&till.mat, 1)]);
    till.office.now = till.office.now.checked_add(1.hours()).unwrap();
    let office = &till.office;
    let flag_test_id = bo_sees_a_test(office, &revenue());
    till.sells(vec![line(&till.mat, 2)]);
    till.sells(vec![line(&till.mat, 1)]);
    let query = GetFlagTestResults { flag_test_id };
    let results: FlagTestResults = read(sent(&query, |sent| {
        office.ask::<GetFlagTestResults>(ANA, sent)
    }));
    let found = results.found.unwrap();
    assert_eq!(found.seen.iter().sum::<u32>(), 1);
    // Before tax, and without what was bought before.
    assert_eq!(office.studio.count(COUNTED), 9_000);
    let sums = "SELECT sum(value * visitors) AS n FROM flag_test_sums";
    assert_eq!(office.studio.count(sums), 9_000);
    // What they bought before makes the noise smaller, and they are still one visitor.
    let one = "SELECT sum(visitors) AS n FROM flag_test_sums WHERE before = 3000";
    assert_eq!(office.studio.count(one), 1);
    let all = "SELECT sum(visitors) AS n FROM flag_test_sums";
    assert_eq!(office.studio.count(all), 1);
}

/// Whether someone signs in later can come from what they saw, so their past would tell the
/// variations apart.
#[test]
fn only_the_past_of_whoever_was_signed_in_at_the_first_view_is_used() {
    let mut till = Till::open();
    till.sells(vec![line(&till.mat, 1)]);
    till.office.now = till.office.now.checked_add(1.hours()).unwrap();
    let office = &till.office;
    let saw = first_view(office, &revenue());
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&Actor::Visitor)
    };
    let input = serde_json::to_string(&saw).unwrap();
    let request = Sent {
        input: Input::Json(&input),
        idempotency_key: Some("before-the-sign-in"),
    };
    let by_a_visitor = execute::<NoteFlagSeen>(&office.studio.store, &ask, request);
    assert!(by_a_visitor.is_ok(), "{by_a_visitor:?}");
    assert!(office.act(BO, &saw).is_ok());
    till.sells(vec![line(&till.mat, 2)]);
    let count = |sql: &'static str| till.office.studio.count(sql);
    assert_eq!(count(COUNTED), 6_000);
    assert_eq!(count("SELECT count(*) AS n FROM flag_test_before"), 0);
    assert_eq!(count("SELECT count(*) AS n FROM flag_test_traits"), 0);
}

#[test]
fn tax_that_is_in_the_price_does_not_count() {
    let till = Till::open();
    let inside = "UPDATE merchants SET tax_mode = 'inclusive';";
    till.office.studio.script(inside);
    bo_sees_a_test(&till.office, &revenue());
    let order = till.sells(vec![line(&till.mat, 1)]);
    assert_eq!((order.total.get(), order.tax.get()), (3_000, 273));
    assert_eq!(till.office.studio.count(COUNTED), 2_727);
}
