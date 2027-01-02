//! The one path of every action: read it, ask whether it is allowed, run it, keep the receipt.

use openmind_contract::problem::{FieldProblem, Problem, ProblemCode};
use openmind_contract::typed;
use openmind_core::access::{Actor, Denied, Need, Scope};
use openmind_core::keys::Purpose;
use openmind_core::role::Permission;
use openmind_ports::database::DbFault;
use openmind_ports::repos::{Ending, Receipt, ReceiptKey, Repos, Store};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, SessionChange, Stop};
use crate::actions::{Answer, Failed, Input, Outcome, Sent};

const SHORTEST_KEY: usize = 16;
const LONGEST_KEY: usize = 128;

/// What someone with only a PIN at the desk does though it asks for no more than a sign-in. All else of
/// that kind is about themselves, and a colleague may have seen them type the PIN.
const AT_DESK: [&str; 7] = [
    "get_me",
    "sign_out",
    "start_confirm",
    "stay_at_desk",
    // Of what the desk sold.
    "get_gift_card_code",
    // What stands on their home page, with which they begin.
    "get_my_favorites",
    "set_my_favorites",
];

/// What they do not do with only a PIN though their role at the desk allows it: it is about themselves
/// too. A calendar that a colleague connects in their name would stay after the turn.
const NOT_AT_DESK: [&str; 8] = [
    "start_connection",
    "finish_connection",
    "disconnect_app",
    "get_my_calendar",
    "set_my_work_hours",
    "get_my_board_emails",
    "set_my_board_emails",
    // It says that the hours are right, and their pay follows from it.
    "send_week",
];

// There are over a hundred actions, and what is generic is compiled again for each of them. So the
// generic parts only read and write JSON, and leave the steps to parts that exist once.

/// Answers a question.
pub fn answer<Q: Query>(store: &dyn Store, ask: &Ask<'_>, sent: Sent<'_>) -> Outcome {
    let query = read_whole::<Q>(sent.input);
    look(store, ask, &|repos| {
        let Whole {
            input: query,
            wrong,
        } = query.as_ref().map_err(|code| Stop::from(*code))?;
        match repos {
            None => {
                allow(ask, &Q::FACTS, &query.needs())?;
                fits(wrong).map(|()| String::new())
            }
            Some(repos) => json(&query.run(repos, ask)?),
        }
    })
}

type LookWork<'a> = dyn Fn(Option<&dyn Repos>) -> Result<String, Stop> + 'a;
type ChangeWork<'a> = dyn Fn(&dyn Repos) -> Result<Answer, Stop> + 'a;

/// Asks `work` first without the data, whether it is allowed.
fn look(store: &dyn Store, ask: &Ask<'_>, work: &LookWork<'_>) -> Outcome {
    let ask_it = || {
        work(None)?;
        let mut answer = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            answer = work(Some(repos));
            Ok(())
        })?;
        Ok(Answer {
            body: answer?,
            session: SessionChange::None,
        })
    };
    ask_it().map_err(|stop| failed(stop, ask))
}

/// A command that was read, without its type.
trait Ready {
    fn about(&self) -> About;
    fn needs(&self) -> Need;
    /// The fields that are outside the limits of their types.
    fn wrong(&self) -> &[FieldProblem];
    /// What was understood, as JSON.
    fn understood(&self) -> Result<String, Stop>;
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Answer, Stop>;
}

struct About {
    facts: Facts,
    risk: Risk,
    is_secret: bool,
    is_remembered: bool,
    searches_first: bool,
}

/// A request that was read, with the fields that do not fit.
struct Whole<T> {
    input: T,
    wrong: Vec<FieldProblem>,
}

impl<C: Command> Ready for Whole<C> {
    fn about(&self) -> About {
        About {
            facts: C::FACTS,
            risk: self.input.risk(),
            is_secret: C::SHOWN_ONCE,
            is_remembered: C::IS_REMEMBERED,
            searches_first: C::SEARCHES_FIRST,
        }
    }

    fn needs(&self) -> Need {
        self.input.needs()
    }

    fn wrong(&self) -> &[FieldProblem] {
        &self.wrong
    }

