//! Tries several changes one after the other, and tells what they do.

use std::collections::BTreeMap;

use openmind_contract::change_sets::{ChangePreview, ProposedChange};
use openmind_core::access::{Actor, Strength};
use openmind_core::keys::Purpose;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use serde_json::{Map, Value};

use crate::action::{Ask, Refusal, Stop};
use crate::actions::{Action, all};
use crate::run::failed;

/// Changes to these cannot be part of a set themselves.
const OWN_PATH: &str = "/api/v1/change-sets";
/// The letters of an id after its kind.
const ID_BODY: usize = 26;

/// What the changes did, up to the first that was refused.
#[derive(Debug, Default)]
pub struct Tried {
    pub previews: Vec<ChangePreview>,
    pub answers: Vec<Value>,
    pub names: BTreeMap<String, String>,
    /// Something they speak of has no name, so nobody could see what they are about.
    pub has_nameless: bool,
    pub needs_person: bool,
    /// Why they ended early, and at which change, from 1.
    pub refused: Option<(usize, Refusal)>,
}

impl Tried {
    /// Stands for what a person saw, with the names. New ids are not part of it, so it stays the
    /// same until the meaning changes. `None` if there is nothing to agree to.
    pub fn hash(&self, ask: &Ask<'_>) -> Result<Option<String>, DbFault> {
        if self.refused.is_some() || self.has_nameless {
            return Ok(None);
        }
        let text =
            serde_json::to_string(&(&self.previews, &self.names)).map_err(|_| DbFault::TooLarge)?;
        Ok(Some(ask.secrets.root.mark_text(Purpose::Preview, &text)))
    }
}

/// The action that a set of changes may name.
pub fn action(name: &str) -> Option<Action> {
    all().into_iter().find(|action| {
        let facts = action.facts;
        let is_own = facts.path.starts_with(OWN_PATH);
        facts.name == name && facts.scope.is_some() && action.step.is_some() && !is_own
    })
}

