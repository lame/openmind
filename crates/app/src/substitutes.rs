//! Finding someone else to give a class. Everyone who can and is free is asked, and the first yes
//! counts. Until then whoever was planned stays in the schedule, so nobody takes a class for safe
//! that is not.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{HeldRole, Need, Permission, Role, Scope};
use openmind_core::id::{Id, Person, Studio, Substitution};
use openmind_core::schedule::{SessionState, Slot};
use openmind_core::sign_in::after;
use openmind_core::substitute::{SubstitutePolicy, SubstituteState};
use openmind_ports::effects::SubstituteNews;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::schedule::{SessionRow, Staging};
use openmind_ports::repos::substitutes::{SubstitutionRow, Teachers};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, Stop};
use crate::booking::works_the_desk;
use crate::plan::{check_free_for_class, edits};
use crate::sessions::give_to;
use crate::telling::substitutes::tell;

pub mod asking;
pub mod lists;
pub mod rules;

const AT_ONCE: u32 = 50;
const HOUR: SignedDuration = SignedDuration::from_hours(1);
const MOMENT: SignedDuration = SignedDuration::from_secs(1);

/// Runs the schedule or the desk there, so all of its classes are their business.
fn runs_it(studio: &Id<Studio>, ask: &Ask<'_>) -> bool {
    let need = Need::AnyOf(vec![works_the_desk(studio), edits(studio)]);
    ask.actor.meets(&need).is_ok()
}

/// A class that everyone can see, and that has yet to begin. What someone booked for themselves is
/// with the person they chose.
fn is_to_come(session: &SessionRow, now: Timestamp) -> bool {
    session.state == SessionState::Open && session.private.is_none() && now < session.slot.starts_at
}

fn policy(studio: &Id<Studio>, repos: &dyn Repos) -> Result<SubstitutePolicy, Stop> {
    let rules = repos.places().rules(studio)?;
    Ok(rules.ok_or(ProblemCode::NotFound)?.substitutes)
}

/// Who can give it at all: those someone wrote down for the service, or else every instructor. Only
/// those who still work in the studio.
fn can_give(session: &SessionRow, repos: &dyn Repos) -> Result<Vec<Id<Person>>, Stop> {
    let staff = repos.schedule().staff_of(&session.studio)?.into_iter();
    let mut staff: Vec<_> = staff.map(|one| one.person).collect();
    let mut written = teachers(repos)?;
    let teachers = match written.remove(&session.service) {
        Some(teachers) => teachers.into_iter().collect(),
        None => instructors(&session.studio, repos)?,
    };
    staff.retain(|one| teachers.contains(one) && session.staging.instructor.as_ref() != Some(one));
    Ok(staff)
}

/// Who can give what, without those who work here no more. If nobody is left on a list, it is as if
/// there were none.
pub(crate) fn teachers(repos: &dyn Repos) -> Result<Teachers, Stop> {
    let grants = repos.team().grants()?.into_iter();
    let staff: BTreeSet<_> = grants.map(|grant| grant.person).collect();
    let mut listed = repos.substitutes().teachers()?;
    listed.retain(|_, people| {
        people.retain(|one| staff.contains(one));
        !people.is_empty()
    });
    Ok(listed)
}

/// Those with that role in the studio, and those whom the company describes as such.
fn instructors(studio: &Id<Studio>, repos: &dyn Repos) -> Result<BTreeSet<Id<Person>>, Stop> {
    let at = Scope::Studio(studio.clone());
    let grants = repos.team().grants()?.into_iter();
    let role = HeldRole::Named(Role::Instructor);
    let held = grants.filter(|grant| grant.held.role == role && grant.held.at.covers(&at));
    let profiles = repos.schedule().profiles()?.into_iter();
    let described = profiles.map(|profile| profile.person);
    Ok(held.map(|grant| grant.person).chain(described).collect())
}

/// The class, if this person gave it.
fn given_to(session: &SessionRow, person: &Id<Person>) -> SessionRow {
    let staging = Staging {
        instructor: Some(person.clone()),
        ..session.staging.clone()
    };
    SessionRow {
        staging,
        ..session.clone()
    }
}

