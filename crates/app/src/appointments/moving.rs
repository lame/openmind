//! Moves a private session to another time. The booking stays, with what was paid.

use openmind_contract::appointments::{MoveAppointment, MoveAppointmentForClient};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::appointment::{DayRange, FreeTime, HeldAt, Way};
use openmind_core::booking::BookingState;
use openmind_core::id::{Booking, ClientPlace, Id, Person};
use openmind_core::pass::PassFacts;
use openmind_core::schedule::{SessionState, Slot};
use openmind_ports::decide::About;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::book::{at_any_time, example_time, staging};
use super::times::{Search, check_shown, find, pick};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::booking::cancel::found;
use crate::booking::{Place, leads_it, with_use_back, works_the_desk};
use crate::deposits::own_order_of;
use crate::family::on_behalf_of;
use crate::homes::home;
use crate::places::kept;
use crate::run::require;
use crate::telling::of_session;

/// A private session that is still to come, and what was booked.
fn coming(row: &BookingRow, repos: &dyn Repos) -> Result<(Place, OptionRow), Stop> {
    let place = Place::read(&row.session, repos)?;
    let option = place.option.clone().ok_or(ProblemCode::NotFound)?;
    place.check_ours()?;
    if row.state != BookingState::Booked || place.session.state != SessionState::Open {
        return Err(ProblemCode::NotOpen.into());
    }
    let option = as_booked(option, &place.session);
    Ok((place, option))
}

/// Whoever it is with from now on.
fn instructor<'a>(named: Option<&'a Id<Person>>, place: &'a Place) -> Result<&'a Id<Person>, Stop> {
    let now = place.session.staging.instructor.as_ref();
    named.or(now).ok_or_else(|| ProblemCode::NotFound.into())
}

/// The option for a session that is moved. It stays where it is, as it was booked,
/// whatever the option says by now.
fn as_booked(option: OptionRow, session: &SessionRow) -> OptionRow {
    let private = session.private.as_ref();
    let held_at = if private.is_some_and(|private| private.home.is_some()) {
        HeldAt::Client
    } else if session.staging.capacity > 0 {
        HeldAt::Studio
    } else {
        HeldAt::Online
    };
    if held_at == option.held_at {
        return option;
    }
    OptionRow {
        held_at,
        rooms: session.staging.room.clone().into_iter().collect(),
        ..option
    }
}

/// Where it stays when it is moved.
fn at_home(session: &SessionRow) -> Option<&Id<ClientPlace>> {
    session.private.as_ref()?.home.as_ref()
}

