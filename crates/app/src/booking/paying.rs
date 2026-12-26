//! A place that is kept while someone pays, and what becomes of it once they did.

use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::SaleLine;
use openmind_core::booking::{
    AskedBy, BookingAsk, BookingEvent, BookingState, HOLD, IfFull, PayWish,
};
use openmind_core::id::{Booking, Id, Order, Person, Product};
use openmind_core::pass::{Wish, choose};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;

use super::{Guest, Place, book, facts, is_over, step};
use crate::action::{Ask, Stop};
use crate::family::on_behalf_of;
use crate::form::too_many;
use crate::passes;
use crate::places::kept;
use crate::sales::Shelf;

/// Places that are kept for one person at a time.
const MOST_KEPT: u32 = 3;

/// Called after a place was kept, so it counts itself.
pub fn check_not_too_many(row: &BookingRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if row.state == BookingState::Held
        && repos.bookings().kept_for(ask.person()?, ask.now)? > MOST_KEPT
    {
        return Err(too_many(HOLD));
    }
    Ok(())
}

/// What someone can buy to come to this session.
pub fn offers(
    place: &Place,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<Id<Product>>, DbFault> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let Some(seller) = merchants.find(|one| one.id == place.rules.merchant) else {
        return Ok(Vec::new());
    };
    Shelf::open(seller, repos, ask.now)?.passes_for(&place.facts().cover, person, repos)
}

/// Before any money moves: the place is kept for the caller, and what they buy pays for it.
pub fn check_fits(
    booking: &Id<Booking>,
    lines: &[SaleLine],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let does_not = || Stop::from(ProblemCode::DoesNotFit);
    let row = repos.bookings().get(booking)?.ok_or_else(does_not)?;
    match on_behalf_of(Some(&row.person), repos, ask) {
        Ok(_) => {}
        Err(Stop::Db(fault)) => return Err(fault.into()),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => return Err(does_not()),
    }
    if row.state != BookingState::Held || is_over(&row, ask.now) {
        return Err(ProblemCode::WrongMoment.into());
    }
    let place = Place::read(&row.session, repos)?;
    let offers = offers(&place, &row.person, repos, ask)?;
    let fits = lines.iter().any(|line| {
        line.for_person_id.as_ref() == Some(&row.person) && offers.contains(&line.product_id)
    });
    fits.then_some(()).ok_or_else(does_not)
}

/// The order is paid, so the place that it was for is booked. The passes are there already.
pub fn paid(order: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for row in repos.bookings().paid_with(order)? {
        let is_held = row.state == BookingState::Held;
        // Any other place was not waiting for this money.
        if !is_held && row.state != BookingState::Cancelled {
            continue;
        }
        let place = Place::read(&row.session, repos)?;
        if is_held && !is_over(&row, ask.now) {
            confirm(row, &place, repos, ask)?;
        } else {
            come_late(&row, &place, repos, ask)?;
        }
    }
    Ok(())
}

/// If no pass is good for it after all, the place stays kept until its time is over.
fn confirm(row: BookingRow, place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let facts = facts(place, &row.person, Some(&row), repos, ask.now)?;
    let session = &facts.session;
    let Ok(used) = choose(&facts.passes, &session.cover, session.uses, &Wish::Best) else {
        return Ok(());
    };
    let row = step(row, BookingEvent::PaidFor, None, repos, ask)?;
    Ok(passes::take(&used, &row.id, repos, ask)?)
}

/// The payment came after the ten minutes. They get a place if there is one, or are the first to
/// wait for it. If neither is possible, they have the pass.
fn come_late(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let guest = Guest {
        person: &row.person,
        source: row.source,
        by: row.booked_by.as_ref(),
    };
    let wish = BookingAsk {
        by: AskedBy::Client,
        mode: row.mode,
        pay: PayWish::Pass(Wish::Best),
        if_full: IfFull::Wait,
    };
    match book(place, &guest, &wish, repos, ask) {
        Ok(row) if row.state == BookingState::Waitlisted => go_first(row, repos),
        Ok(_) | Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(()),
        Err(Stop::Db(fault)) => Err(fault.into()),
    }
}

fn go_first(row: BookingRow, repos: &dyn Repos) -> Result<(), Stop> {
    let ends = repos.bookings().line_ends(&row.session)?;
    let row = BookingRow {
        waitlist_order: ends.map(|(first, _)| first.saturating_sub(1)),
        ..row
    };
    Ok(kept(repos.bookings().change(&row)?)?)
}
