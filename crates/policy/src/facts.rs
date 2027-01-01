//! What the rules get to know about a caller, a thing and the moment.

use std::collections::HashSet;

use cedar_policy::{Context, Entity, EntityUid, RestrictedExpression as Value};
use openmind_core::access::{ApiScope, Scope, Strength};
use openmind_core::id::{Id, Person};
use openmind_core::role::{CannotGive, Permission, RoleAt, may_give};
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
    /// For an agent, its person, with the roles and held-back flag that person has.
    pub person: Option<Entity>,
}

impl Caller {
    pub fn without_facts(id: &EntityUid) -> Self {
        Self {
            id: id.clone(),
            facts: Entity::with_uid(id.clone()),
            person: None,
        }
    }

    pub fn person(
        id: &Id<Person>,
        roles: &[RoleAt],
        held_back: bool,
        about: &About,
        names: &Names,
    ) -> Result<Self, Broken> {
        let id = names.person(id.as_str());
        let facts = person_facts(&id, roles, held_back, about, names)?;
        Ok(Self {
            id,
            facts,
            person: None,
        })
    }

    pub fn agent(
        grant: &str,
        owner: Caller,
        scopes: &[ApiScope],
        names: &Names,
    ) -> Result<Self, Broken> {
        let id = names.agent(grant);
        let scopes = scopes.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        let scopes = Value::new_set(scopes.into_iter().map(Value::new_string));
        let person = Value::new_entity_uid(owner.id.clone());
        let facts = [("scopes".to_owned(), scopes), ("person".to_owned(), person)];
        let facts = Entity::new(id.clone(), facts.into_iter().collect(), HashSet::new());
        let facts = facts.map_err(broken)?;
        Ok(Self {
            id,
            facts,
            person: Some(owner.facts),
        })
    }
}

fn person_facts(
    id: &EntityUid,
    roles: &[RoleAt],
    held_back: bool,
    about: &About,
    names: &Names,
) -> Result<Entity, Broken> {
    let held = names.permissions.iter().map(|(permission, name)| {
        let places = held_at(*permission, roles, about);
        (name.clone(), places_of(&places, names))
    });
    let holds = Value::new_record(held).map_err(broken)?;
    let listed = |is_held: &dyn Fn(Permission) -> bool| {
        let held = names.permissions.iter().filter(|(one, _)| is_held(*one));
        Value::new_set(held.map(|(_, name)| Value::new_string(name.clone())))
    };
    let holds_at = |permission: Permission, place: &Scope| {
        let mut roles = roles.iter();
        roles.any(|held| held.gives(permission, place))
    };
    let best = best_place(about, &holds_at);
    let there = listed(&|permission| best.is_some_and(|place| holds_at(permission, place)));
    let company = listed(&|permission| holds_at(permission, &Scope::Company));
    let anywhere = listed(&|permission| roles.iter().any(|held| held.role.holds(permission)));
    let facts = [
        ("holds".to_owned(), holds),
        ("there".to_owned(), there),
        ("company".to_owned(), company),
        ("anywhere".to_owned(), anywhere),
        ("gives_it".to_owned(), Value::new_bool(gives(roles, about))),
        ("held_back".to_owned(), Value::new_bool(held_back)),
    ];
    Entity::new(id.clone(), facts.into_iter().collect(), HashSet::new()).map_err(broken)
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

/// All that it takes must be held at the same place. This is the place where most of it is.
fn best_place<'a>(
    about: &'a About,
    holds_at: &dyn Fn(Permission, &Scope) -> bool,
) -> Option<&'a Scope> {
    let takes = about.takes.iter().flatten();
    let held = |place: &&Scope| takes.clone().filter(|one| holds_at(**one, place)).count();
    about.places.iter().max_by_key(held)
}

/// Whether they may give the role that it is about. An owner of a single studio is no role at all,
/// and the action says so to whoever may give roles.
fn gives(roles: &[RoleAt], about: &About) -> bool {
    let may = about.role.as_ref().map(|role| may_give(roles, role));
    !matches!(may, Some(Err(CannotGive::OnlyOwners | CannotGive::NotHeld)))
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
    let gains = ("gains".to_owned(), people(&about.gains));
    let leads = ("leads".to_owned(), people(&about.leads));
    let one = |name: &str, person: Option<&Id<Person>>| {
        let person = person.map(|person| names.person(person.as_str()));
        person.map(|person| (name.to_owned(), Value::new_entity_uid(person)))
    };
    let owner = one("owner", about.owner.as_ref());
    let calendar = one("calendar", about.calendar.as_ref());
    let writing = about.writing.as_ref();
    let writing = writing.map(|one| written(one, names)).transpose()?;
    let texts = |all: Vec<String>| Value::new_set(all.into_iter().map(Value::new_string));
    let company = about.takes_company.iter().map(text);
    let company = company.collect::<Result<_, _>>()?;
    let scopes = about.scopes.iter().map(text).collect::<Result<_, _>>()?;
    let takes = about.takes.as_ref();
    let takes = takes.map(|all| all.iter().map(text).collect::<Result<_, _>>());
    let takes = takes.transpose()?.map(texts);
    let agent = about.proposed_by.as_ref();
    let agent = agent.map(|agent| Value::new_entity_uid(names.agent(agent.as_str())));
    let signs = [
        ("needs_strong", about.needs_strong),
        ("needs_person", about.needs_person),
        ("serious", about.is_serious),
    ];
    let signs = signs.map(|(name, is_so)| (name.to_owned(), Value::new_bool(is_so)));
    let facts = [places, guardians, payers, gains, leads]
        .into_iter()
        .chain(owner)
        .chain(calendar)
        .chain(writing.map(|writing| ("writing".to_owned(), writing)))
        .chain([
            ("scopes".to_owned(), texts(scopes)),
            ("takes_company".to_owned(), texts(company)),
        ])
        .chain(takes.map(|takes| ("takes".to_owned(), takes)))
        .chain(agent.map(|agent| ("proposed_by".to_owned(), agent)))
        .chain(signs)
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
