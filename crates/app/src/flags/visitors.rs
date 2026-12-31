//! The visitors of a test one by one, for whoever wants to work the numbers out elsewhere.

use openmind_contract::flag_tests::{FlagTestVisitor, FlagTestVisitors};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission};
use openmind_core::id::{FlagTest, Id};
use openmind_core::measure::ORDER_PAID;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flag_tests::FlagTestRow;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::makes;
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, Risk, RuledBy, Stop};
use crate::run::require;

const PAGE: u32 = 500;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlagTestVisitors {
    pub flag_test_id: Id<FlagTest>,
    /// From the page before.
    #[serde(default)]
    pub after: Option<String>,
}

/// Whether a line says what someone paid.
fn counts_money(test: &FlagTestRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let metrics = repos.flag_tests().metrics()?;
    let mut own = metrics
        .iter()
        .filter(|metric| test.plan.metrics.contains(&metric.key));
    Ok(own.any(|metric| {
        let events = metric.measure.events();
        events.iter().any(|event| event == ORDER_PAID)
    }))
}

fn may_see_money(actor: &Actor) -> Result<(), Stop> {
    if let Actor::Agent { scopes, .. } = actor
        && !scopes.contains(&ApiScope::ReadMoney)
    {
        return Err(ProblemCode::NotAllowed.into());
    }
    require(actor, &Need::CanSomewhere(Permission::MoneyView))
}

impl Query for ListFlagTestVisitors {
    type Answer = FlagTestVisitors;
    const FACTS: Facts = Facts {
        name: "list_flag_test_visitors",
        path: "/api/v1/flags/tests/visitors",
        title: "The visitors of a test on a flag",
        description: "One line for each visitor: what they saw, on which day, what they did for each metric, and what the plan asked to know of them. 500 at a time, for a spreadsheet or for other statistics. No line names anyone, but whoever knows the orders or the clients can tell some of them apart, so keep it as you keep a list of clients. The lines are deleted 30 days after the end of the test.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
            after: None,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(test) = repos.flag_tests().test(&self.flag_test_id)? else {
            return Ok(About::default());
        };
        let mut permissions = vec![Permission::PeopleView, Permission::MarketingEdit];
        let mut scopes = Vec::new();
        if counts_money(&test, repos)? {
            permissions.push(Permission::MoneyView);
            scopes.push(ApiScope::ReadMoney);
        }
        Ok(About {
            scopes,
            ..about::takes(permissions, Risk::Draft)
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagTestVisitors, Stop> {
        require(ask.actor, &makes())?;
        let test = repos.flag_tests().test(&self.flag_test_id)?;
        let test = test.ok_or(ProblemCode::NotFound)?;
        if counts_money(&test, repos)? {
            may_see_money(ask.actor)?;
        }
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
