//! Deposits for private sessions. A part of the price is owed from the booking on, and pays for the
//! visit. The rest is billed once the client came. Whoever cancels in time gets the deposit back.

use openmind_core::appointment::DepositKept;
use openmind_core::booking::{BookingEvent, Ended, TO_SET_RIGHT, Uses};
use openmind_core::id::{Booking, Id};
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderState};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::orders::{BookingPart, OrderRow};

use crate::action::{Ask, Stop};
use crate::bills::{Due, let_go, make, price_of};
use crate::booking::Place;
use crate::sales::refund::all_back;

/// The deposit of this booking that is owed, or paid and not given back.
pub fn deposit_of(booking: &Id<Booking>, repos: &dyn Repos) -> Result<Option<OrderRow>, DbFault> {
    let mut parts = repos.orders().of_booking(booking)?.into_iter();
    let deposit = parts.find(|(part, order)| *part == BookingPart::Deposit && stands(order));
    Ok(deposit.map(|(_, order)| order))
}

fn is_paid(order: &OrderRow) -> bool {
    matches!(order.state, OrderState::Paid | OrderState::PartRefunded)
}

fn stands(order: &OrderRow) -> bool {
    is_paid(order) || order.state == OrderState::AwaitingPayment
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
    let parts = repos.orders().of_booking(&row.id)?;
    if parts.iter().any(|(part, _)| *part == BookingPart::Rest) {
        return Ok(());
    }
    let price = price_of(row, place, repos, ask.now)?.unwrap_or(Cents::ZERO);
    let settled_at = after(place.session.slot.ends_at, TO_SET_RIGHT);
    let due = |part, price, gives| Due {
        part,
        price,
        gives,
        tell_at: settled_at.max(ask.now),
        days: 0,
    };
    if !is_paid(&deposit) {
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

/// They were not there after all, so the rest is not owed. What was paid of it stays until staff pay
/// it back.
pub fn no_rest(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for (part, order) in repos.orders().of_booking(booking)? {
        if part == BookingPart::Rest && order.state == OrderState::AwaitingPayment {
            let id = order.id.clone();
            let_go(order, repos, ask)?;
            // It is asked for again if they are checked in again.
            repos.orders().untie(&id)?;
        }
    }
    Ok(())
}

/// The visit came back, so what was paid for it goes back too: to the card, or as credit.
pub fn come_back(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    no_rest(booking, repos, ask)?;
    for (part, order) in repos.orders().of_booking(booking)? {
        if matches!(part, BookingPart::Deposit | BookingPart::Rest) && is_paid(&order) {
            all_back(&order, repos, ask)?;
        }
    }
    Ok(())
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
