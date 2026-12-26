//! What the flags give someone: asked by a page for its visitor, or tried by staff.

use std::collections::BTreeMap;

use openmind_contract::flags::{FlagReason, FlagTried, FlagValue, FlagValues, FlagsTried};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission};
use openmind_core::flag::{
    Deciding, Decision, Environment, PERSON, Traits, VISITOR, Variation, Who, Why,
};
use openmind_core::id::{Id, Person};
use openmind_core::pass::{PassState, UsesLeft};
use openmind_ports::repos::Repos;
use openmind_ports::repos::flags::Audience;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::known::Read;
use super::makes;
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Stop};
use crate::levels::level_now;
use crate::passes::worth::{earliest_today, state_shown};
use crate::run::require;

const LONGEST_WHO: usize = 4_000;
const MOST_KINDS: usize = 10;
const LONGEST_VISITOR: usize = 64;

/// The answer to an environment that was left out: what visitors see.
fn live() -> Environment {
    Environment::Live
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvaluateFlags {
    /// A random id that the site made for this browser. Leave it out for someone who did not agree
    /// to such an id: whatever is drawn then gives them the first or the old variation.
    #[serde(default)]
    pub visitor: Option<String>,
    /// More about them, as JSON by kind, such as `{"visitor":{"country":"US"}}`. It stands in the
    /// address, so nothing personal. What we know of someone who signed in we add ourselves.
    #[serde(default)]
    pub who: Option<String>,
    /// The keys of the flags that are asked for, with commas between them. Without it, all.
    #[serde(default)]
    pub flags: Option<String>,
    #[serde(default = "live")]
    pub environment: Environment,
}

fn read_who(typed: Option<&str>) -> Result<Who, Refusal> {
    let Some(text) = typed.filter(|text| !text.trim().is_empty()) else {
        return Ok(Who::default());
    };
    let read = serde_json::from_str::<Who>(text).ok();
    let fits = |who: &Who| text.len() <= LONGEST_WHO && who.0.len() <= MOST_KINDS;
    read.filter(fits).ok_or_else(|| Refusal::wrong("who"))
}

/// What Openmind itself knows of someone who signed in.
fn person(id: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Traits, Stop> {
    let mut known = Map::new();
    if let Some(level) = level_now(repos, id, ask.now)? {
        known.insert("level".to_owned(), level.name.into());
    }
    let has = repos.tags().of(id)?;
    let tags = repos.tags().all()?.into_iter();
    let tags = tags.filter(|tag| has.contains(&tag.id)).map(|tag| tag.name);
    known.insert("tags".to_owned(), tags.collect::<Vec<_>>().into());
    let passes = repos.passes().of(id)?;
    let today = earliest_today(repos, ask.now)?;
    let has_pass = passes.iter().any(|pass| {
        let is_active = state_shown(&pass.facts, today) == PassState::Active;
        is_active && pass.facts.left != UsesLeft::Count(0)
    });
    known.insert("has_pass".to_owned(), has_pass.into());
    let is_staff = !repos.people().roles(id)?.is_empty();
    known.insert("is_staff".to_owned(), is_staff.into());
    Ok(Traits {
        key: id.as_str().to_owned(),
        known,
    })
}

/// The keys between the commas.
fn listed(asked: Option<&str>) -> Option<Vec<String>> {
    asked.map(|asked| {
        let keys = asked.split(',').map(str::trim);
        keys.filter(|key| !key.is_empty())
            .map(str::to_owned)
            .collect()
    })
}

fn value(variations: &[Variation], wanted: &str) -> Option<Value> {
    let mut variations = variations.iter();
    let found = variations.find(|one| one.key == wanted)?;
    Some(found.value.clone())
}

impl Query for EvaluateFlags {
    type Answer = FlagValues;
    const FACTS: Facts = Facts {
        name: "evaluate_flags",
        path: "/api/v1/flags/evaluate",
        title: "What the flags give a visitor",
        description: "The variation and value of each flag for one visitor. Only flags that web pages may ask for. One that is missing decides nothing, so the page shows what it has. Never use a flag of a page to guard something secret: anyone can read what it says.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {
            visitor: Some("3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a".to_owned()),
            who: Some("{\"visitor\":{\"country\":\"US\"}}".to_owned()),
            flags: Some("new-heading".to_owned()),
            environment: Environment::Live,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagValues, Stop> {
        let mut who = read_who(self.who.as_deref())?;
        // A page can say anything, so who someone is comes from their sign-in alone.
        who.0.remove(PERSON);
        if let Some(visitor) = &self.visitor {
            if visitor.is_empty() || visitor.len() > LONGEST_VISITOR {
                return Err(Refusal::wrong("visitor").into());
            }
            let traits = who.0.entry(VISITOR.to_owned()).or_default();
            traits.key.clone_from(visitor);
        }
        // Not an agent, because a page asks for the one who looks at it.
        if let Actor::Person { id, .. } | Actor::OnSite { person: id, .. } = ask.actor {
            who.0.insert(PERSON.to_owned(), person(id, repos, ask)?);
        }
        let only = listed(self.flags.as_deref());
        let read = Read::of(self.environment, only.as_deref(), &who, repos, ask)?;
        let flags = repos.flags().variations(Audience::Sites, only.as_deref())?;
        let mut deciding = Deciding::new(&who, &read);
        let mut given = BTreeMap::new();
        for (key, variations) in &flags {
            let Some(decision) = deciding.decide(key) else {
                continue;
            };
            let variation = decision.variation.to_owned();
            if let Some(value) = value(variations, &variation) {
                given.insert(key.clone(), FlagValue { variation, value });
            }
        }
        Ok(FlagValues { flags: given })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TryFlags {
    pub environment: Environment,
    /// Whom to try it for, as JSON by kind, such as `{"visitor":{"key":"a","country":"US"}}`. For
    /// a person the key is their id, and what we know of them is filled in.
    pub who: String,
    /// Without it, all.
    #[serde(default)]
    pub flags: Option<String>,
}

fn reason(why: Why<'_>) -> FlagReason {
    match why {
        Why::Off => FlagReason::Off,
        Why::Needs { flag } => FlagReason::Needs {
            flag: flag.to_owned(),
        },
        Why::Chosen => FlagReason::Chosen,
        Why::Rule { id } => FlagReason::Rule { id: id.to_owned() },
        Why::Otherwise => FlagReason::Otherwise,
    }
}

fn tried(key: &str, variations: &[Variation], decision: Decision<'_>) -> Option<FlagTried> {
    Some(FlagTried {
        key: key.to_owned(),
        variation: decision.variation.to_owned(),
        value: value(variations, decision.variation)?,
        why: reason(decision.why),
    })
}

impl Query for TryFlags {
    type Answer = FlagsTried;
    const FACTS: Facts = Facts {
        name: "try_flags",
        path: "/api/v1/flags/try",
        title: "Try the flags for someone",
        description: "What each flag gives the visitor or person that is described, and why. Nobody sees it and nothing is counted.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            environment: Environment::Test,
            who: "{\"visitor\":{\"key\":\"ana\",\"country\":\"US\"}}".to_owned(),
            flags: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagsTried, Stop> {
        let mut who = read_who(Some(&self.who))?;
        if let Some(key) = who.key(PERSON) {
            // The answers tell what we know of them.
            require(ask.actor, &Need::CanSomewhere(Permission::PeopleView))?;
            let id = key.parse().map_err(|_| Refusal::wrong("who"))?;
            repos.people().name(&id)?.ok_or(ProblemCode::NotFound)?;
            who.0.insert(PERSON.to_owned(), person(&id, repos, ask)?);
        }
        let only = listed(self.flags.as_deref());
        let read = Read::of(self.environment, only.as_deref(), &who, repos, ask)?;
        let flags = repos.flags().variations(Audience::Staff, only.as_deref())?;
        let mut deciding = Deciding::new(&who, &read);
        let items = flags.iter().filter_map(|(key, variations)| {
            let decision = deciding.decide(key)?;
            tried(key, variations, decision)
        });
        let items = items.collect();
        let segments = read.segments.keys();
        Ok(FlagsTried {
            items,
            segments: segments
                .filter(|segment| deciding.is_in(segment))
                .cloned()
                .collect(),
        })
    }
}
