//! The variables and secrets of this instance: what was set in the app, for what is live, for all
//! tests, and for one test deployment. docs/design/22-variables.md says how they reach each.

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_contract::variables::{
    DeploymentInfo, ForgetDeployment, GivenVariable, MakeTestKey, ReadTestVariables, RemoveTestKey,
    RemoveVariable, SaveVariable, TestKey, TestVariable, TestVariables, VariableInfo,
    VariablePlace, VariableValue, Variables,
};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::keys::{Purpose, RootKey, same, token, token_hash};
use openmind_core::secret::Secret;
use openmind_core::variable::{Deployment, Place, Values, Variable};
use openmind_ports::database::DbFault;
use openmind_ports::repos::variables::{TestKeyRow, VariableRow};
use openmind_ports::repos::{DomainEvent, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};

/// After a change under this address, the values in use are read again.
pub const FOLDER: &str = "/api/v1/variables/";
/// Where a test deployment asks for its values.
pub const FOR_TEST: &str = "/api/v1/variables/for-test";
/// As many Previews as Cloudflare allows one Worker.
const MOST_DEPLOYMENTS: usize = 500;

fn manages() -> Need {
    Need::Can(Permission::ConnectionsEdit, Scope::Company)
}

/// A value opens only for the variable and the place it was set for.
fn about(name: &str, place: &Place) -> String {
    format!("{name} {place}")
}

fn opened(row: &VariableRow, root: &RootKey) -> Option<Secret> {
    let about = about(&row.name, &row.place);
    root.open(Purpose::Variable, &about, &row.sealed).ok()
}

/// What was set for this place. One that does not open is left out, as if it had never been set, so
/// that a wrong root key does not stop everything else.
fn set_for(place: &Place, repos: &dyn Repos, root: &RootKey) -> Result<Values, DbFault> {
    let rows = repos.variables().all()?;
    let mut found = Values::default();
    for place in place.looks_in() {
        let here = rows.iter().filter(|row| row.place == place);
        let here: Values = here
            .filter_map(|row| Some((Variable::named(&row.name)?, opened(row, root)?)))
            .collect();
        found = found.or(&here);
    }
    Ok(found)
}

/// What counts in the live deployment, apart from what it was given.
pub fn live_values(store: &dyn Store, root: &RootKey) -> Result<Values, DbFault> {
    let mut values = Values::default();
    store.look(&mut |repos| {
        values = set_for(&Place::Live, repos, root)?;
        Ok(())
    })?;
    Ok(values)
}

fn read_deployment(name: &str) -> Result<Deployment, Refusal> {
    let code = if name.trim().is_empty() {
        FieldCode::Missing
    } else {
        FieldCode::WrongForm
    };
    let name = name.trim().parse();
    name.map_err(|_| Refusal::fields(&[("place.name", code)]))
}

fn read_place(place: &VariablePlace) -> Result<Place, Refusal> {
    Ok(match place {
        VariablePlace::Live => Place::Live,
        VariablePlace::Test => Place::Test,
        VariablePlace::Deployment { name } => Place::Deployment(read_deployment(name)?),
    })
}

fn shown_place(place: Place) -> VariablePlace {
    match place {
        Place::Live => VariablePlace::Live,
        Place::Test => VariablePlace::Test,
        Place::Deployment(name) => VariablePlace::Deployment {
            name: name.as_str().to_owned(),
        },
    }
}

/// What is set in a test deployment would never be read.
fn only_live(ask: &Ask<'_>) -> Result<(), Stop> {
    if ask.secrets.is_test {
        return Err(ProblemCode::WrongMoment.into());
    }
    Ok(())
}

