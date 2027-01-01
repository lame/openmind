//! What a studio lets its desk do without a manager.

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sales::{DeskRules, GetDeskRules, SetDeskRules};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::desk::DeskPolicy;
use openmind_core::id::Id;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::places::kept;
use crate::plan::setting;

impl Query for GetDeskRules {
    type Answer = DeskRules;
    const FACTS: Facts = Facts {
        name: "get_desk_rules",
        path: "/api/v1/studios/desk-rules",
        title: "The rules for the desk",
        description: "The most that the desk takes off a sale by hand. More takes someone who may give passes away. A discount code has its own rules.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        let there = |permission| Need::Can(permission, Scope::Studio(self.studio_id.clone()));
        Need::AnyOf(vec![
            there(Permission::SalesCreate),
            there(Permission::PassesAdjust),
        ])
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<DeskRules, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        Ok(DeskRules {
            rules: rules.desk,
            version: rules.version,
        })
    }
}

impl Command for SetDeskRules {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_desk_rules",
        path: "/api/v1/studios/desk-rules/set",
        title: "Change the rules for the desk",
        description: "Sets the most that the desk takes off a sale by hand, in hundredths of a percent. Whoever may give passes away can still take off more.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            rules: DeskPolicy::default(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::PassesAdjust,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        setting(&self.studio_id, repos, ask)?;
        if !self.rules.is_sound() {
            return Err(Refusal::fields(&[("rules.discount_most", FieldCode::WrongForm)]).into());
        }
        let places = repos.places();
        kept(places.set_desk_policy(&self.studio_id, self.rules, self.version)?)?;
        let studio = self.studio_id.clone();
        let event = DomainEvent::StudioChanged { studio };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
