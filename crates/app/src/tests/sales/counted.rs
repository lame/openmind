//! What someone buys counts in the tests on flags that they saw.

use openmind_contract::flag_tests::{
    CreateFlagTest, CreateMetric, FlagTestCreated, FlagTestResults, NoteFlagSeen, StartFlagTest,
};
use openmind_contract::flags::{CreateFlag, FlagValues, SetFlag};
use openmind_core::measure::{AmountOf, Counting, Measure, ORDER_PAID};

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

#[test]
fn an_order_counts_for_whoever_saw_the_test_and_signed_in() {
    let till = Till::open();
    let office = &till.office;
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
    does(office.act(ANA, &revenue()));
    let made: FlagTestCreated = read(office.act(ANA, &CreateFlagTest::example()));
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
    let saw = NoteFlagSeen {
        flag_test_id: flag_test_id.clone(),
        variation: given.variation.clone(),
        visitor: Some(VISITOR.to_owned()),
    };
    till.sells(vec![line(&till.mat, 1)]);
    does(office.act(BO, &saw));
    till.sells(vec![line(&till.mat, 2)]);
    till.sells(vec![line(&till.mat, 1)]);
    let query = GetFlagTestResults { flag_test_id };
    let results: FlagTestResults = read(sent(&query, |sent| {
        office.ask::<GetFlagTestResults>(ANA, sent)
    }));
    let found = results.found.unwrap();
    assert_eq!(found.seen.iter().sum::<u32>(), 1);
    // Before tax, and without what was bought before.
    let sum = "SELECT sum(value) AS n FROM flag_test_values";
    assert_eq!(office.studio.count(sum), 9_000);
}
