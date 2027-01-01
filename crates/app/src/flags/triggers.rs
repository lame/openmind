//! Addresses that turn a flag on or off when another service calls them, such as one that watches a
//! website and sees it fail.

use openmind_contract::flags::{
    CreateFlagTrigger, FlagTriggerMade, FlagTriggers, RemoveFlagTrigger,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{ApiScope, Need};
use openmind_core::flag::{Environment, FlagStep};
use openmind_core::id::Id;
use openmind_core::keys::{token, token_hash};
use openmind_core::secret::Secret;
use openmind_ports::repos::flag_plans::TriggerRow;
use openmind_ports::repos::{Ending, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::plans::check_alone;
use super::setting::{change, stepped};
use super::{approves, makes, note, setting_of, tell};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};

/// What stands before the secret in such an address.
pub const PULLED_AT: &str = "/t/";
const MOST_TRIGGERS: usize = 100;

fn pull(trigger: &TriggerRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let flag = repos.flags().flag(&trigger.flag)?;
    let flag = flag.ok_or(ProblemCode::NotFound)?;
    if trigger.turns_on {
        // It could need two people only since this address was made.
        check_alone(&flag, trigger.environment)?;
    }
    let row = setting_of(&trigger.flag, trigger.environment, repos)?;
    // One that was never set decides nothing, and turning it off would make it decide.
    if trigger.turns_on || row.setting.is_on {
        let step = if trigger.turns_on {
            FlagStep::TurnOn
        } else {
            FlagStep::TurnOff
        };
        let setting = stepped(&flag, &row, &[step], repos, ask)?;
        // The history names the address, because nobody pressed anything.
        let why = (trigger.id.as_str(), None);
        change(&row, &setting, why, repos, ask)?;
    }
    repos.flag_plans().trigger_used(&trigger.id, ask.now)?;
    Ok(())
}

/// Does what this address is for. A secret that is not ours finds nothing.
pub fn pull_at(store: &dyn Store, ask: &Ask<'_>, secret: &str) -> Result<(), Stop> {
    let mut went = Ok(());
    store.change(&mut |repos| {
        let found = repos.flag_plans().trigger(&token_hash(secret))?;
        went = match found {
            Some(trigger) => pull(&trigger, repos, ask),
            None => Err(ProblemCode::NotFound.into()),
        };
        Ok(if went.is_ok() {
            Ending::Keep
        } else {
            Ending::Undo
        })
    })?;
    went
}

impl Command for CreateFlagTrigger {
    type Done = FlagTriggerMade;
    const FACTS: Facts = Facts {
        name: "create_flag_trigger",
        path: "/api/v1/flags/triggers/create",
        title: "Make an address that turns a flag on or off",
        description: "For another service, such as one that watches the website: when it calls the address, the flag is turned on or off. The address is shown once and works for whoever has it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            key: "new-heading".into(),
            environment: Environment::Live,
            turns_on: false,
        }
    }

    fn needs(&self) -> Need {
        approves()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagTriggerMade, Stop> {
        let flag = repos.flags().flag(self.key.as_typed())?;
        let flag = flag.ok_or(ProblemCode::NotFound)?;
        if self.turns_on {
            check_alone(&flag, self.environment)?;
        }
        let triggers = repos.flag_plans().triggers()?;
        let open = triggers.iter().filter(|one| one.ended_at.is_none());
        if open.count() >= MOST_TRIGGERS {
            return Err(ProblemCode::WrongMoment.into());
        }
        let trigger = TriggerRow {
            id: ask.new_id()?,
            flag: flag.key,
            environment: self.environment,
            turns_on: self.turns_on,
        };
        let secret = token(ask.random());
        let hash = token_hash(secret.reveal());
        repos
            .flag_plans()
            .add_trigger(&trigger, &hash, ask.person()?, ask.now)?;
        tell(&trigger.flag, repos, ask)?;
        let address = format!("{}{PULLED_AT}{}", ask.origin, secret.reveal());
        Ok(FlagTriggerMade {
            flag_trigger_id: trigger.id,
            address: Token(Secret::new(address)),
        })
    }
}

impl Command for RemoveFlagTrigger {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_flag_trigger",
        path: "/api/v1/flags/triggers/remove",
        title: "End an address that turns a flag on or off",
        description: "The address stops working at once. A service that still calls it changes nothing any more.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            flag_trigger_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        approves()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let triggers = repos.flag_plans().triggers()?;
        let mut open = triggers.iter().filter(|one| one.ended_at.is_none());
        let trigger = open.find(|one| one.flag_trigger_id == self.flag_trigger_id);
        let trigger = trigger.ok_or(ProblemCode::NotFound)?;
        repos
            .flag_plans()
            .end_trigger(&trigger.flag_trigger_id, ask.now)?;
        note(&trigger.key, repos, ask)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlagTriggers {}

impl Query for ListFlagTriggers {
    type Answer = FlagTriggers;
    const FACTS: Facts = Facts {
        name: "list_flag_triggers",
        path: "/api/v1/flags/triggers",
        title: "Addresses that turn flags on or off",
        description: "The addresses that other services call to turn a flag on or off, with who made each and when it was last used. Those that were ended are there too, because the history names them. The secret part is not shown again.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagTriggers, Stop> {
        let items = repos.flag_plans().triggers()?;
        Ok(FlagTriggers { items })
    }
}
