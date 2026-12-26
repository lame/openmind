//! The visitors of a test one by one, for whoever wants to work the numbers out elsewhere.

use openmind_contract::flag_tests::{FlagTestVisitor, FlagTestVisitors};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{FlagTest, Id};
use openmind_ports::repos::Repos;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::makes;
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};

const PAGE: u32 = 500;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlagTestVisitors {
    pub flag_test_id: Id<FlagTest>,
    /// From the page before.
    #[serde(default)]
    pub after: Option<String>,
}

impl Query for ListFlagTestVisitors {
    type Answer = FlagTestVisitors;
    const FACTS: Facts = Facts {
        name: "list_flag_test_visitors",
        path: "/api/v1/flags/tests/visitors",
        title: "The visitors of a test on a flag",
        description: "One line for each visitor: what they saw, on which day, what they did for each metric, and what the plan asked to know of them. 500 at a time, for a spreadsheet or for other statistics. Nobody can be told from it. They are deleted 30 days after the end of the test.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
            after: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagTestVisitors, Stop> {
        let test = repos.flag_tests().test(&self.flag_test_id)?;
        let test = test.ok_or(ProblemCode::NotFound)?;
        let zone = repos.company().time_zone()?;
        let after = self.after.as_deref().unwrap_or_default();
        let rows = repos.flag_tests().visitors(&test.id, after, PAGE)?;
        let is_full = rows.len() >= usize::try_from(PAGE).unwrap_or(usize::MAX);
        let items = rows.into_iter().map(|row| FlagTestVisitor {
            visitor: row.unit.hash,
            variation: row.unit.variation,
            seen_on: zone.day(row.unit.seen_at).to_string(),
            knows: row.knows,
            did: row.did,
        });
        let items: Vec<_> = items.collect();
        let last = items.last().filter(|_| is_full);
        Ok(FlagTestVisitors {
            next: last.map(|one| one.visitor.clone()),
            items,
        })
    }
}
