//! What the flags give someone: asked by a page for its visitor, or tried by staff.

use std::collections::BTreeMap;

use openmind_contract::flags::{FlagReason, FlagTried, FlagValue, FlagValues, FlagsTried};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission};
use openmind_core::flag::{
    Decision, Environment, PERSON, Traits, VISITOR, Who, Why, decide, is_in_segment,
};
use openmind_core::id::{Id, Person};
use openmind_core::pass::PassState;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flags::FlagRow;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::known::Read;
use super::makes;
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Stop};
use crate::levels::level_now;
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
    let mut states = passes.iter().map(|pass| pass.facts.state);
    let has_pass = states.any(|state| state == PassState::Active);
    known.insert("has_pass".to_owned(), has_pass.into());
    let is_staff = !repos.people().roles(id)?.is_empty();
    known.insert("is_staff".to_owned(), is_staff.into());
    Ok(Traits {
        key: id.as_str().to_owned(),
        known,
    })
}

fn is_asked(flag: &FlagRow, asked: Option<&str>) -> bool {
    asked.is_none_or(|asked| asked.split(',').any(|key| key.trim() == flag.key))
}

fn value(flag: &FlagRow, variation: &str) -> Option<Value> {
    let mut variations = flag.variations.iter();
    let found = variations.find(|one| one.key == variation)?;
    Some(found.value.clone())
}

impl Query for EvaluateFlags {
    type Answer = FlagValues;
    const FACTS: Facts = Facts {
        name: "evaluate_flags",
        path: "/api/v1/public/flags/evaluate",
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
        if let Actor::Person { id, .. } = ask.actor {
            who.0.insert(PERSON.to_owned(), person(id, repos, ask)?);
        }
        let read = Read::all(self.environment, &who, repos, ask)?;
        let asked = self.flags.as_deref();
        let flags = read
            .flags
            .iter()
            .filter(|flag| flag.for_sites && is_asked(flag, asked));
        let given = flags.filter_map(|flag| {
            let variation = decide(&flag.key, &who, &read)?.variation.to_owned();
            let value = value(flag, &variation)?;
            Some((flag.key.clone(), FlagValue { variation, value }))
        });
        Ok(FlagValues {
            flags: given.collect::<BTreeMap<_, _>>(),
        })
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

fn tried(flag: &FlagRow, decision: Decision<'_>) -> Option<FlagTried> {
    Some(FlagTried {
        key: flag.key.clone(),
        variation: decision.variation.to_owned(),
        value: value(flag, decision.variation)?,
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
        let read = Read::all(self.environment, &who, repos, ask)?;
        let asked = self.flags.as_deref();
        let flags = read.flags.iter().filter(|flag| is_asked(flag, asked));
        let items = flags.filter_map(|flag| tried(flag, decide(&flag.key, &who, &read)?));
        let segments = read.segments.keys();
        Ok(FlagsTried {
            items: items.collect(),
            segments: segments
                .filter(|segment| is_in_segment(segment, &who, &read))
                .cloned()
                .collect(),
        })
    }
}
