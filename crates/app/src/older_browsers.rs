//! Browsers whose connection a quantum computer could open later. Whoever works here sees what is
//! about everyone, so they are refused. A client is warned, until the studio decides otherwise.

use jiff::ToSpan as _;
use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::older_browsers::{BrowserUse, NoteBrowser, SetOlderClients};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::connection::{BrowserOf, Connection, OlderClients};
use openmind_ports::database::DbFault;
use openmind_ports::repos::{DomainEvent, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};

const MOST_DAYS: u16 = 366;

fn days_ago(days: u16, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Date, DbFault> {
    let today = repos.company().time_zone()?.day(ask.now);
    Ok(today.saturating_sub(i64::from(days).days()))
}

/// Someone who works here is a client on a website of the studio, and can do no more there.
fn whose(actor: &Actor) -> BrowserOf {
    match actor {
        Actor::Visitor | Actor::Job(_) => BrowserOf::Visitor,
        // Also while their role waits for a second factor: they are about to use it.
        actor if actor.works_here() => BrowserOf::Staff,
        Actor::Person { .. } | Actor::Agent { .. } | Actor::OnSite { .. } => BrowserOf::Client,
    }
}

/// Whether this browser may go on. Asked before anything else is done for it.
pub fn check(store: &dyn Store, ask: &Ask<'_>) -> Result<(), ProblemCode> {
    if ask.connection != Connection::Older {
        return Ok(());
    }
    if whose(ask.actor) == BrowserOf::Staff {
        return Err(ProblemCode::OldConnection);
    }
    let mut clients = OlderClients::default();
    let read = store.look(&mut |repos| {
        clients = repos.older_browsers().clients()?;
        Ok(())
    });
    match (read, clients) {
        (Ok(()), OlderClients::Warn) => Ok(()),
        (Ok(()), OlderClients::Refuse) => Err(ProblemCode::OldConnection),
        (Err(_), _) => Err(ProblemCode::Unavailable),
    }
}

/// Refuses whoever works here before they are signed in. Said only after a right proof, so no
/// stranger learns who works here. What they typed stays good for another browser.
pub(crate) fn check_works_here(has_roles: bool, ask: &Ask<'_>) -> Result<(), Stop> {
    if has_roles && ask.connection == Connection::Older {
        return Err(ProblemCode::OldConnection.into());
    }
    Ok(())
}

impl Command for NoteBrowser {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_browser",
        path: "/api/v1/browsers/note",
        title: "Count this browser",
        description: "Counts one browser by its kind of connection, and by whether staff, a client or nobody signed in there. Nothing about the person or the browser is kept. Send it once a day from each browser: the same request again counts again.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;
    /// Else it would stand there who came on which day.
    const IS_REMEMBERED: bool = false;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let counts = repos.older_browsers();
        let today = days_ago(0, repos, ask)?;
        counts.note(today, whose(ask.actor), ask.connection)?;
        counts.forget(days_ago(MOST_DAYS, repos, ask)?)?;
        Ok(Done {})
    }
}

/// Shows whether clients could be refused too, and how many that would be.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBrowserUse {
    /// How far back, from 1 to 366 days.
    pub days: u16,
}

impl Query for GetBrowserUse {
    type Answer = BrowserUse;
    const FACTS: Facts = Facts {
        name: "get_browser_use",
        path: "/api/v1/browsers",
        title: "How many browsers are too old",
        description: "How many browsers of staff, clients and visitors had a connection that a quantum computer could open later, on each day, and what happens to clients who have one.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self { days: 30 }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::CompanyEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BrowserUse, Stop> {
        if !(1..=MOST_DAYS).contains(&self.days) {
            return Err(Refusal::wrong("days").into());
        }
        let since = days_ago(self.days.saturating_sub(1), repos, ask)?;
        Ok(BrowserUse {
            clients: repos.older_browsers().clients()?,
            items: repos.older_browsers().days(since)?,
        })
    }
}

impl Command for SetOlderClients {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_older_clients",
        path: "/api/v1/browsers/set",
        title: "Refuse or warn clients with an old browser",
        description: "Decides whether a client whose browser has a connection that a quantum computer could open later is only warned, or refused until it is updated. Refused clients cannot book online. Staff are always refused.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            clients: OlderClients::Refuse,
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::Can(Permission::CompanyEdit, Scope::Company)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        repos.older_browsers().set_clients(self.clients)?;
        let event = DomainEvent::OlderClientsSet {
            clients: self.clients,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
