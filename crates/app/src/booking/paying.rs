//! A place that is kept while someone pays, and what becomes of it once they did.

use std::collections::BTreeSet;

use openmind_contract::checkout::PaidPlace;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::SaleLine;
use openmind_core::booking::{AskedBy, BookingAsk, BookingState, HOLD, IfFull, PayWish};
use openmind_core::id::{Booking, Id, Order, Person, Product};
use openmind_core::order::Fulfilment;
use openmind_core::pass::Wish;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::orders::SoldLine;

use super::{Guest, Place, book, is_over};
use crate::action::{Ask, Stop};
use crate::checkout::leave;
use crate::family::on_behalf_of;
use crate::form::too_many;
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
    let facts = place.facts();
    Shelf::open(seller, repos, ask.now)?.passes_for((&facts.cover, facts.uses), person, repos)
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

/// The order is paid, so the place that it was for is booked. The passes are there already, and
/// they also pay for another place that is kept for whoever got them.
pub fn paid(
    order: &Id<Order>,
    lines: &[SoldLine],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for row in repos.bookings().paid_with(order)? {
        // Any other place was not waiting for this money.
        if matches!(row.state, BookingState::Held | BookingState::Cancelled) {
            take_place(&row, repos, ask)?;
        }
    }
    let passes = lines.iter().map(|one| &one.line);
    let passes =
        passes.filter(|line| matches!(line.gives, Fulfilment::Pass | Fulfilment::Membership));
    let people: BTreeSet<_> = passes.filter_map(|line| line.for_person.as_ref()).collect();
    for person in people {
        for row in repos.bookings().held_by(person, ask.now)? {
            take_place(&row, repos, ask)?;
        }
    }
    Ok(())
}

/// They get the place that is kept. If the payment came after the ten minutes, they get one if
/// there is one, or are the first to wait for it. If neither is possible, they have the pass.
fn take_place(row: &BookingRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let place = Place::read(&row.session, repos)?;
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
    match book(&place, &guest, &wish, repos, ask) {
        Ok(now) if now.state == BookingState::Waitlisted && now.id != row.id => {
            go_first(now, repos)
        }
        Ok(_) | Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(()),
        Err(Stop::Db(fault)) => Err(fault.into()),
    }
}

/// A place that was kept is paid by a pass now. So nobody pays for it in a form that is still open.
pub fn no_more_to_pay(row: &BookingRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for order in repos.bookings().open_orders(&row.session, &row.person)? {
        leave(&order, repos, ask)?;
    }
    Ok(repos.bookings().untie(&row.id)?)
}

/// What became of the place that an order is for.
pub fn place_of(order: &Id<Order>, repos: &dyn Repos) -> Result<Option<PaidPlace>, DbFault> {
    let Some(row) = repos.bookings().paid_with(order)?.into_iter().next() else {
        return Ok(None);
    };
    // Whoever paid late got another booking than the one that was kept.
    let row = repos
        .bookings()
        .live(&row.session, &row.person)?
        .unwrap_or(row);
    Ok(Some(PaidPlace {
        booking_id: row.id,
        session_id: row.session,
        state: row.state,
        kept_until: row.runs_out_at,
    }))
}

fn go_first(row: BookingRow, repos: &dyn Repos) -> Result<(), Stop> {
    let ends = repos.bookings().line_ends(&row.session)?;
    let row = BookingRow {
        waitlist_order: ends.map(|(first, _)| first.saturating_sub(1)),
        ..row
    };
    Ok(kept(repos.bookings().change(&row)?)?)
}
