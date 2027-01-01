//! Computers at the front desk that stay ready. A manager trusts one once. Then whoever works there
//! comes in with their name and a PIN, and does the work of the desk, and nothing else before they
//! show a second factor.

use jiff::Timestamp;
use openmind_contract::desk_computers::{
    AtDesk, ChangeDeskComputer, Desk, DeskComputerInfo, DeskComputerRegistered, DeskComputers,
    DeskPerson, DeskShown, EndDeskComputer, OpenDeskComputer, RegisterDeskComputer, RemoveDeskPin,
    SetDeskPin, StayAtDesk, UnlockDesk,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::SignedIn;
use openmind_core::access::{Actor, Need, Permission, Scope, Strength};
use openmind_core::desk_computer::{
    COMPUTER_TRIES, DeskPin, TRIES_WITHIN, TURN, TURN_LASTS, desk_roles, wait_after,
};
use openmind_core::id::{AuthSession, DeskComputer, Id, Person, Studio};
use openmind_core::keys::{Purpose, token, token_hash};
use openmind_core::password::PasswordHash;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{Client, Proof, after};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::desk_computers::{ComputerRow, NewComputer, NewTurn, TurnRow};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::{DeskComputerChange, DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, SessionChange, Stop};
use crate::form::{Form, too_many};
use crate::sign_in::{check_browser, may_sign_in, recovery, started, ways_changed};

fn manages(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::TeamEdit, Scope::Studio(studio.clone()))
}

/// For someone who can come in at some desk.
fn works_a_desk() -> Need {
    Need::CanSomewhere(Permission::BookingsEdit)
}