/// Those who can say yes now: they can give it, are not taken then, and did not say no.
pub(crate) fn free(
    row: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<Id<Person>>, Stop> {
    let noes = repos.substitutes().noes(&row.id)?;
    let mut free = Vec::new();
    for person in can_give(session, repos)? {
        if noes.contains(&person) || row.instructor.as_ref() == Some(&person) {
            continue;
        }
        match check_free_for_class(&given_to(session, &person), Some(session), repos, now) {
            Ok(()) => free.push(person),
            Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => {}
            Err(Stop::Db(fault)) => return Err(fault.into()),
        }
    }
    Ok(free)
}

/// Whoever may put someone else in front of a class there.
pub(crate) fn managers(
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<BTreeSet<Id<Person>>, Stop> {
    let at = Scope::Studio(studio.clone());
    let grants = repos.team().grants()?.into_iter();
    let may = grants.filter(|grant| grant.held.gives(Permission::ScheduleEdit, &at));
    Ok(may.map(|grant| grant.person).collect())
}

/// Keeps what changed. Its version goes up, so an answer to what was before is noticed.
fn moved(row: SubstitutionRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SubstitutionRow, Stop> {
    let row = SubstitutionRow {
        version: row.version.saturating_add(1),
        ..row
    };
    repos.substitutes().keep_substitution(&row)?;
    note(&row, repos, ask)?;
    Ok(row)
}

fn note(row: &SubstitutionRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::SubstituteMoved {
        substitution: row.id.clone(),
        to: row.state,
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

/// Asks everyone who is free, but for whoever asks and so knows. If nobody is, managers need not wait
/// to hear of it.
fn ask_around(
    row: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<u32, Stop> {
    let mut free = free(row, session, repos, ask.now)?;
    free.retain(|person| ask.person().ok() != Some(person));
    for person in &free {
        tell(person, (row, SubstituteNews::Asked), session, repos, ask)?;
    }
    warn_in_time(row, free.is_empty(), repos, ask)?;
    Ok(u32::try_from(free.len()).unwrap_or(u32::MAX))
}

fn warn_in_time(
    row: &SubstitutionRow,
    is_hopeless: bool,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if row.warned_at.is_some() {
        return Ok(());
    }
    let warn_at = if is_hopeless { ask.now } else { row.warn_at };
    let row = SubstitutionRow {
        warn_at,
        ..row.clone()
    };
    repos.substitutes().keep_substitution(&row)?;
    Ok(repos.jobs().wake(JobName::SeekSubstitutes, warn_at)?)
}

/// Whoever said yes, or was accepted, is not needed after all.
fn let_go_of_taker(
    was: &SubstitutionRow,
    now: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    match &was.taken_by {
        Some(taker) if now.taken_by.as_ref() != Some(taker) => {
            tell(taker, (now, SubstituteNews::NotNeeded), session, repos, ask)
        }
        Some(_) | None => Ok(()),
    }
}

/// Someone has it. Whoever asked hears of it, and so do managers who were worried.
fn found(
    row: &SubstitutionRow,
    taker: &Id<Person>,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SubstitutionRow, Stop> {
    let now = SubstitutionRow {
        taken_by: Some(taker.clone()),
        state: SubstituteState::Found,
        settled_at: Some(ask.now),
        note: String::new(),
        ..row.clone()
    };
    let now = moved(now, repos, ask)?;
    let_go_of_taker(row, &now, session, repos, ask)?;
    tell(taker, (&now, SubstituteNews::Yours), session, repos, ask)?;
    let mut hear: BTreeSet<_> = now.instructor.iter().cloned().collect();
    hear.insert(now.asked_by.clone());
    if now.warned_at.is_some() {
        hear.extend(managers(&session.studio, repos)?);
    }
    for person in hear {
        if person != *taker && ask.person().ok() != Some(&person) {
            tell(&person, (&now, SubstituteNews::Found), session, repos, ask)?;
        }
    }
    Ok(now)
}

/// Puts them in front of the class. The clients hear of it like of any other change.
fn hand_over(
    row: &SubstitutionRow,
    taker: &Id<Person>,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    // First this, so that the change of the class finds nothing left to settle.
    found(row, taker, session, repos, ask)?;
    give_to(session, taker, repos, ask)
}

fn over(
    row: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let now = SubstitutionRow {
        taken_by: None,
        state: SubstituteState::Over,
        settled_at: Some(ask.now),
        note: String::new(),
        ..row.clone()
    };
    let now = moved(now, repos, ask)?;
    let_go_of_taker(row, &now, session, repos, ask)
}

/// Looks on, without whoever had said yes. Managers may have heard that someone had, so they hear once
/// more if nobody else says yes in time.
fn reopen(
    row: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let now = SubstitutionRow {
        taken_by: None,
        state: SubstituteState::Open,
        warned_at: None,
        ..row.clone()
    };
    let now = moved(now, repos, ask)?;
    ask_around(&now, session, repos, ask)?;
    Ok(())
}

/// A class changed in another way: it was cancelled, moved, or given to someone by hand.
pub(crate) fn follow(
    was: &Slot,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(row) = repos.substitutes().live_substitution(&session.id)? else {
        return Ok(());
    };
    if !is_to_come(session, ask.now) {
        return over(&row, session, repos, ask);
    }
    let instructor = session.staging.instructor.as_ref();
    if let Some(other) = instructor.filter(|one| row.instructor.as_ref() != Some(one)) {
        found(&row, other, session, repos, ask)?;
        return Ok(());
    }
    if session.slot == *was {
        return Ok(());
    }
    // Whoever could not then may be free now, and the other way round.
    repos.substitutes().forget_noes(&row.id)?;
    let rules = policy(&session.studio, repos)?;
    let row = SubstitutionRow {
        starts_at: session.slot.starts_at,
        warn_at: rules.warn_at(ask.now, session.slot.starts_at),
        ..row
    };
    reopen(&row, session, repos, ask)?;
    let now = repos.substitutes().substitution(&row.id)?;
    let now = now.ok_or(ProblemCode::NotFound)?;
    // Whoever had said yes and is free at the new time too is asked for it like all the others.
    let free = free(&now, session, repos, ask.now)?;
    match &row.taken_by {
        Some(taker) if !free.contains(taker) => let_go_of_taker(&row, &now, session, repos, ask),
        Some(_) | None => Ok(()),
    }
}

/// The job: tells managers when time runs short, and ends what is too late. When to come back.
pub(crate) fn seek(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, Stop> {
    for row in repos.substitutes().due_substitutions(ask.now, AT_ONCE)? {
        let session = repos.schedule().session(&row.session)?;
        let session = session.ok_or(ProblemCode::NotFound)?;
        if !is_to_come(&session, ask.now) {
            over(&row, &session, repos, ask)?;
            continue;
        }
        let row = SubstitutionRow {
            warned_at: Some(ask.now),
            ..row
        };
        repos.substitutes().keep_substitution(&row)?;
        for person in managers(&session.studio, repos)? {
            let news = (&row, SubstituteNews::NobodyYet);
            tell(&person, news, &session, repos, ask)?;
        }
    }
    let later = after(ask.now, HOUR);
    let next = repos.substitutes().next_substitution()?;
    Ok(next.map_or(later, |next| next.clamp(after(ask.now, MOMENT), later)))
}

/// One of this studio that is not settled, with its class.
fn live(
    id: &Id<Substitution>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(SubstitutionRow, SessionRow), Stop> {
    let row = repos.substitutes().substitution(id)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    let session = repos.schedule().session(&row.session)?;
    let session = session.filter(|session| session.studio == *studio);
    let session = session.ok_or(ProblemCode::NotFound)?;
    if row.state == SubstituteState::Found {
        return Err(ProblemCode::SomeoneSaidYes.into());
    }
    if !row.state.is_live() || !is_to_come(&session, now) {
        return Err(ProblemCode::NotOpen.into());
    }
    Ok((row, session))
}
