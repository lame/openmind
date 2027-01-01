//! Levels of clients. Staff give them by hand here. Those that come with a membership are added
//! in [`level_now`].

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::levels::{
    ArchiveClientLevel, ClientLevelCreated, ClientLevelGiven, ClientLevelInfo, ClientLevels,
    CreateClientLevel, EndClientLevel, GiveClientLevel, LevelNow, OrderClientLevels,
    RenameClientLevel,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::typed::Typed;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{ClientLevel, Id, Person};
use openmind_core::level::highest;
use openmind_ports::repos::levels::{GivenLevel, LevelRow};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;

/// The level that counts for someone, by the day it is where the company is.
pub fn level_now(
    repos: &dyn Repos,
    person: &Id<Person>,
    now: Timestamp,
) -> Result<Option<LevelNow>, Stop> {
    let given = repos.levels().held_by(person)?.into_iter();
    let mut held: Vec<_> = given.map(|(_, held)| held).collect();
    held.extend(repos.memberships().levels_of(person)?);
    if held.is_empty() {
        return Ok(None);
    }
    let today = repos.company().time_zone()?.day(now);
    Ok(highest(&held, today).map(|held| LevelNow {
        client_level_id: held.level.clone(),
        name: held.name.clone(),
        last_day: held.last_day,
    }))
}

fn sets_up() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

fn check_exists(level: &Id<ClientLevel>, rows: &[LevelRow]) -> Result<(), ProblemCode> {
    let found = rows.iter().any(|row| row.id == *level);
    found.then_some(()).ok_or(ProblemCode::NotFound)
}

fn note_change(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::ClientLevelsChanged;
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientLevels {}

impl Query for ListClientLevels {
    type Answer = ClientLevels;
    const FACTS: Facts = Facts {
        name: "list_client_levels",
        path: "/api/v1/client-levels",
        title: "The levels of clients",
        description: "The levels a client can have, the lowest first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<ClientLevels, Stop> {
        let rows = repos.levels().all()?.into_iter();
        let items = rows.map(|row| ClientLevelInfo {
            client_level_id: row.id,
            name: row.name,
        });
        Ok(ClientLevels {
            items: items.collect(),
        })
    }
}

impl Command for CreateClientLevel {
    type Done = ClientLevelCreated;
    const FACTS: Facts = Facts {
        name: "create_client_level",
        path: "/api/v1/client-levels/create",
        title: "Add a level for clients",
        description: "Adds a level above all the others.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            name: "Gold".into(),
        }
    }

    fn needs(&self) -> Need {
        sets_up()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClientLevelCreated, Stop> {
        let rows = repos.levels().all()?;
        let mut form = Form::default();
        let name = form.new_name(
            "name",
            self.name.as_typed(),
            rows.iter().map(|row| row.name.as_str()),
        );
        form.finish()?;
        let level = LevelRow {
            id: ask.new_id()?,
            name,
        };
        repos.levels().add(&level, ask.now)?;
        note_change(repos, ask)?;
        Ok(ClientLevelCreated {
            client_level_id: level.id,
        })
    }
}

impl Command for RenameClientLevel {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "rename_client_level",
        path: "/api/v1/client-levels/rename",
        title: "Rename a level",
        description: "Changes the name of a level. Whoever has it keeps it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            client_level_id: Id::example(1),
            name: "Gold".into(),
        }
    }

    fn needs(&self) -> Need {
        sets_up()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let rows = repos.levels().all()?;
        check_exists(&self.client_level_id, &rows)?;
        let others = rows.iter().filter(|row| row.id != self.client_level_id);
        let mut form = Form::default();
        let name = form.new_name(
            "name",
            self.name.as_typed(),
            others.map(|row| row.name.as_str()),
        );
        form.finish()?;
        let level = LevelRow {
            id: self.client_level_id.clone(),
            name,
        };
        repos.levels().rename(&level)?;
        note_change(repos, ask)
    }
}

impl Command for OrderClientLevels {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "order_client_levels",
        path: "/api/v1/client-levels/order",
        title: "Put the levels in order",
        description: "Says which level is above which. When a client has several, the highest counts.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            client_level_ids: Vec::new(),
        }
    }

    fn needs(&self) -> Need {
        sets_up()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let rows = repos.levels().all()?;
        let mut known: Vec<_> = rows.iter().map(|row| &row.id).collect();
        let mut sent: Vec<_> = self.client_level_ids.iter().collect();
        known.sort();
        sent.sort();
        // Someone added or removed one since this list was shown.
        if known != sent {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        repos.levels().put_in_order(&self.client_level_ids)?;
        note_change(repos, ask)
    }
}

impl Command for ArchiveClientLevel {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_client_level",
        path: "/api/v1/client-levels/archive",
        title: "Remove a level",
        description: "Removes a level. Whoever has it no longer does.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            client_level_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sets_up()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_exists(&self.client_level_id, &repos.levels().all()?)?;
        repos.levels().archive(&self.client_level_id, ask.now)?;
        note_change(repos, ask)
    }
}

/// `None` for no last day. One that is over would give nothing.
fn last_day(
    typed: Option<&Typed<Date>>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Date>, Stop> {
    let Some(typed) = typed else {
        return Ok(None);
    };
    let today = repos.company().time_zone()?.day(now);
    let mut form = Form::default();
    let day = form.take("last_day", typed);
    form.check("last_day", day.as_ref().map_or(true, |day| *day >= today));
    form.finish()?;
    Ok(Some(day?))
}

impl Command for GiveClientLevel {
    type Done = ClientLevelGiven;
    const FACTS: Facts = Facts {
        name: "give_client_level",
        path: "/api/v1/client-levels/give",
        title: "Give a client a level",
        description: "Gives a client a level by hand, until a day or until someone ends it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            client_level_id: Id::example(1),
            last_day: None,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClientLevelGiven, Stop> {
        check_exists(&self.client_level_id, &repos.levels().all()?)?;
        if !repos.people().is_active(&self.person_id)? {
            return Err(ProblemCode::NotFound.into());
        }
        let given = GivenLevel {
            id: ask.new_id()?,
            person: self.person_id.clone(),
            level: self.client_level_id.clone(),
            last_day: last_day(self.last_day.as_ref(), repos, ask.now)?,
            given_by: ask.person()?.clone(),
        };
        repos.levels().give(&given, ask.now)?;
        let event = DomainEvent::ClientLevelGiven {
            person: given.person,
            level: given.level,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(ClientLevelGiven {
            person_level_id: given.id,
        })
    }
}

impl Command for EndClientLevel {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_client_level",
        path: "/api/v1/client-levels/end",
        title: "Take a level away",
        description: "Ends a level that was given by hand. It counts at once.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            person_level_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let held = &self.person_level_id;
        let person = repos.levels().end(held, ask.now)?;
        let event = DomainEvent::ClientLevelEnded {
            person: person.ok_or(ProblemCode::NotFound)?,
            held: held.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