/// The computer that the request comes from, if the studio trusts it.
pub(crate) fn computer_here(
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<ComputerRow>, DbFault> {
    let Some(secret) = ask.desk else {
        return Ok(None);
    };
    let hash = token_hash(secret.reveal());
    repos.desk_computers().computer_of(&hash, ask.now)
}

fn computer(
    id: &Id<DeskComputer>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ComputerRow, Stop> {
    let rows = repos.desk_computers().computers(studio, ask.now)?;
    let row = rows.into_iter().find(|row| row.id == *id);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

fn note(
    computer: &Id<DeskComputer>,
    change: DeskComputerChange,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let computer = computer.clone();
    let event = DomainEvent::DeskComputerChanged { computer, change };
    repos.events().add(&event, ask.actor, ask.now)
}

/// Whoever is at it is there no more, also where they still listen for changes.
/// Whoever stands at a desk with the PIN that someone had until now, except for who changes it.
fn end_old_pin(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let turns = repos.desk_computers();
    for session in turns.end_turns_by_pin(person, ask.session, ask.now)? {
        let person = person.clone();
        let event = DomainEvent::SessionEnded { person, session };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(())
}

fn clear(computer: &Id<DeskComputer>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let ended = repos.desk_computers().end_turns_at(computer, ask.now)?;
    for (person, session) in ended {
        let event = DomainEvent::SessionEnded { person, session };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(())
}

/// Puts someone at the computer, in the place of whoever was there. Gives what their browser keeps.
pub(crate) fn take_over(
    computer: &Id<DeskComputer>,
    (person, proof): (&Id<Person>, Proof),
    strong_until: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(Secret, Id<AuthSession>), DbFault> {
    clear(computer, repos, ask)?;
    let secret = Secret::new(format!("{TURN}{}", token(ask.random()).reveal()));
    let id: Id<AuthSession> = ask.new_id()?;
    let ends_at = after(ask.now, TURN_LASTS);
    let turn = NewTurn {
        id: id.clone(),
        computer: computer.clone(),
        person: person.clone(),
        token_hash: token_hash(secret.reveal()),
        proof,
        full_until: if proof == Proof::DeskPin {
            ask.now
        } else {
            ends_at
        },
        strong_until,
        ends_at,
    };
    repos.desk_computers().add_turn(&turn, ask.now)?;
    Ok((secret, id))
}

/// Whether someone can come in with a PIN at this studio: nobody keeps them out, they work at the
/// desk there, and they have a second factor, as everyone who works here needs.
fn may_stand_there(
    person: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    Ok(may_sign_in(person, repos)?
        && !desk_roles(&repos.people().roles(person)?, studio).is_empty()
        && recovery::has_any(person, repos)?)
}

/// Who is at the computer now, as the app shows it.
pub(crate) fn at_desk(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<AtDesk>, DbFault> {
    // Nobody else is asked about, so that every other browser reads no more than before.
    let Some(session) = ask.session.filter(|_| ask.desk.is_some()) else {
        return Ok(None);
    };
    let turn = repos.desk_computers().turn_named(session, ask.now)?;
    Ok(turn.map(|turn| {
        let full = is_full(&turn, ask.now);
        AtDesk {
            computer: turn.computer_name,
            studio_id: turn.studio,
            lock_minutes: turn.lock_minutes,
            full,
            full_until: (full && turn.by_pin).then_some(turn.full_until),
        }
    }))
}

pub(crate) fn is_full(turn: &TurnRow, now: Timestamp) -> bool {
    !turn.by_pin || turn.full_until > now
}

impl Command for RegisterDeskComputer {
    type Done = DeskComputerRegistered;
    const FACTS: Facts = Facts {
        name: "register_desk_computer",
        path: "/api/v1/auth/desk/computers/register",
        title: "Keep this computer ready for the front desk",
        description: "The studio trusts this browser from now on. Whoever works at the desk comes in there with their name and a PIN. It ends after 90 days without use, after 400 days, or when someone ends it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            name: "Front desk".into(),
            lock_minutes: 15.into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages(&self.studio_id)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<DeskComputerRegistered, Stop> {
        let mut form = Form::default();
        let name = form.words("name", &self.name);
        form.finish()?;
        if !repos.company().has_studio(&self.studio_id)? {
            return Err(ProblemCode::NotFound.into());
        }
        let person = ask.person()?;
        let sessions = repos.sign_in().sessions_of(person, ask.now)?;
        // An app on a phone keeps no cookie, and is nobody's desk.
        let session = sessions
            .into_iter()
            .find(|one| Some(&one.id) == ask.session && one.client == Client::Web)
            .ok_or(ProblemCode::NotFound)?;
        if let Some(before) = computer_here(repos, ask)? {
            end(&before.id, repos, ask)?;
        }
        let secret = token(ask.random());
        let computer = NewComputer {
            id: ask.new_id()?,
            studio: self.studio_id.clone(),
            name,
            secret_hash: token_hash(secret.reveal()),
            lock_minutes: self.lock_minutes.get(),
            added_by: person.clone(),
        };
        repos.desk_computers().add_computer(&computer, ask.now)?;
        note(&computer.id, DeskComputerChange::Added, repos, ask)?;
        // Left as it was, this sign-in would never lock.
        repos.sign_in().end_session(person, &session.id, ask.now)?;
        let strong_until = session.strong_until.unwrap_or(ask.now);
        let who = (person, session.proof);
        let (turn, _) = take_over(&computer.id, who, strong_until, repos, ask)?;
        Ok(DeskComputerRegistered {
            desk_computer_id: computer.id,
            cookies: Some((turn, secret)),
        })
    }

    fn session(done: &DeskComputerRegistered) -> SessionChange {
        match &done.cookies {
            Some((turn, computer)) => SessionChange::StartDesk {
                turn: turn.clone(),
                computer: computer.clone(),
            },
            None => SessionChange::None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDeskComputers {
    pub studio_id: Id<Studio>,
}

impl Query for ListDeskComputers {
    type Answer = DeskComputers;
    const FACTS: Facts = Facts {
        name: "list_desk_computers",
        path: "/api/v1/auth/desk/computers",
        title: "The computers of the front desk",
        description: "The browsers that a studio trusts at its desk, and who is at them now.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<DeskComputers, Stop> {
        let here = computer_here(repos, ask)?.map(|row| row.id);
        let rows = repos.desk_computers().computers(&self.studio_id, ask.now)?;
        let items = rows.into_iter().map(|row| DeskComputerInfo {
            current: here.as_ref() == Some(&row.id),
            desk_computer_id: row.id,
            name: row.name,
            lock_minutes: row.lock_minutes,
            added_at: row.added_at,
            used_at: row.used_at,
            shut: row.shut_at.is_some(),
            at_it: row.at_it,
        });
        Ok(DeskComputers {
            items: items.collect(),
        })
    }
}

impl Command for ChangeDeskComputer {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_desk_computer",
        path: "/api/v1/auth/desk/computers/change",
        title: "Change a computer of the front desk",
        description: "Its name, and how long it waits for a touch before it locks itself.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            desk_computer_id: Id::example(1),
            name: "Front desk".into(),
            lock_minutes: 30.into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(manages(&self.studio_id)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let name = form.words("name", &self.name);
        form.finish()?;
        let id = computer(&self.desk_computer_id, &self.studio_id, repos, ask)?.id;
        let minutes = self.lock_minutes.get();
        repos
            .desk_computers()
            .change_computer(&id, &name, minutes)?;
        note(&id, DeskComputerChange::Changed, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for OpenDeskComputer {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "open_desk_computer",
        path: "/api/v1/auth/desk/computers/open",
        title: "Open a computer of the front desk again",
        description: "For one that was shut after too many wrong PINs. Find out first who tried them.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            desk_computer_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(manages(&self.studio_id)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = computer(&self.desk_computer_id, &self.studio_id, repos, ask)?;
        if row.shut_at.is_some() {
            repos.desk_computers().open(&row.id)?;
            note(&row.id, DeskComputerChange::Opened, repos, ask)?;
        }
        Ok(Done {})
    }
}

fn end(id: &Id<DeskComputer>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    clear(id, repos, ask)?;
    repos.desk_computers().end_computer(id, ask.now)?;
    note(id, DeskComputerChange::Ended, repos, ask)
}

impl Command for EndDeskComputer {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_desk_computer",
        path: "/api/v1/auth/desk/computers/end",
        title: "Trust a computer no more",
        description: "For one that was stolen, sold or is no longer at the desk. It works from anywhere and at once: whoever is at it is signed out, and it takes no PIN any more.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            desk_computer_id: Id::example(1),
        }
    }

    /// Not a new sign-in: a computer that was stolen has to be out as fast as it can.
    fn needs(&self) -> Need {
        manages(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = computer(&self.desk_computer_id, &self.studio_id, repos, ask)?;
        end(&row.id, repos, ask)?;
        Ok(Done {})
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetDesk {}

impl Query for GetDesk {
    type Answer = Desk;
    const FACTS: Facts = Facts {
        name: "get_desk",
        path: "/api/v1/auth/desk",
        title: "Who can come in at this computer",
        description: "On a computer that the studio trusts at its desk, the first names of who can come in there with a PIN. In any other browser, nothing.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Desk, Stop> {
        let Some(computer) = computer_here(repos, ask)? else {
            return Ok(Desk { computer: None });
        };
        let mut names = Vec::new();
        for person in repos.desk_computers().with_pin()? {
            if may_stand_there(&person, &computer.studio, repos)?
                && let Some(name) = repos.people().name(&person)?
                && !(name.given.is_empty() && name.family.is_empty())
            {
                names.push((person, name));
            }
        }
        names.sort_by(|(_, a), (_, b)| (&a.given, &a.family).cmp(&(&b.given, &b.family)));
        let people = names.iter().map(|(person, name)| DeskPerson {
            person_id: person.clone(),
            name: told_apart(name, &names),
        });
        let people = people.collect();
        Ok(Desk {
            computer: Some(DeskShown {
                name: computer.name,
                shut: computer.shut_at.is_some(),
                people,
            }),
        })
    }
}

/// The first name, with as much of the family name as tells them from the others.
pub(crate) fn told_apart(name: &PersonName, all: &[(Id<Person>, PersonName)]) -> String {
    let letter = |one: &PersonName| one.family.chars().next();
    let same: Vec<_> = all
        .iter()
        .filter(|(_, one)| one.given == name.given)
        .collect();
    let alike = same.iter().filter(|(_, one)| letter(one) == letter(name));
    match letter(name) {
        None => name.given.clone(),
        Some(_) if name.given.is_empty() => name.family.clone(),
        Some(_) if same.len() < 2 => name.given.clone(),
        Some(letter) if alike.count() < 2 => format!("{} {letter}.", name.given),
        Some(_) => format!("{} {}", name.given, name.family),
    }
}

/// With the root key in it, so that a copy of the database alone does not tell six digits.
fn mark(person: &Id<Person>, pin: &DeskPin, ask: &Ask<'_>) -> Secret {
    let text = format!("{person}:{}", pin.secret().reveal());
    Secret::new(ask.secrets.root.mark_text(Purpose::DeskPin, &text))
}

/// A wrong PIN counts for the computer, and for the person if they have one.
fn count_wrong(
    computer: &ComputerRow,
    person: Option<(&Id<Person>, u32)>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let desks = repos.desk_computers();
    if let Some((person, before)) = person {
        let wrong = before.saturating_add(1);
        let waits_until = wait_after(wrong).map(|wait| after(ask.now, wait));
        desks.note_tries(person, wrong, waits_until)?;
    }
    let (since, before) = computer.wrong;
    let (since, wrong) = if before == 0 || after(since, TRIES_WITHIN) <= ask.now {
        (ask.now, 1)
    } else {
        (since, before.saturating_add(1))
    };
    desks.count_wrong(&computer.id, since, wrong)?;
    if wrong >= COMPUTER_TRIES {
        desks.shut(&computer.id, ask.now)?;
        note(&computer.id, DeskComputerChange::Shut, repos, ask)?;
    }
    Ok(())
}

impl Command for UnlockDesk {
    type Done = SignedIn;
    const FACTS: Facts = Facts {
        name: "unlock_desk",
        path: "/api/v1/auth/desk/unlock",
        title: "Come in at the front desk",
        description: "On a computer that the studio trusts, someone who works at its desk comes in with their PIN, in the place of whoever was there. That opens the work at the desk. Everything else their role allows opens for 10 minutes with a second factor.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    /// It works only from a computer that was registered.
    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            pin: "204918".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedIn, Stop> {
        let computer = computer_here(repos, ask)?.ok_or(ProblemCode::NotFound)?;
        if computer.shut_at.is_some() {
            return Err(ProblemCode::NotAllowed.into());
        }
        let mut form = Form::default();
        let pin = form.take("pin", &self.pin);
        form.finish()?;
        let (person, pin) = (&self.person_id, pin?);
        let row = repos.desk_computers().pin(person)?;
        let Some(row) = row else {
            count_wrong(&computer, None, repos, ask)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
        };
        if let Some(until) = row.waits_until.filter(|until| *until > ask.now) {
            return Err(too_many(until.duration_since(ask.now)));
        }
        let is_right = row.hash.fits(&mark(person, &pin, ask));
        if !is_right || !may_stand_there(person, &computer.studio, repos)? {
            count_wrong(&computer, Some((person, row.wrong)), repos, ask)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
        }
        check_browser(person, repos, ask)?;
        repos.desk_computers().note_tries(person, 0, None)?;
        let proof = Proof::DeskPin;
        let (turn, session) = take_over(&computer.id, (person, proof), ask.now, repos, ask)?;
        let event = DomainEvent::SignedIn {
            person: person.clone(),
            session,
            proof,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(SignedIn {
            person_id: person.clone(),
            needs_name: false,
            token: None,
            cookie: Some(turn),
        })
    }

    fn session(done: &SignedIn) -> SessionChange {
        started(done)
    }
}

impl Command for StayAtDesk {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "stay_at_desk",
        path: "/api/v1/auth/desk/stay",
        title: "Someone is still at the desk",
        description: "Sent once a minute while someone touches a computer of the desk, so that it does not lock itself. Anywhere else it does nothing.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const IS_REMEMBERED: bool = false;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        if let Some(session) = ask.session {
            repos.desk_computers().touched(session, ask.now)?;
        }
        Ok(Done {})
    }
}

impl Command for SetDeskPin {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_desk_pin",
        path: "/api/v1/auth/desk/pin/set",
        title: "Set my PIN for the front desk",
        description: "Six digits with which the person who asks comes in at a computer that the studio trusts at its desk. Nowhere else is it of any use.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            pin: "204918".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(works_a_desk()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let pin = form.take("pin", &self.pin);
        form.finish()?;
        let pin = pin?;
        if pin.is_easy() {
            return Err(Refusal::fields(&[("pin", FieldCode::WellKnown)]).into());
        }
        let person = ask.person()?;
        let hash = PasswordHash::make(&mark(person, &pin, ask), ask.random())
            .map_err(|_| ProblemCode::Unavailable)?;
        repos.desk_computers().set_pin(person, &hash, ask.now)?;
        end_old_pin(person, repos, ask)?;
        ways_changed(repos, ask, person, Notice::DeskPinSet)?;
        Ok(Done {})
    }
}

impl Command for RemoveDeskPin {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_desk_pin",
        path: "/api/v1/auth/desk/pin/remove",
        title: "Remove my PIN for the front desk",
        description: "The person who asks no longer comes in with a PIN at any desk.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        repos.desk_computers().remove_pin(person)?;
        end_old_pin(person, repos, ask)?;
        Ok(Done {})
    }
}

/// Someone who came in with a PIN, with the work at that desk and no more. Nobody, if they may not
/// come in like that any more.
pub(crate) fn with_pin_only(
    person: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<Actor, DbFault> {
    let all = repos.people().roles(person)?;
    let roles = desk_roles(&all, studio);
    if roles.is_empty() || !recovery::has_any(person, repos)? {
        return Ok(Actor::Visitor);
    }
    Ok(Actor::Person {
        id: person.clone(),
        roles,
        held_back: all,
        strength: Strength::Usual,
    })
}
