//! Deposits for private sessions. A part of the price is owed from the booking on, and pays for the
//! visit. The rest is billed once the client came. Whoever cancels in time gets the deposit back.

use jiff::Timestamp;
use openmind_core::appointment::{DepositKept, PaidWhen};
use openmind_core::booking::{BookingEvent, Ended, TO_SET_RIGHT, Uses};
use openmind_core::id::{Booking, Id};
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderState};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::orders::{BookingPart, OrderRow, SoldThrough};

use crate::action::{Ask, Stop};
use crate::bills::{Due, let_go, make, price_of};
use crate::booking::Place;
use crate::due::is_for_a_booking;
use crate::sales::refund::all_back;

/// The order that we made for this booking alone, and that pays for it, owed or paid. One that went
/// back pays for nothing: the booking no longer uses its pass.
pub fn own_order_of(
    booking: &Id<Booking>,
    repos: &dyn Repos,
) -> Result<Option<(BookingPart, OrderRow)>, DbFault> {
    let Some(held) = repos.passes().used_by(booking)? else {
        return Ok(None);
    };
    for (part, order) in repos.orders().of_booking(booking)? {
        let mut lines = repos.orders().lines(&order.id)?.into_iter();
        // What comes from the list of prices is theirs for any session.
        if lines.any(|one| one.line.price.is_none() && one.pass.as_ref() == Some(&held.pass)) {
            return Ok(Some((part, order)));
        }
    }
    Ok(None)
}

/// The deposit that pays for this booking, owed or paid.
pub fn deposit_of(booking: &Id<Booking>, repos: &dyn Repos) -> Result<Option<OrderRow>, DbFault> {
    let own = own_order_of(booking, repos)?;
    let deposit = own.filter(|(part, _)| *part == BookingPart::Deposit);
    Ok(deposit.map(|(_, order)| order))
}

fn parts(
    booking: &Id<Booking>,
    wanted: BookingPart,
    repos: &dyn Repos,
) -> Result<Vec<OrderRow>, DbFault> {
    let all = repos.orders().of_booking(booking)?.into_iter();
    let parts = all.filter(|(part, _)| *part == wanted);
    Ok(parts.map(|(_, order)| order).collect())
}

/// Whether there ever was one, also if it went back.
pub fn was_asked(booking: &Id<Booking>, repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(!parts(booking, BookingPart::Deposit, repos)?.is_empty())
}

fn is_owed(order: &OrderRow) -> bool {
    order.through == SoldThrough::Billing && order.state == OrderState::AwaitingPayment
}

fn has_money(order: &OrderRow) -> bool {
    matches!(order.state, OrderState::Paid | OrderState::PartRefunded)
}

/// Someone booked without a pass, so they owe the deposit from now on. A standing time asks for
/// none, because it is made weeks ahead.
pub fn ask_for(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let private = place.session.private.as_ref();
    let is_standing = private.is_some_and(|private| private.standing.is_some());
    let deposit = place.option.as_ref().and_then(|option| option.deposit);
    let Some(deposit) = deposit.filter(|_| !is_standing) else {
        return Ok(());
    };
    let Some(price) = price_of(row, place, repos, ask.now)? else {
        return Ok(());
    };
    let due = Due {
        part: BookingPart::Deposit,
        price: price.min(deposit.amount),
        gives: Fulfilment::Pass,
        tell_at: ask.now,
        days: 0,
    };
    make(row, place, &due, repos, ask)
}

/// When the desk had its time to set right who came.
fn once_settled(place: &Place, ask: &Ask<'_>) -> Timestamp {
    after(place.session.slot.ends_at, TO_SET_RIGHT).max(ask.now)
}

/// They came, so the rest is owed. The desk can take it at once. The email waits until the day after
/// the session, as for any bill. If the deposit was never paid, one bill is about all of it.
pub fn ask_for_the_rest(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(deposit) = deposit_of(&row.id, repos)? else {
        return Ok(());
    };
    if !parts(&row.id, BookingPart::Rest, repos)?.is_empty() {
        return Ok(());
    }
    let price = price_of(row, place, repos, ask.now)?.unwrap_or(Cents::ZERO);
    let due = |part, price, gives| Due {
        part,
        price,
        gives,
        tell_at: once_settled(place, ask),
        days: 0,
    };
    if is_owed(&deposit) {
        let_go(deposit, repos, ask)?;
        let whole = due(BookingPart::Whole, price, Fulfilment::Pass);
        return make(row, place, &whole, repos, ask);
    }
    let lines = repos.orders().lines(&deposit.id)?;
    let before = Cents::sum(lines.iter().map(|line| line.line.unit));
    let before = before.map_err(|_| DbFault::TooLarge)?;
    let rest = price.minus(before).map_err(|_| DbFault::TooLarge)?;
    let rest = due(BookingPart::Rest, rest, Fulfilment::Nothing);
    make(row, place, &rest, repos, ask)
}