/// The times to which a client can move a session, as `MoveAppointment` finds them.
pub fn times_to_move(
    booking: &Id<Booking>,
    days: DayRange,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(StudioRow, Vec<FreeTime>), Stop> {
    let row = found(booking, repos)?;
    on_behalf_of(Some(&row.person), repos, ask)?;
    let (place, option) = coming(&row, repos)?;
    let home = home(&option, at_home(&place.session), &row.person, (repos, ask))?;
    let search = Search {
        option: &option,
        studio: &place.studio,
        with: Some(instructor(None, &place)?),
        client: Some(&row.person),
        own: Some(&place.session),
        home: home.as_ref(),
    };
    let times = find(&search, days, repos, ask.now)?;
    Ok((place.studio, times))
}

fn move_to(
    new: SessionRow,
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    let clash = repos
        .bookings()
        .clash(&row.person, &new.slot, &new.id, ask.now)?;
    if clash.is_some() {
        return Err(ProblemCode::BookedElsewhere.into());
    }
    let moved = Place {
        session: new,
        ..place.clone()
    };
    check_pass(row, &moved, repos)?;
    kept(repos.schedule().change_session(&moved.session)?)?;
    of_session(&place.session, &moved.session, repos, ask)?;
    let session = moved.session.id;
    let event = DomainEvent::SessionChanged { session };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// The pass that paid must be good on the new day too.
fn check_pass(row: &BookingRow, moved: &Place, repos: &dyn Repos) -> Result<(), Stop> {
    let Some(held) = repos.passes().used_by(&row.id)? else {
        return Ok(());
    };
    if own_order_of(&row.id, repos)?.is_some() {
        // Its pass is for this booking alone, on whatever day that is.
        return Ok(());
    }
    let pass = repos.passes().get(&held.pass)?;
    let pass = pass.ok_or(ProblemCode::NotFound)?;
    let session = moved.facts();
    let is_stopped = pass.facts.stopped;
    let settled = PassFacts {
        stopped: false,
        ..with_use_back(&pass.facts, &held)?
    };
    match settled.use_for(&session.cover, session.uses) {
        Ok(_) if is_stopped => Err(ProblemCode::PassStopped.into()),
        Ok(_) => Ok(()),
        Err(_) => Err(ProblemCode::NoUsablePass.into()),
    }
}

impl Command for MoveAppointment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "move_appointment",
        path: "/api/v1/appointments/move",
        title: "Move my private session",
        description: "Moves a private session of the person who asks, or of someone they look after, to another free time, until the last moment to cancel for free. The visit that paid for it stays with it.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            booking_id: Id::example(1),
            starts_at: example_time(),
            instructor_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_booking(&self.booking_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = found(&self.booking_id, repos)?;
        on_behalf_of(Some(&row.person), repos, ask)?;
        let (place, option) = coming(&row, repos)?;
        let old = &place.session;
        if place.live.is_none() {
            return Err(ProblemCode::NotLive.into());
        }
        if ask.now > place.rules.booking.cancel_until(old.slot.starts_at) {
            return Err(ProblemCode::BookingClosed.into());
        }
        if option.way == Way::StaffOnly {
            return Err(ProblemCode::NotAllowed.into());
        }
        check_shown(self.instructor_id.as_ref(), repos)?;
        let with = instructor(self.instructor_id.as_ref(), &place)?;
        if old.slot.starts_at == self.starts_at && old.staging.instructor.as_ref() == Some(with) {
            return Ok(Done {});
        }
        let home = home(&option, at_home(&place.session), &row.person, (repos, ask))?;
        let search = Search {
            option: &option,
            studio: &place.studio,
            with: Some(with),
            client: Some(&row.person),
            own: Some(old),
            home: home.as_ref(),
        };
        let time = pick(&search, self.starts_at, repos, ask.now)?;
        let new = SessionRow {
            slot: time.slot,
            staging: staging(option.held_at, time.staff, time.room),
            ..old.clone()
        };
        move_to(new, &row, &place, repos, ask)
    }
}

impl Command for MoveAppointmentForClient {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "move_appointment_for_client",
        path: "/api/v1/appointments/move-for-client",
        title: "Move the private session of a client",
        description: "Moves a private session to any time at which the instructor and a room are free. The visit that paid for it stays with it. Instructors can move their own.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
            starts_at: example_time(),
            instructor_id: None,
            version: None,
        }
    }

    fn needs(&self) -> Need {
        let at = Scope::Studio(self.studio_id.clone());
        Need::AnyOf(vec![
            works_the_desk(&self.studio_id),
            Need::Can(Permission::ScheduleView, at),
        ])
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let about = about::in_session_of(&self.booking_id, &self.studio_id, repos)?;
        let calendar = self.instructor_id.as_ref().or(about.leads.first());
        Ok(About {
            calendar: calendar.cloned(),
            ..about
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = found(&self.booking_id, repos)?;
        Place::in_studio(&row.session, &self.studio_id, repos)?;
        let (place, option) = coming(&row, repos)?;
        leads_it(&place.session, ask)?;
        let with = instructor(self.instructor_id.as_ref(), &place)?;
        if place.session.staging.instructor.as_ref() != Some(with) {
            // Into the calendar of someone else.
            require(ask.actor, &works_the_desk(&self.studio_id))?;
        }
        if self
            .version
            .is_some_and(|version| version != place.session.version)
        {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let home = home(&option, at_home(&place.session), &row.person, (repos, ask))?;
        let search = Search {
            option: &option,
            studio: &place.studio,
            with: Some(with),
            client: Some(&row.person),
            own: Some(&place.session),
            home: home.as_ref(),
        };
        let new = SessionRow {
            slot: Slot::at(&place.studio.time_zone, self.starts_at, option.minutes),
            staging: staging(option.held_at, with.clone(), None),
            ..place.session.clone()
        };
        if new.slot.ends_at <= ask.now {
            return Err(ProblemCode::BookingClosed.into());
        }
        let new = at_any_time(&search, new, repos, ask.now)?;
        move_to(new, &row, &place, repos, ask)
    }
}
