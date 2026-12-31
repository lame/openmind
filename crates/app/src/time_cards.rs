//! Time cards: what people did outside of classes and the front desk, and how long it took.

use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_contract::time_card::WeekInfo;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::schedule::SessionState;
use openmind_core::time_card::{Week, WeekState, WeekStep, stepped};
use openmind_ports::database::DbFault;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::time_cards::{WeekKey, WeekRow};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, Stop};
use crate::board::works_in;
use crate::places::kept;

pub mod answers;
pub mod lines;
pub mod pay;
pub mod show;

const LONGEST_NOTE: usize = 500;

/// Who answers the time cards of others in this studio.
fn leads(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::TeamEdit, Scope::Studio(studio.clone()))
}

pub(crate) fn sees_all(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::TeamView, Scope::Studio(studio.clone()))
}

/// Who may ask for a card at all. Whose it is counts too, which [`check_card`] looks at.
pub(crate) fn some_card(studio: &Id<Studio>, more: Need) -> Need {
    Need::AnyOf(vec![works_in(studio), more])
}

/// Everyone who works here has their own card. That of someone else needs `more`. Whoever has left has
/// no card of their own any more.
pub(crate) fn check_card(
    studio: &Id<Studio>,
    person: &Id<Person>,
    more: &Need,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let is_own = ask.person()? == person;
    let own = is_own && ask.actor.meets(&works_in(studio)).is_ok();
    let may = own || ask.actor.meets(more).is_ok();
    Ok(may.then_some(()).ok_or(ProblemCode::NotAllowed)?)
}

/// The week as it is kept, or a new one.
fn week(key: WeekKey, repos: &dyn Repos) -> Result<WeekRow, DbFault> {
    let found = repos.time_cards().week(&key)?;
    Ok(found.unwrap_or_else(|| unwritten(key)))
}

fn unwritten(key: WeekKey) -> WeekRow {
    WeekRow {
        key,
        state: WeekState::Open,
        reason: None,
        returned_because: None,
        sent_at: None,
        decided_by: None,
        decided_at: None,
        version: 0,
    }
}

/// Brings a week to its next state and keeps it. The rest of the row says what goes with that state.
fn step(row: WeekRow, step: WeekStep, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let state = stepped(row.state, step).ok_or(ProblemCode::WrongMoment)?;
    let row = WeekRow { state, ..row };
    kept(repos.time_cards().set_week(&row)?)?;
    let event = DomainEvent::TimeCardChanged {
        person: row.key.person,
        studio: row.key.studio,
        monday: row.key.monday,
        state,
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

fn week_info(row: WeekRow, repos: &dyn Repos) -> Result<WeekInfo, DbFault> {
    let by = row.decided_by.as_ref();
    let by = by.map(|by| repos.change_sets().name_of(by.as_str()));
    Ok(WeekInfo {
        state: row.state,
        reason: row.reason,
        returned_because: row.returned_because,
        decided_by: by.transpose()?.flatten(),
        version: row.version,
    })
}

/// The classes that are given that week, by everyone, without those that were called off.
fn classes(studio: &Id<Studio>, week: Week, repos: &dyn Repos) -> Result<Vec<SessionRow>, DbFault> {
    let (monday, sunday) = (week.monday(), week.sunday());
    let mut rows = repos.schedule().sessions(studio, monday, sunday)?;
    rows.retain(|row| matches!(row.state, SessionState::Open | SessionState::Finished));
    Ok(rows)
}

fn class_minutes(row: &SessionRow) -> u32 {
    let long = row.slot.ends_at.duration_since(row.slot.starts_at);
    u32::try_from(long.as_mins()).unwrap_or(0)
}

/// How long the classes of a person take together.
fn taught(person: &Id<Person>, classes: &[SessionRow]) -> u32 {
    let own = classes
        .iter()
        .filter(|row| row.staging.instructor.as_ref() == Some(person));
    own.map(class_minutes).fold(0, u32::saturating_add)
}

/// What a person wrote down in a week, and how long their classes in it take.
pub(crate) fn week_facts(
    studio: &Id<Studio>,
    person: &Id<Person>,
    week: Week,
    repos: &dyn Repos,
) -> Result<(u32, u32), DbFault> {
    let key = WeekKey {
        studio: studio.clone(),
        person: person.clone(),
        monday: week.monday(),
    };
    let lines = repos.time_cards().lines(&key)?;
    let written = lines.iter().map(|line| u32::from(line.plan.minutes));
    let given = classes(studio, week, repos)?;
    Ok((written.fold(0, u32::saturating_add), taught(person, &given)))
}

/// The week that begins on a day someone named, which must be a Monday.
fn key(studio: &Id<Studio>, person: &Id<Person>, monday: Date) -> Result<WeekKey, Stop> {
    let week = Week::from(monday).ok_or(ProblemCode::NotFound)?;
    Ok(WeekKey {
        studio: studio.clone(),
        person: person.clone(),
        monday: week.monday(),
    })
}

pub(crate) fn works_there(
    studio: &Id<Studio>,
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let staff = repos.schedule().staff_of(studio)?;
    Ok(staff.iter().any(|one| one.person == *person))
}