/// The rest is not owed any more. What was paid of it stays until staff pay it back.
fn no_rest(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let rest = parts(booking, BookingPart::Rest, repos)?.into_iter();
    for order in rest.filter(is_owed) {
        let id = order.id.clone();
        let_go(order, repos, ask)?;
        // It is asked for again if they are checked in again.
        repos.orders().untie(&id)?;
    }
    Ok(())
}

/// They were not there after all, so they owe what they owed before.
pub fn not_there(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    no_rest(&row.id, repos, ask)?;
    let before = parts(&row.id, BookingPart::Deposit, repos)?;
    // There is at most one of each part.
    let mut whole = parts(&row.id, BookingPart::Whole, repos)?.into_iter();
    let whole = whole.find(is_owed);
    let (false, Some(whole)) = (before.is_empty(), whole) else {
        return Ok(());
    };
    // One bill took the place of the deposit.
    let id = whole.id.clone();
    let_go(whole, repos, ask)?;
    for order in before.iter().map(|order| &order.id).chain([&id]) {
        repos.orders().untie(order)?;
    }
    ask_for(row, place, repos, ask)
}

/// Someone who was missing came after all. A deposit that went back pays for nothing now, so all of
/// the price is billed once the visit is settled. The same is true for who had paid all of it.
pub fn is_there_after_all(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if deposit_of(&row.id, repos)?.is_none() {
        for order in parts(&row.id, BookingPart::Deposit, repos)? {
            repos.orders().untie(&order.id)?;
        }
    }
    let paid = place.option.as_ref().map(|option| option.paid);
    if paid != Some(PaidWhen::AtBooking) || repos.passes().used_by(&row.id)?.is_some() {
        return Ok(());
    }
    let mut went_back = false;
    for order in parts(&row.id, BookingPart::Whole, repos)? {
        let lines = repos.orders().lines(&order.id)?;
        if lines.iter().any(|one| one.line.price.is_none()) {
            repos.orders().untie(&order.id)?;
            went_back = true;
        }
    }
    if !went_back {
        return Ok(());
    }
    let whole = Due {
        part: BookingPart::Whole,
        price: price_of(row, place, repos, ask.now)?.unwrap_or(Cents::ZERO),
        gives: Fulfilment::Pass,
        tell_at: once_settled(place, ask),
        days: 0,
    };
    make(row, place, &whole, repos, ask)
}

/// The visit came back, so what was paid for it goes back too: to the card, or as credit.
pub fn come_back(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    no_rest(booking, repos, ask)?;
    let deposit = parts(booking, BookingPart::Deposit, repos)?.into_iter();
    let rest = parts(booking, BookingPart::Rest, repos)?;
    let whole = of_no_more_use(booking, repos)?;
    for order in deposit.chain(rest).chain(whole).filter(has_money) {
        all_back(&order, repos, ask)?;
    }
    Ok(())
}

/// Whoever paid all of a session on the web keeps the visit for another day, if they could book the
/// same with it. If not, they paid for nothing, and the money goes back.
fn of_no_more_use(booking: &Id<Booking>, repos: &dyn Repos) -> Result<Option<OrderRow>, Stop> {
    let whole = parts(booking, BookingPart::Whole, repos)?.into_iter();
    // The pass of a bill is kept, because staff can let go of it.
    let mut whole = whole.filter(|order| order.through == SoldThrough::Web);
    let (Some(order), Some(row)) = (whole.next(), repos.bookings().get(booking)?) else {
        return Ok(None);
    };
    let session = Place::read(&row.session, repos)?.facts();
    for line in repos.orders().lines(&order.id)? {
        let pass = line.pass.as_ref().map(|pass| repos.passes().get(pass));
        let pass = pass.transpose()?.flatten();
        if !is_for_a_booking(&order, &line.line)
            || pass.is_some_and(|pass| pass.facts.use_for(&session.cover, session.uses).is_ok())
        {
            return Ok(None);
        }
    }
    Ok(Some(order))
}

/// For who owes or paid a deposit, the kind of session says what a late cancel or a missed session
/// costs, and not the rules of the studio.
pub fn or_kept(
    ended: Ended,
    booking: &Id<Booking>,
    place: &Place,
    repos: &dyn Repos,
) -> Result<Ended, DbFault> {
    let deposit = place.option.as_ref().and_then(|option| option.deposit);
    let is_missed = matches!(
        ended.event,
        BookingEvent::CancelledLate | BookingEvent::NotSeen
    );
    let Some(deposit) = deposit.filter(|_| is_missed) else {
        return Ok(ended);
    };
    if deposit_of(booking, repos)?.is_none() {
        return Ok(ended);
    }
    let uses = match deposit.kept {
        DepositKept::Never => Uses::GiveBack,
        DepositKept::LateOrNoShow => Uses::Keep,
    };
    Ok(Ended { uses, ..ended })
}