/// Makes the changes in this transaction. Whoever calls this undoes it, or keeps it if none was
/// refused.
pub fn make(
    changes: &[ProposedChange],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Tried, DbFault> {
    let mut tried = Tried::default();
    // Before the first change, so a thing has the name that people know, not one it is given here.
    for change in changes {
        name_known(&change.input, &mut tried, repos)?;
    }
    for change in changes {
        match one(change, &mut tried, repos, ask) {
            Ok(preview) => tried.previews.push(preview),
            Err(Stop::Db(fault)) => return Err(fault),
            Err(Stop::Refused(refusal) | Stop::RefusedAndNoted(refusal)) => {
                tried.previews.push(ChangePreview {
                    problem: Some(failed(refusal.clone().into(), ask).problem),
                    ..untried(change)
                });
                tried.refused = Some((tried.previews.len(), refusal));
                break;
            }
        }
    }
    let left = changes.iter().skip(tried.previews.len()).map(untried);
    tried.previews.extend(left.collect::<Vec<_>>());
    name_made(&mut tried, repos)?;
    Ok(tried)
}

/// What was kept from an earlier try, with the names of today.
pub fn kept(previews: &[ChangePreview], repos: &dyn Repos) -> Result<Tried, DbFault> {
    let mut tried = Tried {
        previews: previews.to_vec(),
        ..Tried::default()
    };
    for preview in previews {
        name_known(&preview.input, &mut tried, repos)?;
    }
    Ok(tried)
}

fn untried(change: &ProposedChange) -> ChangePreview {
    ChangePreview {
        action: change.action.clone(),
        input: change.input.clone(),
        happens: BTreeMap::new(),
        sessions: 0,
        problem: None,
    }
}

fn one(
    change: &ProposedChange,
    tried: &mut Tried,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ChangePreview, Stop> {
    let step = action(&change.action)
        .and_then(|action| action.step)
        .ok_or_else(|| Refusal::wrong("action"))?;
    let input = filled(&Value::Object(change.input.clone()), &tried.answers)?;
    let before = repos.change_sets().mark()?;
    let done = step(repos, ask, &input.to_string())?;
    let after = repos.change_sets().mark()?;
    let answer = serde_json::from_str(&done.answer).map_err(|_| DbFault::TooLarge)?;
    tried.answers.push(answer);
    tried.needs_person |= done.needs_person;
    Ok(ChangePreview {
        happens: repos.change_sets().happened_since(before)?,
        sessions: after
            .planned_sessions
            .saturating_sub(before.planned_sessions),
        ..untried(change)
    })
}

/// `{ "made_by": 1, "field": "service_id" }`, as the number of the change and the field.
fn made_by(object: &Map<String, Value>) -> Option<(usize, &str)> {
    let number = object.get("made_by")?.as_u64()?;
    let field = object.get("field")?.as_str()?;
    let number = usize::try_from(number).ok()?;
    (object.len() == 2).then_some((number, field))
}

/// The input with the ids that earlier changes made.
fn filled(input: &Value, answers: &[Value]) -> Result<Value, Refusal> {
    match input {
        Value::Object(object) => {
            if let Some((number, field)) = made_by(object) {
                let answer = number.checked_sub(1).and_then(|at| answers.get(at));
                let made = answer.and_then(|answer| answer.get(field));
                return made.cloned().ok_or_else(|| Refusal::wrong("made_by"));
            }
            let fields = object.iter();
            let filled = fields.map(|(name, value)| Ok((name.clone(), filled(value, answers)?)));
            filled.collect::<Result<_, Refusal>>().map(Value::Object)
        }
        Value::Array(items) => {
            let filled = items.iter().map(|item| filled(item, answers));
            filled.collect::<Result<_, _>>().map(Value::Array)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Ok(input.clone()),
    }
}

/// Asks what the things are called that are there already.
fn name_known(
    input: &Map<String, Value>,
    tried: &mut Tried,
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let mut texts = Vec::new();
    input
        .values()
        .for_each(|value| find_texts(value, &mut texts));
    for id in texts.into_iter().filter(|text| is_id(text)) {
        match repos.change_sets().name_of(id)? {
            Some(name) => {
                tried.names.insert(id.to_owned(), name);
            }
            None => tried.has_nameless = true,
        }
    }
    Ok(())
}

/// And those that the changes make, by the number of the change and the field.
fn name_made(tried: &mut Tried, repos: &dyn Repos) -> Result<(), DbFault> {
    for (number, answer) in (1_usize..).zip(&tried.answers) {
        for (field, id) in answer.as_object().into_iter().flatten() {
            if let Some(id) = id.as_str().filter(|id| is_id(id))
                && let Some(name) = repos.change_sets().name_of(id)?
            {
                tried.names.insert(format!("{number}.{field}"), name);
            }
        }
    }
    Ok(())
}

/// Three letters, a line and the rest, as every id of ours.
fn is_id(text: &str) -> bool {
    text.split_once('_').is_some_and(|(kind, rest)| {
        kind.len() == 3
            && kind.bytes().all(|letter| letter.is_ascii_lowercase())
            && rest.len() == ID_BODY
            && rest
                .bytes()
                .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())
    })
}

fn find_texts<'a>(value: &'a Value, texts: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => texts.push(text),
        Value::Object(object) => object.values().for_each(|value| find_texts(value, texts)),
        Value::Array(items) => items.iter().for_each(|item| find_texts(item, texts)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The person who asks, or for whom an agent asks, as if they had just signed in. Only for trying:
/// it shows what they could do, and nothing of it is kept.
pub fn at_their_best(actor: &Actor) -> Actor {
    match actor {
        Actor::Person { id, roles, .. }
        | Actor::Agent {
            person: id, roles, ..
        } => Actor::Person {
            id: id.clone(),
            roles: roles.clone(),
            strength: Strength::Strong,
        },
        Actor::Visitor | Actor::Job(_) => actor.clone(),
    }
}
