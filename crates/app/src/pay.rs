//! What people who work here are paid. A statement is worked out each time someone looks at it, and
//! kept from the moment a person releases it.

use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::merchant::KeepsBooks;
use openmind_core::time_card::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;

use crate::action::{Ask, Stop};
use crate::board::zone;
use crate::cash::merchant_of;

pub mod change;
pub mod own;
pub mod release;
pub mod show;
pub mod terms;
mod work;

/// How far back what was released is put right by itself. It is half a year.
pub(crate) const LOOKS_BACK: i32 = 26 * 7;
/// How far ahead terms can begin.
const LOOKS_AHEAD: i32 = 366;

/// How many people have something open in pay periods that were over by a day, and the first day of
/// the last such period. `None`: nobody has.
pub(crate) fn unreleased(
    studio: &Id<Studio>,
    until: Date,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<(usize, Date)>, Stop> {
    let Some(every) = repos.time_cards().pay_period(studio)? else {
        return Ok(None);
    };
    let days = every.around(after(until, 1));
    let work = work::Work::load(studio, None, days, repos, ask)?;
    let (mut people, mut last) = (0_usize, None);
    for person in work.people() {
        let first = work
            .left_behind(&person, every)?
            .into_iter()
            .map(|days| days.0);
        if let Some(day) = first.max() {
            people = people.saturating_add(1);
            last = last.max(Some(day));
        }
    }
    Ok(last.map(|day| (people, day)))
}

fn sees_pay(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::PayView, Scope::Studio(studio.clone()))
}

fn edits_pay(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::PayEdit, Scope::Studio(studio.clone()))
}

/// For what decides how much money goes out.
fn decides_pay(studio: &Id<Studio>) -> Need {
    Need::Strong(Box::new(edits_pay(studio)))
}

/// Nobody but an owner or an admin says what they themselves are paid.
fn may_change(studio: &Id<Studio>, person: &Id<Person>, ask: &Ask<'_>) -> Result<bool, Stop> {
    let is_own = ask.person()? == person;
    let need = if is_own {
        Need::Can(Permission::RolesEdit, Scope::Company)
    } else {
        edits_pay(studio)
    };
    Ok(ask.actor.meets(&need).is_ok())
}

fn check_may_change(studio: &Id<Studio>, person: &Id<Person>, ask: &Ask<'_>) -> Result<(), Stop> {
    let may = may_change(studio, person, ask)?;
    Ok(may.then_some(()).ok_or(ProblemCode::NotAllowed)?)
}

/// Whether pay can be about this day, seen from today.
fn is_near(day: Date, today: Date) -> bool {
    after(today, LOOKS_BACK.saturating_neg()) <= day && day <= after(today, LOOKS_AHEAD)
}

/// The first and last day of the pay period that has this day. Not before someone said how often the
/// studio pays.
fn period(studio: &Id<Studio>, day: Date, repos: &dyn Repos) -> Result<(Date, Date), Stop> {
    let period = repos.time_cards().pay_period(studio)?;
    Ok(period.ok_or(ProblemCode::NotFound)?.around(day))
}

fn currency(studio: &Id<Studio>, repos: &dyn Repos) -> Result<String, Stop> {
    Ok(merchant_of(studio, repos)?.currency.to_string())
}

/// The books that pay is written in. Before the studio goes live, they are elsewhere.
fn books_of(studio: &Id<Studio>, repos: &dyn Repos) -> Result<KeepsBooks, Stop> {
    let merchant = merchant_of(studio, repos)?;
    let books = KeepsBooks::check(merchant.id, merchant.zone, merchant.state);
    Ok(books.ok_or(ProblemCode::NotLive)?)
}

fn name(person: &Id<Person>, repos: &dyn Repos) -> Result<String, DbFault> {
    let name = repos.change_sets().name_of(person.as_str())?;
    Ok(name.unwrap_or_default())
}

/// Someone who works there, or did in the last half a year, or was paid there before.
fn check_is_paid_there(
    studio: &Id<Studio>,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let today = zone(studio, repos)?.day(ask.now);
    let staff = repos.schedule().staff_of(studio)?;
    let works = staff.iter().any(|one| one.person == *person);
    let since = after(today, LOOKS_BACK.saturating_neg());
    let is_known = works
        || !repos.pay().agreed(studio, Some(person))?.is_empty()
        || repos.pay().who_worked(studio, since)?.contains(person);
    Ok(is_known.then_some(()).ok_or(ProblemCode::NotFound)?)
}