fn changed(
    variable: Variable,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    let place = place.to_string();
    let event = DomainEvent::VariableChanged { variable, place };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListVariables {}

impl Query for ListVariables {
    type Answer = Variables;
    const FACTS: Facts = Facts {
        name: "list_variables",
        path: "/api/v1/variables",
        title: "Variables and secrets",
        description: "The variables of this instance, and what is set for what is live, for tests and for single test deployments. A secret is never shown, only that it is set, when and by whom.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Variables, Stop> {
        let rows = repos.variables().all()?;
        let deployments = repos.variables().deployments()?.into_iter();
        Ok(Variables {
            is_test: ask.secrets.is_test,
            items: Variable::ALL
                .map(|variable| info(variable, &rows, ask))
                .to_vec(),
            deployments: deployments
                .map(|row| DeploymentInfo {
                    name: row.name.as_str().to_owned(),
                    seen_at: row.seen_at,
                })
                .collect(),
            test_key_made_at: repos.variables().test_key()?.map(|key| key.made_at),
        })
    }
}

fn info(variable: Variable, rows: &[VariableRow], ask: &Ask<'_>) -> VariableInfo {
    let is_secret = variable.is_secret();
    let shown = |value: &Secret| (!is_secret).then(|| value.reveal().to_owned());
    // A test deployment uses what the live one sends, so that is what it shows.
    let given = if ask.secrets.is_test {
        &ask.secrets.variables
    } else {
        &ask.secrets.given
    };
    let own = rows.iter().filter(|row| row.name == variable.as_str());
    let values = own.map(|row| {
        let value = opened(row, &ask.secrets.root);
        VariableValue {
            place: shown_place(row.place.clone()),
            works: value.is_some(),
            value: value.as_ref().and_then(shown),
            changed_at: row.changed_at,
            changed_by: row.changed_by.clone(),
        }
    });
    VariableInfo {
        name: variable,
        is_secret,
        given: given.get(variable).map(|value| GivenVariable {
            value: shown(value),
        }),
        values: values.collect(),
    }
}

impl Command for SaveVariable {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "save_variable",
        path: "/api/v1/variables/save",
        title: "Set a variable",
        description: "Sets a variable or secret for what is live, for all tests, or for one test deployment. It is sealed. What is live uses it at once, a test deployment within five minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            name: Variable::EmailFrom,
            place: VariablePlace::Live,
            value: Token(Secret::new("studio@example.com".to_owned())),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        only_live(ask)?;
        let place = read_place(&self.place)?;
        let typed = self.value.0.reveal();
        let value = self.name.read(typed).ok_or_else(|| {
            let code = if typed.trim().is_empty() {
                FieldCode::Missing
            } else {
                FieldCode::WrongForm
            };
            Refusal::fields(&[("value", code)])
        })?;
        if let Place::Deployment(name) = &place
            && !make_room(name, repos)?
        {
            return Err(ProblemCode::TooLarge.into());
        }
        let sealed = ask
            .secrets
            .root
            .seal(
                Purpose::Variable,
                &about(self.name.as_str(), &place),
                &value,
                ask.random(),
            )
            .map_err(|_| DbFault::TooLarge)?;
        let by = (ask.person()?, ask.now);
        repos.variables().set(self.name, &place, &sealed, by)?;
        if let Place::Deployment(name) = &place {
            repos.variables().note_deployment(name, None)?;
        }
        changed(self.name, &place, repos, ask)
    }
}

/// Previews come and go by themselves, so when the list is full, the one that asked longest ago
/// makes room, unless someone gave it a value of its own. `false`: there is none.
fn make_room(name: &Deployment, repos: &dyn Repos) -> Result<bool, DbFault> {
    let known = repos.variables().deployments()?;
    if known.len() < MOST_DEPLOYMENTS || known.iter().any(|row| row.name == *name) {
        return Ok(true);
    }
    let rows = repos.variables().all()?;
    let has_own = |name: &Deployment| {
        let place = Place::Deployment(name.clone());
        rows.iter().any(|row| row.place == place)
    };
    match known.iter().rev().find(|row| !has_own(&row.name)) {
        Some(oldest) => Ok(repos.variables().forget_deployment(&oldest.name)? > 0),
        None => Ok(false),
    }
}

