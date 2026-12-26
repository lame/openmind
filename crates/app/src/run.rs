//! The one path of every action: read it, ask whether it is allowed, run it, keep the receipt.

use openmind_contract::problem::{Problem, ProblemCode};
use openmind_core::access::{Actor, Denied, Need};
use openmind_core::keys::Purpose;
use openmind_ports::database::DbFault;
use openmind_ports::repos::{Ending, Receipt, ReceiptKey, Repos, Store};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::action::{Ask, Command, Facts, Query, Risk, SessionChange, Stop};
use crate::actions::{Answer, Failed, Input, Outcome, Sent};

const SHORTEST_KEY: usize = 16;
const LONGEST_KEY: usize = 128;

/// Answers a question.
pub fn answer<Q: Query>(store: &dyn Store, ask: &Ask<'_>, sent: Sent<'_>) -> Outcome {
    let ask_it = || {
        let query: Q = read(sent.input)?;
        allow(ask.actor, &Q::FACTS, &query.needs())?;
        let mut answer = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            answer = query.run(repos, ask);
            Ok(())
        })?;
        Ok(Answer {
            body: json(&answer?)?,
            session: SessionChange::None,
        })
    };
    ask_it().map_err(|stop| failed(stop, ask))
}

/// Runs a command once for each idempotency key, however often it is sent.
pub fn execute<C: Command>(store: &dyn Store, ask: &Ask<'_>, sent: Sent<'_>) -> Outcome {
    let run_it = || {
        let command: C = read(sent.input)?;
        let once = Once::of(&command, ask, sent.idempotency_key)?;
        change(store, Ending::Keep, |repos| {
            if let Some(answer) = once.answer_from_before(repos)? {
                return Ok(Answer {
                    body: answer,
                    session: SessionChange::None,
                });
            }
            let done = permitted(&command, repos, ask)?;
            let body = json(&done)?;
            once.keep(repos, &body, ask)?;
            let session = C::session(&done);
            Ok(Answer { body, session })
        })
    };
    run_it().map_err(|stop| failed(stop, ask))
}

/// What the command would answer. Nothing is kept, and the same rules and permissions apply.
pub fn preview<C: Command>(store: &dyn Store, ask: &Ask<'_>, input: &str) -> Outcome {
    let try_it = || {
        let command: C = read(Input::Json(input))?;
        change(store, Ending::Undo, |repos| {
            Ok(Answer {
                body: json(&permitted(&command, repos, ask)?)?,
                session: SessionChange::None,
            })
        })
    };
    try_it().map_err(|stop| failed(stop, ask))
}

/// What one command of several did.
#[derive(Clone, Debug)]
pub struct Stepped {
    /// JSON.
    pub answer: String,
    /// What was understood, as JSON: with what was left out, and without what means nothing.
    pub understood: String,
    /// An agent may not make it alone.
    pub needs_person: bool,
}

/// Runs a command inside a transaction that others share. It keeps no receipt of its own.
pub fn step<C: Command>(repos: &dyn Repos, ask: &Ask<'_>, input: &str) -> Result<Stepped, Stop> {
    let command: C = read(Input::Json(input))?;
    Ok(Stepped {
        answer: json(&permitted(&command, repos, ask)?)?,
        understood: json(&command)?,
        needs_person: reaches_people::<C>() || command.needs().asks_for_a_sign_in(),
    })
}

fn reaches_people<C: Command>() -> bool {
    C::RISK >= Risk::ReachesPeople
}

fn change(
    store: &dyn Store,
    ending: Ending,
    work: impl Fn(&dyn Repos) -> Result<Answer, Stop>,
) -> Result<Answer, Stop> {
    let mut answer = Err(DbFault::Unavailable.into());
    store.change(&mut |repos| {
        answer = work(repos);
        Ok(match &answer {
            Ok(_) | Err(Stop::RefusedAndNoted(_)) => ending,
            // Nothing stays behind, whatever it wrote before.
            Err(Stop::Refused(_) | Stop::Db(_)) => Ending::Undo,
        })
    })?;
    answer
}

fn permitted<C: Command>(command: &C, repos: &dyn Repos, ask: &Ask<'_>) -> Result<C::Done, Stop> {
    allow(ask.actor, &C::FACTS, &command.needs())?;
    if matches!(ask.actor, Actor::Agent { .. }) && reaches_people::<C>() {
        // It can propose it, for a person to look at.
        return Err(ProblemCode::NeedsPerson.into());
    }
    command.run(repos, ask)
}

