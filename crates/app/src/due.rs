//! What a client pays before their private session is booked: all of its price, or the deposit. The
//! time is kept meanwhile. We make the order, because only we know what is due.

use openmind_contract::problem::ProblemCode;
use openmind_core::appointment::{PaidWhen, Way};
use openmind_core::booking::{BookingEvent, BookingState};
use openmind_core::books::SoldAs;
use openmind_core::id::{Id, Order};
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderState};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::orders::{BookingPart, OrderLineRow, OrderRow, SoldLine, SoldThrough};
use openmind_ports::repos::schedule::SessionRow;

use crate::action::{Ask, Stop};
use crate::appointments::book::{Taken, plan, session};
use crate::appointments::option;
use crate::appointments::times::{Search, open_studio, pick};
use crate::bills::{price_of, product_of, use_up};
use crate::booking::paying::no_more_to_pay;
use crate::booking::{Guest, Place, keep_for, late_goes_back, step};
use crate::sales::HOLDS;
use crate::sales::billing::{Owed, order_of};

/// How much is due for this person before the session is booked. `None`: nothing is, or it has no
/// price.
pub fn due_now(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<(BookingPart, Cents)>, DbFault> {
    let Some(option) = &place.option else {
        return Ok(None);
    };
    let part = match option.paid {
        PaidWhen::AtBooking => BookingPart::Whole,
        PaidWhen::Deposit => BookingPart::Deposit,
        PaidWhen::After | PaidWhen::Invoice => return Ok(None),
    };
    let price = price_of(row, place, repos, ask.now)?;
    let most = option.deposit.map(|deposit| deposit.amount);
    let most = most.filter(|_| part == BookingPart::Deposit);
    Ok(price.map(|price| (part, most.map_or(price, |most| price.min(most)))))
}

/// The order for what is due, to be paid by the caller. It is for nothing but this booking.
pub fn order_for(
    row: &BookingRow,
    place: &Place,
    seller: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(OrderRow, BookingPart), Stop> {
    let due = due_now(row, place, repos, ask)?;
    let (Some(option), Some((part, price))) = (&place.option, due) else {
        return Err(ProblemCode::DoesNotFit.into());
    };
    let owed = Owed {
        studio: &place.studio.id,
        buyer: ask.person()?,
        for_person: &row.person,
        product: product_of(option, place),
        sold: SoldAs::Classes,
        gives: Fulfilment::Pass,
        price,
        pay_by: None,
    };
    let (order, line) = order_of(&owed, seller, repos, ask)?;
    let order = OrderRow {
        through: SoldThrough::Web,
        state: OrderState::Open,
        expires_at: ask.now.checked_add(HOLDS).ok(),
        ..order
    };
    repos.orders().add(&order, std::slice::from_ref(&line))?;
    Ok((order, part))
}

/// Whether we made it for one booking. Its pass cannot be had alone, because a deposit is less than
/// a visit costs. Everything else on the web that gives a pass comes from the list of prices.
pub fn is_for_a_booking(order: &OrderRow, line: &OrderLineRow) -> bool {
    order.through == SoldThrough::Web && line.gives == Fulfilment::Pass && line.price.is_none()
}

/// Whether what was paid can still be for this booking: nothing else pays for it, and they come.
fn check_takes_it(row: &BookingRow, repos: &dyn Repos) -> Result<(), Stop> {
    let is_there = matches!(
        row.state,
        BookingState::Held | BookingState::Booked | BookingState::Attended
    );
    if is_there && repos.passes().used_by(&row.id)?.is_none() {
        return Ok(());
    }
    Err(ProblemCode::WrongMoment.into())
}

fn booking_of(order: &OrderRow, repos: &dyn Repos) -> Result<BookingRow, Stop> {
    let mut rows = repos.bookings().paid_with(&order.id)?.into_iter();
    // Whoever gave the time up does not want it back.
    Ok(rows.next().ok_or(ProblemCode::WrongMoment)?)
}

/// Before the money counts: if the ten minutes are over, the time is kept again if it is still free.
/// A refusal changes nothing, and sends the money back.
pub fn keep_again(
    order: &OrderRow,
    lines: &[SoldLine],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !lines.iter().any(|one| is_for_a_booking(order, &one.line)) {
        return Ok(());
    }
    let row = booking_of(order, repos)?;
    if row.state != BookingState::Cancelled {
        return check_takes_it(&row, repos);
    }
    take_again(&order.id, &row, repos, ask)?;
    Ok(())
}

/// The time ran out before the money came. It is kept again, and the order is for that from now on.
pub fn take_again(
    order: &Id<Order>,
    row: &BookingRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let place = Place::read(&row.session, repos)?;
    let visit = repos.orders().visit_of(order)?;
    let visit = visit.ok_or(ProblemCode::WrongMoment)?;
    let now = begin_again(row, &place, repos, ask)?;
    repos.orders().untie(order)?;
    repos.bookings().tie(&now.id, order, visit.part)?;
    Ok(now)
}

/// The studio did not cancel it. It ended by itself, because nobody came to it any more.
fn is_gone(session: &SessionRow) -> bool {
    session.staging.capacity == 0 && session.staging.online_capacity == 0
}

/// They took the same time once more meanwhile, and have not paid for it yet. What they began to
/// pay for that is given up, because this pays for it.
fn kept_since(
    before: &SessionRow,
    row: &BookingRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<BookingRow>, Stop> {
    for kept in repos.bookings().held_by(&row.person, ask.now)? {
        let Some(session) = repos.schedule().session(&kept.session)? else {
            continue;
        };
        let what = |one: &SessionRow| {
            let private = one.private.as_ref();
            let private = private.map(|private| (private.option.clone(), private.home.clone()));
            (private, one.slot.starts_at, one.staging.instructor.clone())
        };
        if session.studio == before.studio && what(&session) == what(before) {
            no_more_to_pay(&kept, repos, ask)?;
            return Ok(Some(kept));
        }
    }
    Ok(None)
}

/// Whether a client could book it today.
fn check_offered(place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    open_studio(&place.studio.id, repos, ask)?;
    if place.live.is_none() {
        return Err(ProblemCode::NotLive.into());
    }
    let private = place.session.private.as_ref();
    let private = private.ok_or(ProblemCode::WrongMoment)?;
    if option(&private.option, repos)?.way == Way::StaffOnly {
        return Err(ProblemCode::NotFound.into());
    }
    Ok(())
}

fn begin_again(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let before = &place.session;
    let (Some(option), Some(private), true) = (&place.option, &before.private, is_gone(before))
    else {
        return Err(ProblemCode::WrongMoment.into());
    };
    if let Some(kept) = kept_since(before, row, repos, ask)? {
        return Ok(kept);
    }
    check_offered(place, repos, ask)?;
    let home = private.home.as_ref().map(|id| repos.homes().home(id));
    let home = home.transpose()?.flatten();
    if home.is_some() != private.home.is_some() {
        return Err(ProblemCode::WrongMoment.into());
    }
    let search = Search {
        option,
        studio: &place.studio,
        with: before.staging.instructor.as_ref(),
        client: Some(&row.person),
        own: None,
        home: home.as_ref(),
    };
    let time = pick(&search, before.slot.starts_at, repos, ask.now)?;
    let taken = Taken {
        slot: time.slot,
        instructor: time.staff,
        room: time.room,
    };
    let session = session(&search, taken, ask.new_id()?);
    let slot = &session.slot;
    let clash = repos
        .bookings()
        .clash(&row.person, slot, &session.id, ask.now)?;
    if clash.is_some() {
        return Err(ProblemCode::BookedElsewhere.into());
    }
    let place = plan(session, repos, ask)?;
    let guest = Guest {
        person: &row.person,
        source: row.source,
        by: row.booked_by.as_ref(),
    };
    keep_for(&place, &guest, repos, ask)
}

/// It is paid, so the session is booked, and uses up what was paid.
pub fn book_it(
    (line, value): (&OrderLineRow, Cents),
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let row = booking_of(order, repos)?;
    let place = Place::read(&row.session, repos)?;
    check_takes_it(&row, repos)?;
    let option = place.option.as_ref().ok_or(ProblemCode::WrongMoment)?;
    late_goes_back(&place, &row.person, repos, ask)?;
    use_up((line, value), (&row, option.uses), order, repos, ask)?;
    if row.state == BookingState::Held {
        step(row, BookingEvent::PaidFor, None, repos, ask)?;
    }
    Ok(())
}