impl Command for RemoveVariable {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_variable",
        path: "/api/v1/variables/remove",
        title: "Remove a variable",
        description: "Forgets a value that was set. Then the next one counts: that of all tests for a test deployment, or what was given at Cloudflare.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            name: Variable::EmailFrom,
            place: VariablePlace::Live,
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        only_live(ask)?;
        let place = read_place(&self.place)?;
        if repos.variables().remove(self.name, &place)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        changed(self.name, &place, repos, ask)
    }
}

impl Command for ForgetDeployment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "forget_deployment",
        path: "/api/v1/variables/deployments/forget",
        title: "Forget a test deployment",
        description: "Takes a test deployment off the list, with the values that are its own. If it still runs, it comes back when it asks for its values again, and gets those for all tests.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            name: "pr-12".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        only_live(ask)?;
        let name = read_deployment(&self.name)?;
        let place = Place::Deployment(name.clone());
        let own = repos.variables().all()?.into_iter();
        let own: Vec<_> = own.filter(|row| row.place == place).collect();
        if repos.variables().forget_deployment(&name)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        for variable in own.iter().filter_map(|row| Variable::named(&row.name)) {
            changed(variable, &place, repos, ask)?;
        }
        Ok(Done {})
    }
}

impl Command for MakeTestKey {
    type Done = TestKey;
    const FACTS: Facts = Facts {
        name: "make_test_key",
        path: "/api/v1/variables/test-key/make",
        title: "Make the key for test deployments",
        description: "Makes the key with which test deployments ask for their values. It opens nothing that is live. It is shown once, and the one before stops working.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TestKey, Stop> {
        only_live(ask)?;
        let key = token(ask.random());
        let row = TestKeyRow {
            hash: token_hash(key.reveal()),
            made_at: ask.now,
        };
        repos.variables().set_test_key(Some(&row))?;
        repos
            .events()
            .add(&DomainEvent::TestKeyChanged, ask.actor, ask.now)?;
        Ok(TestKey { key: Token(key) })
    }
}

impl Command for RemoveTestKey {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_test_key",
        path: "/api/v1/variables/test-key/remove",
        title: "Take back the key for test deployments",
        description: "From now on no test deployment gets a value from here. One that runs keeps what it has until it sleeps.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        only_live(ask)?;
        repos.variables().set_test_key(None)?;
        repos
            .events()
            .add(&DomainEvent::TestKeyChanged, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for ReadTestVariables {
    type Done = TestVariables;
    const FACTS: Facts = Facts {
        name: "read_test_variables",
        path: FOR_TEST,
        title: "Values for a test deployment",
        description: "Asked by a test deployment itself, with the key for tests. It gets the values for tests, with its own in their place where it has some, and never one that is live.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            key: Token(Secret::new("the-key-for-tests".to_owned())),
            deployment: Some("pr-12".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TestVariables, Stop> {
        let hash = token_hash(self.key.0.reveal());
        let key = repos.variables().test_key()?;
        if !key.is_some_and(|key| same(key.hash.as_bytes(), hash.as_bytes())) {
            return Err(ProblemCode::NotAllowed.into());
        }
        // A name that we can't read is no reason to leave it without values.
        let name = self.deployment.as_deref();
        let name = name.and_then(|name| name.parse::<Deployment>().ok());
        if let Some(name) = &name
            && make_room(name, repos)?
        {
            repos.variables().note_deployment(name, Some(ask.now))?;
        }
        let place = name.map_or(Place::Test, Place::Deployment);
        let values = set_for(&place, repos, &ask.secrets.root)?;
        Ok(TestVariables {
            values: values
                .iter()
                .map(|(variable, value)| TestVariable {
                    name: variable.as_str().to_owned(),
                    value: Token(value.clone()),
                })
                .collect(),
        })
    }
}
