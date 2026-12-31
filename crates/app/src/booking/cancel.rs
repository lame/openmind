//! Ends bookings: a client's own, one that staff end, and all of a session that is cancelled.

use openmind_contract::bookings::{BookingCancelled, CancelBooking, CancelForClient};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::{
    BookingEvent, BookingState, CancelledBy, CannotCancel, TO_SET_RIGHT, Uses, decide_cancel,
};
use openmind_core::id::{Booking, Id};
use openmind_core::pass::PassSource;
use openmind_core::schedule::SessionState;
use openmind_core::sign_in::after;
use openmind_core::telling::BookingNews;
use openmind_ports::decide::About;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::schedule::{SessionRow, Staging};
use openmind_ports::repos::{DomainEvent, Repos};

use super::{Over, Place, is_over, later, step, waitlist, works_the_desk};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::bills::bill;
use crate::deposits::or_kept;
use crate::family::on_behalf_of;
use crate::fees::{Cost, end_with_fee, no_fee};
use crate::passes;
use crate::places::kept;
use crate::telling;

pub fn cancel(
    row: BookingRow,
    place: &Place,
    by: CancelledBy,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingCancelled, Stop> {
    let when = (place.session.slot.starts_at, &place.rules.booking);
    let ended = decide_cancel(row.state, when, by, ask.now).map_err(|why| match why {
        CannotCancel::TooLate => ProblemCode::BookingClosed,
        CannotCancel::NotBooked => ProblemCode::NotOpen,
    })?;
    let ended = or_kept(ended, &row.id, place, repos)?;
    if ended.uses == Uses::Keep {
        if by == CancelledBy::Client && ask.is_from_elsewhere() {
            // A script on the website could do it, and nobody could undo it.
            return Err(ask.on_our_pages("/bookings"));
        }
        later::pay_now(&row, place, repos, ask)?;
    }
    let waited = row.state != BookingState::Booked;
    // Whoever gives the place up does not want it back with a payment that still comes.
    repos.bookings().untie(&row.id)?;
    let Cost { over, is_kept, fee } = end_with_fee(row, ended, place, repos, ask)?;
    let Over { row, returned } = over;
    if waited && by != CancelledBy::Client {
        // They still count on the place that they wait for, or that is kept for them.
        telling::of_booking(&row, BookingNews::Cancelled, repos, ask)?;
    }
    if row.state == BookingState::LateCancelled {
        if is_kept {
            // The desk has a day to let it pass before they hear of a bill.
            bill(&row, place, after(ask.now, TO_SET_RIGHT), repos, ask)?;
        }
        // Nothing more can come of it, so what is kept is earned now.
        passes::earned(&row.id, place, repos, ask)?;
    }
    waitlist::fill(place, repos, ask)?;
    if place.option.is_some() {
        gone(place, repos, ask)?;
    }
    Ok(BookingCancelled {
        state: row.state,
        visit_returned: returned,
        fee,
    })
}

/// Nobody comes to this private session any more, so its time is free again. It has no places left,
/// which tells it from one that the studio cancelled.
pub(super) fn gone(place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let session = &place.session;
    if !repos.bookings().live_in(&session.id)?.is_empty() {
        return Ok(());
    }
    let staging = Staging {
        capacity: 0,
        online_capacity: 0,
        ..session.staging.clone()
    };
    let row = SessionRow {
        state: SessionState::Cancelled,
        staging,
        ..session.clone()
    };
    kept(repos.schedule().change_session(&row)?)?;
    let session = row.id;
    let event = DomainEvent::SessionCancelled { session };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

pub fn found(id: &Id<Booking>, repos: &dyn Repos) -> Result<BookingRow, Stop> {
    let row = repos.bookings().get(id)?;
    row.ok_or_else(|| ProblemCode::NotFound.into())
}

impl Command for CancelBooking {
    type Done = BookingCancelled;
    const FACTS: Facts = Facts {
        name: "cancel_booking",
        path: "/api/v1/bookings/cancel",
        title: "Cancel my booking",
        description: "Cancels a booking of the person who asks, or of someone they look after. Also leaves a waitlist, and turns down an offered place. After the studio's limit the visit may be used up.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::AboutHidden;

    fn example() -> Self {
        Self {
            booking_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_booking(&self.booking_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingCancelled, Stop> {
        let row = found(&self.booking_id, repos)?;
        on_behalf_of(Some(&row.person), repos, ask)?;
        if row.state == BookingState::Cancelled || is_over(&row, ask.now) {
            // Sent twice, or it ended by itself. Either way it is what they want, also when a
            // payment for it still comes.
            let now = repos.bookings().live(&row.session, &row.person)?;
            if now.is_none_or(|now| now.id == row.id || is_over(&now, ask.now)) {
                repos.bookings().untie(&row.id)?;
            }
            return Ok(BookingCancelled {
                state: BookingState::Cancelled,
                visit_returned: false,
                fee: None,
            });
        }
        let place = Place::read(&row.session, repos)?;
        place.check_ours()?;
        cancel(row, &place, CancelledBy::Client, repos, ask)
    }
}

impl Command for CancelForClient {
    type Done = BookingCancelled;
    const FACTS: Facts = Facts {
        name: "cancel_for_client",
        path: "/api/v1/desk/cancel",
        title: "Cancel for a client",
        description: "Cancels the booking of a client by the studio's rules, or without any cost to them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
            forgive: false,
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingCancelled, Stop> {
        let row = found(&self.booking_id, repos)?;
        let place = Place::in_studio(&row.session, &self.studio_id, repos)?;
        place.check_ours()?;
        let by = if self.forgive {
            CancelledBy::StaffForgiving
        } else {
            CancelledBy::Staff
        };
        cancel(row, &place, by, repos, ask)
    }
}

/// The studio cancelled the session. Everyone gets their visit back, also who
/// had cancelled late, and a pass that would end
/// soon lasts a little longer.
pub fn session_cancelled(
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let rows = repos.bookings().live_in(&session.id)?;
    let late = repos.bookings().late(&session.id, None)?;
    if rows.is_empty() && late.is_empty() {
        return Ok(());
    }
    let place = Place::of(session.clone(), repos)?;
    place.check_ours()?;
    let mut ended: Vec<_> = late.into_iter().map(|row| row.id).collect();
    for row in rows {
        ended.push(step(row, BookingEvent::SessionCancelled, None, repos, ask)?.id);
    }
    for booking in &ended {
        no_fee(booking, repos, ask)?;
        let Some(held) = passes::give_back(booking, repos, ask)? else {
            continue;
        };
        // The pass of a membership is for its period, and the next one has its own.
        let pass = repos.passes().get(&held.pass)?;
        if let Some(pass) = pass.filter(|pass| pass.facts.source != PassSource::Membership) {
            passes::extend(&held, pass.facts.window, &place, repos, ask)?;
        }
    }
    Ok(())
}
