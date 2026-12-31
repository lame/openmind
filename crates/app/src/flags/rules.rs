//! The rules of the flags, for the server of a website that decides them itself.

use std::collections::BTreeMap;

use openmind_contract::flags::{FlagRules, RulesOfFlag, TestAtRule};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::flag::{Environment, Setting, Travels, Whole};
use openmind_ports::repos::Repos;
use openmind_ports::repos::flag_tests::FlagTestRow;
use openmind_ports::repos::flags::Audience;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::asking::live;
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetFlagRules {
    #[serde(default = "live")]
    pub environment: Environment,
}

/// Those of the tests that count what this flag gives.
fn tests_of(flag: &str, running: &[FlagTestRow]) -> Vec<TestAtRule> {
    let tests = running.iter().filter(|test| test.flag == flag);
    let tests = tests.map(|test| TestAtRule {
        flag_test_id: test.id.clone(),
        rule: test.rule.clone(),
    });
    tests.collect()
}

fn joined(
    flags: BTreeMap<String, Setting>,
    values: &BTreeMap<String, BTreeMap<String, Value>>,
    running: &[FlagTestRow],
) -> BTreeMap<String, RulesOfFlag> {
    let flags = flags.into_iter().map(|(key, setting)| {
        let rules = RulesOfFlag {
            setting,
            values: values.get(&key).cloned().unwrap_or_default(),
            tests: tests_of(&key, running),
        };
        (key, rules)
    });
    flags.collect()
}

impl Query for GetFlagRules {
    type Answer = FlagRules;
    const FACTS: Facts = Facts {
        name: "get_flag_rules",
        path: "/api/v1/flags/rules",
        title: "The rules of the flags, for a website's server",
        description: "Everything a website's own server needs to decide the flags itself, without a question for each visitor. It is answered only to a server that sends its key in `Openmind-Site-Key`. A flag that asks who signed in, who is named in a segment, or for a pattern or a time stands in `asks`: ask `evaluate_flags` for it. The rules never belong in a page. The kit for servers does all of this.",
        from: CalledFrom::StudioSites,
        scope: None,
    };

    fn example() -> Self {
        Self {
            environment: Environment::Live,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagRules, Stop> {
        if !ask.is_from_server() {
            return Err(ProblemCode::NotAllowed.into());
        }
        let flags = repos.flags().deciding(self.environment, None)?;
        let segments = repos.flags().segment_rules()?;
        let whole = Whole {
            flags: &flags.into_iter().collect(),
            segments: &segments.into_iter().collect(),
            named: &repos.flags().segments_with_names()?.into_iter().collect(),
        };
        let Travels {
            flags,
            segments,
            asks,
        } = whole.travels();
        let variations = repos.flags().variations(Audience::Staff, None)?.into_iter();
        let values = variations.map(|(key, variations)| {
            let values = variations.into_iter().map(|one| (one.key, one.value));
            (key, values.collect())
        });
        let mut running = repos.flag_tests().running()?;
        running.retain(|test| test.environment == self.environment);
        Ok(FlagRules {
            draw_key: Token(ask.secrets.root.draw_key()),
            flags: joined(flags, &values.collect(), &running),
            asks: asks.into_iter().collect(),
            segments,
        })
    }
}