/// An agent also needs the grant, on top of what its person may do.
pub(crate) fn allow(actor: &Actor, facts: &Facts, need: &Need) -> Result<(), Stop> {
    let granted = match (actor, facts.scope) {
        (Actor::Agent { scopes, .. }, Some(scope)) if scopes.contains(&scope) => Ok(()),
        (Actor::Agent { .. }, Some(_)) => Err(Denied::NotAllowed),
        (Actor::Agent { .. }, None) => Err(Denied::PersonOnly),
        (Actor::Visitor | Actor::Person { .. } | Actor::Job(_), _) => Ok(()),
    };
    permit(actor.meets(need).and(granted))
}

/// For a need that shows only once the data is read.
pub(crate) fn require(actor: &Actor, need: &Need) -> Result<(), Stop> {
    permit(actor.meets(need))
}

fn permit(verdict: Result<(), Denied>) -> Result<(), Stop> {
    let code = match verdict {
        Ok(()) => return Ok(()),
        Err(Denied::SignIn) => ProblemCode::NeedsSignIn,
        Err(Denied::FreshSignIn) => ProblemCode::NeedsFreshSignIn,
        Err(Denied::StrongSignIn) => ProblemCode::NeedsStrongSignIn,
        Err(Denied::NotAllowed) => ProblemCode::NotAllowed,
        Err(Denied::PersonOnly) => ProblemCode::NeedsPerson,
    };
    Err(code.into())
}

/// One request, known by who sent it and the key they gave it.
struct Once {
    command: &'static str,
    request_hash: String,
    is_secret: bool,
    /// `None` for a visitor: strangers cannot be told apart, so nobody may read another's answer
    /// by guessing a key. A command open to visitors must itself be safe to repeat.
    key: Option<ReceiptKey>,
}

impl Once {
    fn of<C: Command>(command: &C, ask: &Ask<'_>, key: Option<&str>) -> Result<Self, Stop> {
        let key = key
            .filter(|key| (SHORTEST_KEY..=LONGEST_KEY).contains(&key.len()) && key.is_ascii())
            .ok_or(ProblemCode::NeedsIdempotencyKey)?;
        let actor = match ask.actor {
            Actor::Visitor | Actor::Job(_) => None,
            Actor::Person { id, .. } => Some(id.as_str()),
            Actor::Agent { grant, .. } => Some(grant.as_str()),
        };
        Ok(Self {
            command: C::FACTS.name,
            // Of what was understood, not of the text, so spaces do not make it another request.
            // With a key, because it may hold a password.
            request_hash: ask
                .secrets
                .root
                .mark_text(Purpose::Request, &json(command)?),
            is_secret: C::SHOWN_ONCE,
            key: actor.map(|actor| ReceiptKey {
                actor: actor.to_owned(),
                idempotency_key: key.to_owned(),
            }),
        })
    }

    fn answer_from_before(&self, repos: &dyn Repos) -> Result<Option<String>, Stop> {
        let Some(key) = &self.key else {
            return Ok(None);
        };
        match repos.receipts().find(key)? {
            None => Ok(None),
            Some(receipt)
                if receipt.command == self.command && receipt.request_hash == self.request_hash =>
            {
                if self.is_secret {
                    return Err(ProblemCode::ShownOnce.into());
                }
                Ok(Some(receipt.answer_json))
            }
            Some(_) => Err(ProblemCode::KeyUsedBefore.into()),
        }
    }

    fn keep(&self, repos: &dyn Repos, answer: &str, ask: &Ask<'_>) -> Result<(), DbFault> {
        let Some(key) = &self.key else {
            return Ok(());
        };
        let receipt = Receipt {
            command: self.command.to_owned(),
            request_hash: self.request_hash.clone(),
            answer_json: if self.is_secret { "null" } else { answer }.to_owned(),
        };
        repos.receipts().keep(key, &receipt, ask.now)
    }
}

/// The reason is left out of the problem, because it could repeat what was sent.
pub(crate) fn read<T: DeserializeOwned>(input: Input<'_>) -> Result<T, Stop> {
    let read = match input {
        Input::Json(text) => serde_json::from_str(text).ok(),
        Input::Pairs(text) => serde_urlencoded::from_str(text).ok(),
    };
    Ok(read.ok_or(ProblemCode::UnreadableRequest)?)
}

fn json(value: &impl Serialize) -> Result<String, Stop> {
    serde_json::to_string(value).map_err(|_| DbFault::TooLarge.into())
}

pub(crate) fn failed(stop: Stop, ask: &Ask<'_>) -> Failed {
    let (refusal, cause) = match stop {
        Stop::Refused(refusal) | Stop::RefusedAndNoted(refusal) => (refusal, None),
        Stop::Db(fault) => (ProblemCode::Unavailable.into(), Some(fault)),
    };
    Failed {
        problem: Problem {
            code: refusal.code,
            status: refusal.code.status(),
            params: refusal.params,
            fields: refusal.fields,
            reference: ask.ids.next("ref"),
        },
        cause,
    }
}