    fn understood(&self) -> Result<String, Stop> {
        json(&self.input)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Answer, Stop> {
        let done = self.input.run(repos, ask)?;
        Ok(Answer {
            body: json(&done)?,
            session: C::session(&done),
        })
    }
}

/// Runs a command once for each idempotency key, however often it is sent.
pub fn execute<C: Command>(store: &dyn Store, ask: &Ask<'_>, sent: Sent<'_>) -> Outcome {
    match read_command::<C>(sent.input) {
        Ok(command) => execute_ready(&command, store, ask, sent.idempotency_key),
        Err(code) => Err(failed(code.into(), ask)),
    }
}

fn execute_ready(
    command: &dyn Ready,
    store: &dyn Store,
    ask: &Ask<'_>,
    key: Option<&str>,
) -> Outcome {
    let ask = &Ask {
        pieces: ask.pieces.filter(|_| command.about().searches_first),
        ..*ask
    };
    let run_it = || {
        let once = Once::of(command, ask, key)?;
        change(store, Ending::Keep, &|repos| {
            if let Some(body) = once.answer_from_before(repos)? {
                return Ok(Answer {
                    body,
                    session: SessionChange::None,
                });
            }
            crate::started::finish(repos, ask, key.unwrap_or_default())?;
            let answer = permitted(command, repos, ask)?;
            note_address(repos, ask)?;
            once.keep(repos, &answer.body, ask)?;
            Ok(answer)
        })
    };
    run_it().map_err(|stop| failed(stop, ask))
}

/// Keeps where our pages are, for the links of what is sent later. Whoever may change the company
/// says so by working there, so it follows when the domain changes.
fn note_address(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let runs_it = Need::Can(Permission::CompanyEdit, Scope::Company);
    let is_here = matches!(ask.actor, Actor::Person { .. }) && !ask.is_from_elsewhere();
    if !is_here || require(ask.actor, &runs_it).is_err() {
        return Ok(());
    }
    if repos.company().address()?.as_deref() == Some(ask.origin) {
        return Ok(());
    }
    repos.company().set_address(ask.origin)
}

/// What the command would answer. Nothing is kept, and the same rules and permissions apply.
pub fn preview<C: Command>(store: &dyn Store, ask: &Ask<'_>, input: &str) -> Outcome {
    match read_command::<C>(Input::Json(input)) {
        Ok(command) => preview_ready(&command, store, ask),
        Err(code) => Err(failed(code.into(), ask)),
    }
}

fn preview_ready(command: &dyn Ready, store: &dyn Store, ask: &Ask<'_>) -> Outcome {
    let ask = &Ask {
        pieces: ask.pieces.filter(|_| command.about().searches_first),
        ..*ask
    };
    let tried = change(store, Ending::Undo, &|repos| {
        Ok(Answer {
            session: SessionChange::None,
            ..permitted(command, repos, ask)?
        })
    });
    tried.map_err(|stop| failed(stop, ask))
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
    step_ready(&read_command::<C>(Input::Json(input))?, repos, ask)
}

fn step_ready(command: &dyn Ready, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Stepped, Stop> {
    Ok(Stepped {
        answer: permitted(command, repos, ask)?.body,
        understood: command.understood()?,
        needs_person: reaches_people(command.about().risk) || command.needs().asks_for_a_sign_in(),
    })
}

fn reaches_people(risk: Risk) -> bool {
    risk >= Risk::ReachesPeople
}

fn change(store: &dyn Store, ending: Ending, work: &ChangeWork<'_>) -> Result<Answer, Stop> {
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

fn permitted(command: &dyn Ready, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Answer, Stop> {
    let about = command.about();
    admit(ask, &about.facts, about.risk, &command.needs())?;
    fits(command.wrong())?;
    command.run(repos, ask)
}

/// Whether the caller may make this change, as far as it shows before anything is read.
pub(crate) fn admit(ask: &Ask<'_>, facts: &Facts, risk: Risk, need: &Need) -> Result<(), Stop> {
    allow(ask, facts, need)?;
    if matches!(ask.actor, Actor::Agent { .. }) && reaches_people(risk) {
        // It can propose it, for a person to look at.
        return Err(ProblemCode::NeedsPerson.into());
    }
    Ok(())
}

/// A page with another address than ours may only ask for what is marked for it.
pub fn check_page(ask: &Ask<'_>, facts: &Facts) -> Result<(), Stop> {
    match facts.from {
        CalledFrom::OwnPages if ask.is_from_elsewhere() => Err(ask.on_our_pages("/")),
        CalledFrom::OwnPages | CalledFrom::StudioSites => Ok(()),
    }
}

/// An agent also needs the grant, on top of what its person may do.
pub(crate) fn allow(ask: &Ask<'_>, facts: &Facts, need: &Need) -> Result<(), Stop> {
    check_page(ask, facts)?;
    let actor = ask.actor;
    let granted = match (actor, facts.scope) {
        (Actor::Agent { scopes, .. }, Some(scope)) if scopes.contains(&scope) => Ok(()),
        (Actor::Agent { .. }, Some(_)) => Err(Denied::NotAllowed),
        (Actor::Agent { .. }, None) => Err(Denied::PersonOnly),
        (Actor::Visitor | Actor::Person { .. } | Actor::OnSite { .. } | Actor::Job(_), _) => Ok(()),
    };
    if actor.is_at_desk() && *need == Need::SignedIn && AT_DESK.contains(&facts.name) {
        return Ok(());
    }
    permit(actor, actor.meets(need).and(granted))?;
    if NOT_AT_DESK.contains(&facts.name) {
        ask.check_not_at_desk()?;
    }
    Ok(())
}

/// For a need that shows only once the data is read.
pub(crate) fn require(actor: &Actor, need: &Need) -> Result<(), Stop> {
    permit(actor, actor.meets(need))
}

fn permit(actor: &Actor, verdict: Result<(), Denied>) -> Result<(), Stop> {
    let code = match verdict {
        Ok(()) => return Ok(()),
        // They signed in with two factors before, and one of them there opens the rest for a while.
        Err(Denied::SecondFactor | Denied::FreshSignIn) if actor.is_at_desk() => {
            ProblemCode::NeedsStrongSignIn
        }
        Err(Denied::SignIn) => ProblemCode::NeedsSignIn,
        Err(Denied::FreshSignIn) => ProblemCode::NeedsFreshSignIn,
        Err(Denied::StrongSignIn) => ProblemCode::NeedsStrongSignIn,
        Err(Denied::SecondFactor) => ProblemCode::NeedsSecondFactor,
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
    /// Only `note_flags_shown` and `note_browser` are not: their counts are about right and decide
    /// nothing by themselves. Also `None` for a command that is not remembered.
    key: Option<ReceiptKey>,
}

impl Once {
    fn of(command: &dyn Ready, ask: &Ask<'_>, key: Option<&str>) -> Result<Self, Stop> {
        let key = key
            .filter(|key| (SHORTEST_KEY..=LONGEST_KEY).contains(&key.len()) && key.is_ascii())
            .ok_or(ProblemCode::NeedsIdempotencyKey)?;
        let actor = match ask.actor {
            Actor::Visitor | Actor::Job(_) => None,
            Actor::Person { id, .. } => Some(id.to_string()),
            Actor::Agent { grant, .. } => Some(grant.to_string()),
            // Apart from the person's own, which may hold what no website should read. The same
            // after signing in again, so that nothing is bought twice.
            Actor::OnSite { person, site, .. } => Some(format!("{site}:{person}")),
        };
        let about = command.about();
        Ok(Self {
            command: about.facts.name,
            // Of what was understood, not of the text, so spaces do not make it another request.
            // With a key, because it may hold a password.
            request_hash: ask
                .secrets
                .root
                .mark_text(Purpose::Request, &command.understood()?),
            is_secret: about.is_secret,
            key: actor
                .filter(|_| about.is_remembered)
                .map(|actor| ReceiptKey {
                    actor,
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
pub(crate) fn read<T: DeserializeOwned>(input: Input<'_>) -> Result<T, ProblemCode> {
    let read = match input {
        Input::Json(text) => serde_json::from_str(text).ok(),
        Input::Pairs(text) => serde_urlencoded::from_str(text).ok(),
    };
    read.ok_or(ProblemCode::UnreadableRequest)
}

/// The same, with the fields that are outside the limits of their types. It is still read, so that
/// whoever may not do it hears that first.
fn read_whole<T: DeserializeOwned + Serialize>(input: Input<'_>) -> Result<Whole<T>, ProblemCode> {
    let (input, has_misfits) = typed::read(|| read::<T>(input));
    let input = input?;
    let wrong = if has_misfits {
        typed::misfits(|| serde_json::to_string(&input).ok())
    } else {
        Vec::new()
    };
    Ok(Whole { input, wrong })
}

fn fits(wrong: &[FieldProblem]) -> Result<(), Stop> {
    if wrong.is_empty() {
        return Ok(());
    }
    Err(Refusal {
        fields: wrong.to_vec(),
        ..ProblemCode::WrongFields.into()
    }
    .into())
}

/// A command never stands in an address.
fn read_command<C: Command>(input: Input<'_>) -> Result<Whole<C>, ProblemCode> {
    match input {
        Input::Json(_) => read_whole(input),
        Input::Pairs(_) => Err(ProblemCode::UnreadableRequest),
    }
}

fn json(value: &impl Serialize) -> Result<String, Stop> {
    serde_json::to_string(value).map_err(|_| DbFault::TooLarge.into())
}

pub fn failed(stop: Stop, ask: &Ask<'_>) -> Failed {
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
