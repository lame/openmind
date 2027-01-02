//! Deposits for private sessions. A part of the price is owed from the booking on, and pays for the
//! visit. The rest is billed once the client came. Whoever cancels in time gets the deposit back.

use jiff::Timestamp;
use openmind_core::appointment::{DepositKept, PaidWhen};
use openmind_core::booking::{BookingEvent, Ended, TO_SET_RIGHT, Uses};
use openmind_core::id::{Booking, Id, Order};
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderState};
use openmind_core::pass::{PassFacts, PassState, UsesLeft};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::orders::{BookingPart, OrderRow, SoldThrough};
use openmind_ports::repos::passes::NamedPass;

use crate::action::{Ask, Stop};
use crate::bills::{Due, is_open_bill, let_go, make, price_of};
use crate::booking::Place;
use crate::due::is_for_a_booking;
use crate::jobs::fault;
use crate::sales::refund::{CANCELLED, all_back};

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

pub fn has_money(order: &OrderRow) -> bool {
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

/// What is still to pay for a visit after what its deposit paid.
pub fn rest_after_deposit(
    row: &BookingRow,
    place: &Place,
    deposit: &OrderRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Cents, DbFault> {
    let price = price_of(row, place, repos, now)?.unwrap_or(Cents::ZERO);
    let lines = repos.orders().lines(&deposit.id)?;
    let paid = Cents::sum(lines.iter().map(|line| line.line.unit));
    let paid = paid.map_err(|_| DbFault::TooLarge)?;
    price.minus(paid).map_err(|_| DbFault::TooLarge)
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
    let due = |part, price, gives| Due {
        part,
        price,
        gives,
        tell_at: once_settled(place, ask),
        days: 0,
    };
    if is_open_bill(&deposit) {
        let price = price_of(row, place, repos, ask.now)?.unwrap_or(Cents::ZERO);
        let_go(deposit, repos, ask)?;
        let whole = due(BookingPart::Whole, price, Fulfilment::Pass);
        return make(row, place, &whole, repos, ask);
    }
    let rest = rest_after_deposit(row, place, &deposit, repos, ask.now)?;
    let rest = due(BookingPart::Rest, rest, Fulfilment::Nothing);
    make(row, place, &rest, repos, ask)
}

/// The rest is not owed any more. What was paid of it stays until staff pay it back.
fn no_rest(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let rest = parts(booking, BookingPart::Rest, repos)?.into_iter();
    for order in rest.filter(is_open_bill) {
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
    let whole = whole.find(is_open_bill);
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
        all_back(&order, CANCELLED, repos, ask)?;
    }
    Ok(())
}

/// Money for a private session is at the studio again, after a bank had taken it back. If the visit
/// came back meanwhile, it goes to the client now, as it would have then. Where staff paid some of
/// it back, or its pass was used for something else, a person decides.
pub fn is_owed_again(order: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let order = repos.orders().get(order)?;
    let Some(order) = order.filter(|order| order.state == OrderState::Paid) else {
        return Ok(());
    };
    let Some(visit) = repos.orders().visit_of(&order.id)? else {
        return Ok(());
    };
    if is_in_use(&visit.booking, repos)? || !is_untouched(&order, repos)? {
        return Ok(());
    }
    let is_owed = match visit.part {
        BookingPart::Deposit | BookingPart::Rest => true,
        BookingPart::Whole => is_of_no_more_use(&order, &visit.booking, as_it_was, repos)?,
        BookingPart::Fee => false,
    };
    if !is_owed {
        return Ok(());
    }
    match all_back(&order, CANCELLED, repos, ask) {
        // What the studio cannot pay back now stays on the sale, where staff can.
        Ok(()) | Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(()),
        Err(Stop::Db(fault)) => Err(fault),
    }
}

/// Whether something that was paid for this booking still pays for it.
fn is_in_use(booking: &Id<Booking>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(held) = repos.passes().used_by(booking)? else {
        return Ok(false);
    };
    for (_, order) in repos.orders().of_booking(booking)? {
        let mut lines = repos.orders().lines(&order.id)?.into_iter();
        if lines.any(|one| one.pass.as_ref() == Some(&held.pass)) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn passes_of(order: &OrderRow, repos: &dyn Repos) -> Result<Vec<NamedPass>, DbFault> {
    let lines = repos.orders().lines(&order.id)?.into_iter();
    let passes = lines.filter_map(|line| line.pass);
    let passes = passes.map(|pass| repos.passes().get(&pass));
    Ok(passes
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect())
}

/// Whether every visit of its passes is there.
fn is_untouched(order: &OrderRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let mut passes = passes_of(order, repos)?.into_iter();
    Ok(passes
        .all(|pass| pass.facts.left == pass.granted.map_or(UsesLeft::Unlimited, UsesLeft::Count)))
}

/// The pass as it was when the visit came back to it, whatever became of it since.
fn as_it_was(pass: PassFacts) -> PassFacts {
    PassFacts {
        state: PassState::Active,
        ..settled(pass)
    }
}

/// While a bank has the money for a pass, whoever bought it may still have it back.
fn settled(pass: PassFacts) -> PassFacts {
    PassFacts {
        stopped: false,
        ..pass
    }
}

/// Whoever paid all of a session on the web keeps the visit for another day, if they could book the
/// same with it. If not, they paid for nothing, and the money goes back.
fn of_no_more_use(booking: &Id<Booking>, repos: &dyn Repos) -> Result<Option<OrderRow>, Stop> {
    let mut whole = parts(booking, BookingPart::Whole, repos)?.into_iter();
    let whole = whole.find(|order| order.through == SoldThrough::Web);
    Ok(match whole {
        Some(order) if is_of_no_more_use(&order, booking, settled, repos)? => Some(order),
        Some(_) | None => None,
    })
}

/// The pass of a bill is always of use, because staff can let go of it.
fn is_of_no_more_use(
    order: &OrderRow,
    booking: &Id<Booking>,
    seen: fn(PassFacts) -> PassFacts,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let Some(row) = repos.bookings().get(booking)? else {
        return Ok(false);
    };
    let lines = repos.orders().lines(&order.id)?;
    if !lines.iter().all(|line| is_for_a_booking(order, &line.line)) {
        return Ok(false);
    }
    let session = Place::read(&row.session, repos).map_err(fault)?.facts();
    let mut passes = passes_of(order, repos)?.into_iter();
    Ok(passes.all(|pass| {
        seen(pass.facts)
            .use_for(&session.cover, session.uses)
            .is_err()
    }))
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
