//! Signing in: what every way has in common. Each way has a module of its own.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{SignInAnswer, SignedIn, Token};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::connection::Connection;
use openmind_core::contact::Email;
use openmind_core::desk_computer::TURN;
use openmind_core::id::{AuthSession, Challenge, ContactPoint, Id, Person};
use openmind_core::keys::{Purpose, token, token_hash};
use openmind_core::role::RoleAt;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{
    CODE_LASTS, CODES_WITHIN, Client, Factors, Proof, SEEN_EVERY, SESSION_LASTS, STRONG_LASTS,
    TRIES, Used, Works, after, counting, strength,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect, Notice};
use openmind_ports::repos::people::{NewEmail, NewPerson, PersonName, SignsIn};
use openmind_ports::repos::sign_in::{
    ChallengeData, ChallengeKind, ChallengeRow, NewChallenge, NewSession, SessionRow,
};
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};

use crate::action::{Ask, AtBox, Page, SessionChange, Stop};
use crate::agents;
use crate::desk_computers::{computer_here, is_full, take_over, with_pin_only};
use crate::older_browsers::check_works_here;

pub mod addresses;
pub mod authenticator;
pub(crate) mod email;
pub mod on_site;
pub mod openid;
mod outside;
mod passkey;
mod password;
mod providers;
pub(crate) mod recovery;
pub mod second_step;
mod set_up;

pub(crate) use outside::identify;
pub use passkey::ListPasskeys;
pub use providers::{ListSignInProviders, offered};
pub use set_up::{EXAMPLE_SET_UP_CODE, SHORTEST_SET_UP_CODE};

/// After that, news of a changed password is old.
const NOTICE_HELPS: SignedDuration = SignedDuration::from_hours(48);

pub(crate) fn add_person(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    name: PersonName,
    email: &Email,
    verified_at: Option<Timestamp>,
) -> Result<Id<Person>, Stop> {
    // A second account would only be in the way of the one that this address was written down for.
    if repos.people().waits_for_studio(email)? {
        return Err(ProblemCode::SignInBlocked.into());
    }
    let id: Id<Person> = ask.new_id()?;
    let person = NewPerson {
        id: id.clone(),
        name,
        locale: None,
    };
    repos.people().add(&person, ask.now)?;
    let contact: Id<ContactPoint> = ask.new_id()?;
    repos.people().add_email(&NewEmail {
        id: contact,
        person: id.clone(),
        email: email.clone(),
        signs_in: SignsIn::Yes,
        verified_at,
    })?;
    let event = DomainEvent::PersonJoined { person: id.clone() };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(id)
}

/// Whether someone still comes here, and nobody keeps them out.
pub(crate) fn may_sign_in(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(repos.people().is_active(person)? && repos.accounts().block(person)?.is_none())
}

/// What whoever asks may build on. A command that searches for a while takes it before and after.
pub(crate) struct Standing {
    may_sign_in: bool,
    is_signed_in: bool,
    roles: Vec<RoleAt>,
}

