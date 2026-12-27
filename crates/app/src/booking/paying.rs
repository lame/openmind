//! A place that is kept while someone pays, and what becomes of it once they did.

use std::collections::BTreeSet;

use openmind_contract::checkout::PaidPlace;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::SaleLine;
use openmind_core::booking::{AskedBy, BookingAsk, BookingState, HOLD, IfFull, PayWish, PayWith};
use openmind_core::id::{Booking, Id, Order, Person, Product};
use openmind_core::order::Fulfilment;
use openmind_core::pass::{Wish, choose};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::orders::SoldLine;

use super::{Guest, Place, book, facts, is_over, pay};
use crate::action::{Ask, Stop};
use crate::checkout::leave;
use crate::due::{is_for_a_booking, take_again};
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

fn does_not() -> Stop {
    ProblemCode::DoesNotFit.into()
}

/// A place that is kept now, for the caller or for someone they look after.
pub fn kept_place(
    booking: &Id<Booking>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(BookingRow, Place), Stop> {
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
    Ok((row, place))
}

/// Before any money moves: what they buy pays for the place that is kept.
pub fn check_fits(
    (row, place): &(BookingRow, Place),
    lines: &[SaleLine],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let offers = offers(place, &row.person, repos, ask)?;
    let fits = lines.iter().any(|line| {
        line.for_person_id.as_ref() == Some(&row.person) && offers.contains(&line.product_id)
    });
    fits.then_some(()).ok_or_else(does_not)
}

/// The order is paid, so the place that it was for is booked. The passes are there already. If they
/// were bought for no place, they pay for those that are kept for whoever got them.
pub fn paid(
    order: &Id<Order>,
    lines: &[SoldLine],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let tied = repos.bookings().paid_with(order)?;
    for row in &tied {
        let again = again(order, row, repos, ask)?;
        take_place(again.as_ref().unwrap_or(row), repos, ask)?;
    }
    if !tied.is_empty() {
        return Ok(());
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

/// The time of a private session that nobody paid in ten minutes is free for anyone. It is theirs
/// once more if nobody took it.
fn again(
    order: &Id<Order>,
    row: &BookingRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<BookingRow>, DbFault> {
    let session = repos.schedule().session(&row.session)?;
    let is_private = session.is_some_and(|session| session.private.is_some());
    if !is_private || row.state.is_live() {
        return Ok(None);
    }
    match take_again(order, row, repos, ask) {
        Ok(row) => Ok(Some(row)),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(None),
        Err(Stop::Db(fault)) => Err(fault),
    }
}

/// They get the place that is kept. If the payment came after the ten minutes, they get one if
/// there is one, or are the first to wait for it. If neither is possible, they have the pass.
fn take_place(row: &BookingRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let place = Place::read(&row.session, repos)?;
    if place.option.is_some() && !row.state.is_live() {
        // Someone else has the time by now, so they have the pass, and take another.
        return Ok(());
    }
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
        Ok(now) => pay_later(&now, &place, repos, ask),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(()),
        Err(Stop::Db(fault)) => Err(fault.into()),
    }
}

/// The desk may have booked them without a pass while the money was on its way.
fn pay_later(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let is_there = matches!(row.state, BookingState::Booked | BookingState::Attended);
    if !is_there || repos.passes().used_by(&row.id)?.is_some() {
        return Ok(());
    }
    let facts = facts(place, &row.person, Some(row), repos, ask.now)?;
    let session = &facts.session;
    match choose(&facts.passes, &session.cover, session.uses, &Wish::Best) {
        Ok(used) => Ok(pay(&PayWith::Pass(used), row, place, repos, ask)?),
        Err(_) => Ok(()),
    }
}

/// They have the place, so nobody pays for it in a form that is still open. The order stays with
/// the booking, because its money may be on its way already.
pub fn no_more_to_pay(row: &BookingRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for order in repos.bookings().open_orders(&row.session, &row.person)? {
        leave(&order, repos, ask)?;
    }
    Ok(())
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
    let bought = repos.orders().get(order)?;
    let lines = repos.orders().lines(order)?;
    let is_own = |order| lines.iter().any(|one| is_for_a_booking(order, &one.line));
    Ok(Some(PaidPlace {
        for_this_alone: bought.as_ref().is_some_and(is_own),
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
