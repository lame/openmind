//! What the rules get to know about a caller, a thing and the moment.

use std::collections::HashSet;

use cedar_policy::{Context, Entity, EntityUid, RestrictedExpression as Value};
use openmind_core::access::{ApiScope, Scope, Strength};
use openmind_core::id::{Id, Person};
use openmind_core::role::{Permission, RoleAt};
use openmind_ports::decide::{About, Broken, Writing};

use crate::names::{Names, text};
use crate::rules::broken;

/// How someone asks: the part of a question that a better sign-in, or a yes, would change.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub strength: Strength,
    pub is_agreed: bool,
    pub from_elsewhere: bool,
}

/// Who asks, as the rules know them.
#[derive(Debug)]
pub struct Caller {
    pub id: EntityUid,
    pub facts: Entity,
}

impl Caller {
    pub fn without_facts(id: &EntityUid) -> Self {
        Self {
            id: id.clone(),
            facts: Entity::with_uid(id.clone()),
        }
    }

    pub fn person(
        id: &Id<Person>,
        roles: &[RoleAt],
        about: &About,
        names: &Names,
    ) -> Result<Self, Broken> {
        let id = names.person(id.as_str());
        let held = names.permissions.iter().map(|(permission, name)| {
            let places = held_at(*permission, roles, about);
            (name.clone(), places_of(&places, names))
        });
        let facts = [("holds".to_owned(), Value::new_record(held).map_err(broken)?)];
        let facts = Entity::new(id.clone(), facts.into_iter().collect(), HashSet::new());
        let facts = facts.map_err(broken)?;
        Ok(Self { id, facts })
    }

    pub fn agent(
        grant: &str,
        person: &Id<Person>,
        scopes: &[ApiScope],
        names: &Names,
    ) -> Result<Self, Broken> {
        let id = names.agent(grant);
        let scopes = scopes.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        let scopes = Value::new_set(scopes.into_iter().map(Value::new_string));
        let person = Value::new_entity_uid(names.person(person.as_str()));
        let facts = [("scopes".to_owned(), scopes), ("person".to_owned(), person)];
        let facts = Entity::new(id.clone(), facts.into_iter().collect(), HashSet::new());
        let facts = facts.map_err(broken)?;
        Ok(Self { id, facts })
    }
}

/// Where someone holds a permission. A role for the whole company is written out as the company
/// and each place in question, so that a rule only compares two sets of places.
fn held_at(permission: Permission, roles: &[RoleAt], about: &About) -> Vec<Scope> {
    let giving = roles.iter().filter(|held| held.role.holds(permission));
    giving
        .flat_map(|held| {
            let whole = (held.at == Scope::Company).then_some(&about.places);
            let covered = whole.into_iter().flatten().cloned();
            covered.chain([held.at.clone()])
        })
        .collect()
}

fn places_of(places: &[Scope], names: &Names) -> Value {
    let places = places.iter();
    Value::new_set(places.map(|place| Value::new_entity_uid(names.place(place))))
}

fn written(writing: &Writing, names: &Names) -> Result<Value, Broken> {
    let author = writing.author.as_ref().map(|author| {
        let author = names.person(author.as_str());
        ("author".to_owned(), Value::new_entity_uid(author))
    });
    let facts = [
        (
            "audience".to_owned(),
            Value::new_string(text(writing.audience)?),
        ),
        (
            "sensitive".to_owned(),
            Value::new_bool(writing.is_sensitive),
        ),
    ];
    Value::new_record(facts.into_iter().chain(author)).map_err(broken)
}

pub fn thing(about: &About, names: &Names) -> Result<Entity, Broken> {
    let places = ("places".to_owned(), places_of(&about.places, names));
    let people = |all: &[Id<Person>]| {
        let all = all.iter().map(|one| names.person(one.as_str()));
        Value::new_set(all.map(Value::new_entity_uid))
    };
    let guardians = ("guardians".to_owned(), people(&about.guardians));
    let payers = ("payers".to_owned(), people(&about.payers));
    let leads = ("leads".to_owned(), people(&about.leads));
    let one = |name: &str, person: Option<&Id<Person>>| {
        let person = person.map(|person| names.person(person.as_str()));
        person.map(|person| (name.to_owned(), Value::new_entity_uid(person)))
    };
    let owner = one("owner", about.owner.as_ref());
    let calendar = one("calendar", about.calendar.as_ref());
    let writing = about.writing.as_ref();
    let writing = writing.map(|one| written(one, names)).transpose()?;
    let facts = [places, guardians, payers, leads]
        .into_iter()
        .chain(owner)
        .chain(calendar)
        .chain(writing.map(|writing| ("writing".to_owned(), writing)))
        .collect();
    Entity::new(names.thing.clone(), facts, HashSet::new()).map_err(broken)
}

pub fn context(now: Now) -> Result<Context, Broken> {
    let strength = match now.strength {
        Strength::Usual => 0,
        Strength::Fresh => 1,
        Strength::Strong => 2,
    };
    let facts = [
        ("strength", Value::new_long(strength)),
        ("agreed", Value::new_bool(now.is_agreed)),
        ("elsewhere", Value::new_bool(now.from_elsewhere)),
    ];
    let facts = facts.map(|(name, value)| (name.to_owned(), value));
    Context::from_pairs(facts).map_err(broken)
}