impl Standing {
    pub fn now(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self, DbFault> {
        let (Actor::Person { id, .. }
        | Actor::Agent { person: id, .. }
        | Actor::OnSite { person: id, .. }) = ask.actor
        else {
            return Ok(Self {
                may_sign_in: false,
                is_signed_in: false,
                roles: Vec::new(),
            });
        };
        let open = repos.sign_in().sessions_of(id, ask.now)?;
        Ok(Self {
            may_sign_in: may_sign_in(id, repos)?,
            is_signed_in: open.iter().any(|one| Some(&one.id) == ask.session),
            roles: repos.people().roles(id)?,
        })
    }

    /// Refused if they were signed out, kept out or lost a role since.
    pub fn check_same(&self, now: &Self) -> Result<(), Stop> {
        if self.is_signed_in && !now.is_signed_in {
            return Err(ProblemCode::NeedsSignIn.into());
        }
        let is_kept_out = self.may_sign_in && !now.may_sign_in;
        if is_kept_out || self.roles.iter().any(|role| !now.roles.contains(role)) {
            return Err(ProblemCode::NotAllowed.into());
        }
        Ok(())
    }
}

/// Whoever works here has to come with a browser whose connection withstands quantum computers.
pub(crate) fn check_browser(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let works_here = !repos.people().roles(person)?.is_empty();
    check_works_here(works_here, ask)
}

fn start_session(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    person: Id<Person>,
    (client, proof): (Client, Proof),
    strong_for: SignedDuration,
) -> Result<SignedIn, Stop> {
    // Said only after a right proof, so no stranger learns it.
    if !may_sign_in(&person, repos)? {
        return Err(Stop::RefusedAndNoted(ProblemCode::SignInBlocked.into()));
    }
    check_browser(&person, repos, ask)?;
    let strong_until = after(ask.now, strong_for);
    // At the desk anyone may walk up later, so there a sign-in locks itself like any other.
    let desk = match client {
        Client::Web => computer_here(repos, ask)?,
        Client::Ios | Client::Android => None,
    };
    let (secret, session) = match desk {
        Some(desk) => take_over(&desk.id, (&person, proof), strong_until, repos, ask)?,
        None => keep_session(&person, (client, proof), strong_until, repos, ask)?,
    };
    let event = DomainEvent::SignedIn {
        person: person.clone(),
        session,
        proof,
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    let name = repos.people().name(&person)?;
    let (token, cookie) = match client {
        Client::Web => (None, Some(secret)),
        Client::Ios | Client::Android => (Some(Token(secret)), None),
    };
    Ok(SignedIn {
        person_id: person,
        needs_name: name.is_none_or(|name| name.given.is_empty()),
        token,
        cookie,
    })
}

fn keep_session(
    person: &Id<Person>,
    (client, proof): (Client, Proof),
    strong_until: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(Secret, Id<AuthSession>), DbFault> {
    let secret = token(ask.random());
    let session: Id<AuthSession> = ask.new_id()?;
    repos.sign_in().add_session(
        &NewSession {
            id: session.clone(),
            person: person.clone(),
            token_hash: token_hash(secret.reveal()),
            client,
            proof,
            strong_until: Some(strong_until),
            expires_at: after(ask.now, SESSION_LASTS),
        },
        ask.now,
    )?;
    Ok((secret, session))
}

/// For a way that needs no address to begin with.
pub(crate) fn begin_challenge(
    kind: ChallengeKind,
    data: ChallengeData,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Challenge>, DbFault> {
    let since = ask.now.saturating_sub(CODES_WITHIN);
    let since = since.unwrap_or(Timestamp::MIN);
    repos.sign_in().forget_challenges(since)?;
    let id: Id<Challenge> = ask.new_id()?;
    repos.sign_in().add_challenge(&NewChallenge {
        id: id.clone(),
        kind,
        subject_hash: String::new(),
        from_hash: None,
        data: ChallengeData {
            session: ask.session.cloned(),
            ..data
        },
        tries_left: TRIES,
        expires_at: after(ask.now, CODE_LASTS),
    })?;
    Ok(id)
}

pub(crate) fn open_challenge(
    kind: ChallengeKind,
    id: &Id<Challenge>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ChallengeRow, Stop> {
    let found = repos.sign_in().challenge(kind, id)?.filter(|row| {
        row.facts.used == Used::No && row.facts.tries_left > 0 && row.facts.expires_at > ask.now
    });
    Ok(found.ok_or(ProblemCode::CodeOver)?)
}

/// Goes on after a right first step. Someone with a second factor has to show that too.
fn first_step_done(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    person: Id<Person>,
    (client, proof): (Client, Proof),
) -> Result<SignInAnswer, Stop> {
    check_browser(&person, repos, ask)?;
    if second_step::ways(repos, &person)?.is_empty() {
        start_session(repos, ask, person, (client, proof), STRONG_LASTS).map(SignInAnswer::SignedIn)
    } else {
        second_step::begin(repos, ask, person, None).map(SignInAnswer::SecondStep)
    }
}

/// Ends all sign-ins of the person but the one that asks, also where they still listen for changes, and on
/// the studio's websites.
pub(crate) fn end_all(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    repos
        .site_sessions()
        .end_site_sessions_of(person, ask.now)?;
    let ended = repos
        .sign_in()
        .end_other_sessions(person, ask.session, ask.now)?;
    for session in ended {
        let person = person.clone();
        let event = DomainEvent::SessionEnded { person, session };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(())
}

/// Writes down that the ways to sign in changed, and tells the person by email.
pub(crate) fn ways_changed(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    person: &Id<Person>,
    notice: Notice,
) -> Result<(), Stop> {
    let event = DomainEvent::SignInWaysChanged {
        person: person.clone(),
        notice: notice.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(tell(person, notice, repos, ask)?)
}

/// Tells a person something by email.
pub fn tell(
    person: &Id<Person>,
    notice: Notice,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = Effect::SendNotice {
        person: person.clone(),
        notice,
    };
    send(effect, person, repos, ask)
}

/// Tells the address that someone had until now that staff changed how they are reached.
pub(crate) fn tell_at(
    address: &Email,
    (person, notice): (&Id<Person>, Notice),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let plain = Secret::new(address.as_str().to_owned());
    let (root, about) = (&ask.secrets.root, person.as_str());
    let sealed = root.seal(Purpose::OldAddress, about, &plain, ask.random());
    let mailbox = repos.people().mailbox(person)?;
    let language = mailbox.and_then(|mailbox| mailbox.language);
    let effect = Effect::SendLastNotice {
        language: language.map(|language| language.as_str().to_owned()),
        person: person.clone(),
        address: sealed.map_err(|_| DbFault::TooLarge)?,
        notice,
    };
    Ok(send(effect, person, repos, ask)?)
}

fn send(
    effect: Effect,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let id = ask.new_id()?;
    let effect = NewEffect {
        once_key: format!("notice:{id}"),
        lane: format!("person:{person}"),
        effect,
        merchant: None,
        run_after: ask.now,
        give_up_at: after(ask.now, NOTICE_HELPS),
        id,
    };
    repos.effects().add(&effect, ask.now)
}

fn started_by(answer: &SignInAnswer) -> SessionChange {
    match answer {
        SignInAnswer::SignedIn(done) => started(done),
        SignInAnswer::SecondStep(_) => SessionChange::None,
    }
}

pub(crate) fn started(done: &SignedIn) -> SessionChange {
    let cookie = done.cookie.clone();
    cookie.map_or(SessionChange::None, SessionChange::Start)
}

/// Who a request comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub actor: Actor,
    pub session: Option<Id<AuthSession>>,
    pub page: Option<Page>,
    pub at_box: Option<AtBox>,
    pub connection: Connection,
    pub network: Option<String>,
    /// What a browser keeps that a studio trusts at its desk. Only some actions look whether it is good.
    pub desk: Option<Secret>,
}

impl Caller {
    pub const VISITOR: Self = Self {
        actor: Actor::Visitor,
        session: None,
        page: None,
        at_box: None,
        connection: Connection::Unknown,
        network: None,
        desk: None,
    };
    /// Another service, at an address that turns a flag on or off.
    pub const TRIGGER: Self = Self {
        actor: Actor::Job(OwnWork::PullFlagTriggers),
        session: None,
        page: None,
        at_box: None,
        connection: Connection::Unknown,
        network: None,
        desk: None,
    };
    /// An email service, with news of the emails it took.
    pub const MAIL: Self = Self {
        actor: Actor::Job(OwnWork::HearOfMail),
        session: None,
        page: None,
        at_box: None,
        connection: Connection::Unknown,
        network: None,
        desk: None,
    };
    /// Our own timed work.
    pub const JOB: Self = Self {
        actor: Actor::Job(OwnWork::TimedJobs),
        session: None,
        page: None,
        at_box: None,
        connection: Connection::Unknown,
        network: None,
        desk: None,
    };
}

/// Whose token it is, with the roles they have now. A visitor if it is no longer good for
/// anything.
pub fn caller(
    store: &dyn Store,
    token: Option<&str>,
    (now, origin): (Timestamp, &str),
) -> Result<Caller, DbFault> {
    match token {
        None => Ok(Caller::VISITOR),
        Some(token) if agents::is_ours(token) => agents::caller(store, token, (now, origin)),
        Some(token) if token.starts_with(TURN) => at_desk(store, token, now),
        Some(token) => person_of(store, token, now),
    }
}

/// Whoever is at a computer of the desk. Asking does not keep it open: only a touch does.
fn at_desk(store: &dyn Store, token: &str, now: Timestamp) -> Result<Caller, DbFault> {
    let hash = token_hash(token);
    let mut found = Caller::VISITOR;
    store.look(&mut |repos| {
        let Some(turn) = repos.desk_computers().turn(&hash, now)? else {
            return Ok(());
        };
        let actor = if is_full(&turn, now) {
            person(&turn.session, repos, now)?
        } else {
            with_pin_only(&turn.session.person, &turn.studio, repos)?
        };
        if actor != Actor::Visitor {
            found = Caller {
                actor,
                session: Some(turn.session.id),
                ..Caller::VISITOR
            };
        }
        Ok(())
    })?;
    Ok(found)
}

/// Someone with this sign-in, with the roles that count in it now.
fn person(session: &SessionRow, repos: &dyn Repos, now: Timestamp) -> Result<Actor, DbFault> {
    let roles = repos.people().roles(&session.person)?;
    let works = if roles.is_empty() {
        Works::No
    } else {
        Works::Here
    };
    let two = works == Works::Here
        && session.proof.factors() == Factors::Two
        && recovery::has_any(&session.person, repos)?;
    let shown = if two { Factors::Two } else { Factors::One };
    let (roles, held_back) = counting(roles, shown);
    Ok(Actor::Person {
        id: session.person.clone(),
        strength: strength(works, session.proof, session.strong_until, now),
        roles,
        held_back,
    })
}

fn person_of(store: &dyn Store, token: &str, now: Timestamp) -> Result<Caller, DbFault> {
    let hash = token_hash(token);
    let mut found = None;
    store.look(&mut |repos| {
        found = match repos.sign_in().session(&hash, now)? {
            None => None,
            Some(session) => {
                let actor = person(&session, repos, now)?;
                Some((session, actor))
            }
        };
        Ok(())
    })?;
    let Some((session, actor)) = found else {
        return Ok(Caller::VISITOR);
    };
    if after(session.last_seen_at, SEEN_EVERY) <= now {
        store.change(&mut |repos| {
            let expires_at = after(now, SESSION_LASTS);
            repos.sign_in().seen(&session.id, now, expires_at)?;
            Ok(Ending::Keep)
        })?;
    }
    Ok(Caller {
        actor,
        session: Some(session.id),
        ..Caller::VISITOR
    })
}
