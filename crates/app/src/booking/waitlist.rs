//! Who gets a place that became free.

use openmind_contract::problem::ProblemCode;
use openmind_core::booking::policy::{BookingPolicy, WaitlistRule};
use openmind_core::booking::{
    AskedBy, Attendance, BookingAsk, BookingEvent, BookingPlan, BookingRefusal, FreePlace, IfFull,
    PayWish, PayWith, decide_booking, free_place, last_offer,
};
use openmind_core::pass::Wish;
use openmind_core::schedule::SessionState;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::jobs::JobName;

use super::cancel::gone;
use super::paying::no_more_to_pay;
use super::{Place, facts, pay, step, wish_of};
use crate::action::{Ask, Stop};
use crate::places::kept;

/// More than one session can ever keep for people who are paying or thinking.
const ALL: u32 = 10_000;

/// Whether to look at the next in line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Look,
    Stop,
}

fn end_those_over(place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let session = &place.session.id;
    let over = repos.bookings().run_out(Some(session), ask.now, ALL)?;
    // A private session is there only for who booked it.
    let is_gone = place.option.is_some() && !over.is_empty();
    for row in over {
        step(row, BookingEvent::RanOut, None, repos, ask)?;
    }
    if is_gone {
        gone(place, repos, ask)?;
    }
    Ok(())
}

/// Ends the holds and offers that ran out, and gives what is free to those who wait. It is called
/// in the same transaction as whatever freed a place, so no place is ever free and waited for.
pub fn fill(place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let session = &place.session;
    end_those_over(place, repos, ask)?;
    let policy = &place.rules.booking;
    shorten_offers(place, repos, ask)?;
    let is_open = place.live.is_some()
        && session.state == SessionState::Open
        && ask.now < policy.closes_at(session.slot.starts_at);
    if !is_open || free_place(policy, session.slot.starts_at, ask.now) == FreePlace::Leave {
        return Ok(());
    }
    for mode in [Attendance::InPerson, Attendance::Online] {
        while let Some(first) = repos.bookings().first_in_line(&session.id, mode)? {
            if move_up(place, first, repos, ask)? == Next::Stop {
                break;
            }
        }
    }
    Ok(())
}

/// The session or the rules may have changed since an offer was made, and it never outlives booking.
fn shorten_offers(place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let session = &place.session;
    let last = last_offer(&place.rules.booking, session.slot.starts_at);
    for row in repos.bookings().offered_after(&session.id, last)? {
        if last <= ask.now {
            step(row, BookingEvent::RanOut, None, repos, ask)?;
            continue;
        }
        let row = BookingRow {
            runs_out_at: Some(last),
            ..row
        };
        kept(repos.bookings().change(&row)?)?;
        repos.jobs().wake(JobName::MoveWaitlists, last)?;
    }
    Ok(())
}

/// Someone who can no longer come, or has nothing to pay with, is passed over.
fn move_up(
    place: &Place,
    first: BookingRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Next, Stop> {
    let facts = facts(place, &first.person, Some(&first), repos, ask.now)?;
    if facts.session.places.of(first.mode) > 0 && facts.is_full(first.mode) {
        // It is not their turn yet, so whether they can come and pay does not matter yet.
        return Ok(Next::Stop);
    }
    let wish = BookingAsk {
        by: AskedBy::Client,
        mode: first.mode,
        pay: wish_of(Some(&first), &PayWish::Pass(Wish::Best), repos)?,
        if_full: IfFull::Refuse,
    };
    let starts_at = place.session.slot.starts_at;
    let policy = &place.rules.booking;
    let how = match decide_booking(&facts, &wish, ask.now) {
        Ok(BookingPlan::Confirm { pay }) => (free_place(policy, starts_at, ask.now), pay),
        // It is nobody's fault here that cards are not taken now, so the line waits.
        Ok(BookingPlan::HoldForPayment { .. }) if !place.takes_cards(repos)? => {
            return Ok(Next::Stop);
        }
        // They must pay first, so they cannot be booked without a word.
        Ok(BookingPlan::HoldForPayment { .. }) => {
            let asking = BookingPolicy {
                waitlist: WaitlistRule::AskThem,
                ..*policy
            };
            (free_place(&asking, starts_at, ask.now), PayWith::AtDesk)
        }
        Ok(BookingPlan::JoinWaitlist | BookingPlan::Already(_))
        | Err(BookingRefusal::Full { .. } | BookingRefusal::NotOpenYet { .. }) => {
            return Ok(Next::Stop);
        }
        Err(
            BookingRefusal::Closed
            | BookingRefusal::SessionCancelled
            | BookingRefusal::NotHeldThatWay
            | BookingRefusal::NoUsablePass(_)
            | BookingRefusal::Clash { .. }
            | BookingRefusal::PersonNotActive,
        ) => {
            step(first, BookingEvent::RanOut, None, repos, ask)?;
            return Ok(Next::Look);
        }
    };
    match how {
        (FreePlace::Give, how) => {
            let row = step(first, BookingEvent::PlaceGiven, None, repos, ask)?;
            pay(&how, &row, place, repos, ask)?;
            no_more_to_pay(&row, repos, ask)?;
        }
        (FreePlace::Offer { until }, _) => {
            step(first, BookingEvent::PlaceOffered, Some(until), repos, ask)?;
        }
        (FreePlace::Leave, _) => return Ok(Next::Stop),
    }
    Ok(Next::Look)
}

/// The same after a change of the schedule, for a session that people booked.
pub fn after_change(
    session: &openmind_ports::repos::schedule::SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !repos.bookings().has_any(&session.id)? {
        return Ok(());
    }
    let session = repos.schedule().session(&session.id)?;
    fill(
        &Place::of(session.ok_or(ProblemCode::NotFound)?, repos)?,
        repos,
        ask,
    )
}
