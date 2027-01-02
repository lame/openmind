//! Clients say by themselves that they are there, from a tag or a code at the desk.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::bookings::{
    ArrivalStep, ArrivingFor, CheckMyselfIn, GetMyArrival, MyArrival, Payment,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Need;
use openmind_core::booking::policy::OwnCheckIn;
use openmind_core::booking::{Attendance, BookingState, OwnCheckInTime};
use openmind_core::id::{Id, Person};
use openmind_core::money::Cents;
use openmind_core::schedule::{SessionState, Slot};
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, VisitRow};
use openmind_ports::repos::places::{StudioRow, StudioRules};
use openmind_ports::repos::schedule::SessionRow;

use super::cancel::found;
use super::desk::came;
use super::lists::{MOST_COMING, paid_from, payment};
use super::{Place, Sellers};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::deposits::{deposit_of, rest_after_deposit};
use crate::family::on_behalf_of;
use crate::plan::{Setting, setting, when};

/// They come to the studio for it, and not to a screen or to the client's own home.
fn is_held_here(row: &BookingRow, session: &SessionRow) -> bool {
    let is_at_home = session
        .private
        .as_ref()
        .is_some_and(|private| private.home.is_some());
    session.state == SessionState::Open && row.mode == Attendance::InPerson && !is_at_home
}

/// Nothing for a booking without a place. Whoever was marked as missing talks to the desk.
fn step_of(state: BookingState, slot: &Slot, now: Timestamp) -> Option<ArrivalStep> {
    let time = OwnCheckInTime::of(slot.starts_at, slot.ends_at);
    match state {
        BookingState::Attended => Some(ArrivalStep::Here),
        BookingState::Booked if time.is_now(now) => Some(ArrivalStep::Open),
        BookingState::Booked if now < time.opens_at => Some(ArrivalStep::Early),
        BookingState::Booked => Some(ArrivalStep::Late),
        BookingState::Held
        | BookingState::Waitlisted
        | BookingState::Offered
        | BookingState::Cancelled
        | BookingState::LateCancelled
        | BookingState::NoShow => None,
    }
}

/// Someone who may be coming, with their given name.
type Comer = (Id<Person>, String);

/// The caller, and those they may book for.
fn arriving(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<Comer>, Stop> {
    let caller = ask.person()?;
    let row = repos.directory().get(caller)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    let mut all = vec![(caller.clone(), row.details.name.given)];
    let others = repos.directory().dependents(caller)?.into_iter();
    let others = others.filter(|row| row.can_book);
    all.extend(others.map(|row| (row.dependent, row.name.given)));
    Ok(all)
}

/// A studio that lets people check themselves in, with what is the same for all of them.
struct Here<'a> {
    studio: StudioRow,
    today: Date,
    rules: StudioRules,
    sellers: Sellers,
    repos: &'a dyn Repos,
    now: Timestamp,
}

impl Here<'_> {
    fn is_near(&self, session: &SessionRow) -> bool {
        let slot = &session.slot;
        let opens_at = OwnCheckInTime::of(slot.starts_at, slot.ends_at).opens_at;
        // Close to midnight, it may begin on the next day.
        session.studio == self.studio.id && (slot.day == self.today || opens_at <= self.now)
    }

    fn one(&self, row: VisitRow, given_name: &str) -> Result<Option<ArrivingFor>, Stop> {
        let VisitRow {
            booking,
            session,
            payment: paid,
        } = row;
        if !self.is_near(&session) || !is_held_here(&booking, &session) {
            return Ok(None);
        }
        let (merchant, line) = self.sellers.of(&self.rules.merchant, &session)?;
        let step = step_of(booking.state, &session.slot, self.now);
        let Some(step) = step.filter(|_| merchant.live(line).is_some()) else {
            return Ok(None);
        };
        let slot = &session.slot;
        let payment = payment(&booking, paid);
        let unsigned = self.repos.forms().unsigned(&session.id, self.now)?;
        let to_pay = self.has_to_pay(&booking, &session, payment)?;
        Ok(Some(ArrivingFor {
            to_pay,
            form_missing: unsigned.contains(&booking.person),
            booking_id: booking.id,
            person_id: booking.person,
            given_name: given_name.to_owned(),
            step,
            opens_at: OwnCheckInTime::of(slot.starts_at, slot.ends_at).opens_at,
            when: when(slot),
            time_zone: self.studio.time_zone.name().to_owned(),
            service_id: session.service,
            appointment_option_id: session.private.map(|private| private.option),
        }))
    }

    fn has_to_pay(
        &self,
        row: &BookingRow,
        session: &SessionRow,
        payment: Payment,
    ) -> Result<bool, Stop> {
        let limit = self.rules.booking.cancel_until(session.slot.starts_at);
        if paid_from(session, payment, limit, self.now).is_some() {
            return Ok(false);
        }
        match payment {
            Payment::Open | Payment::Bill => Ok(true),
            Payment::Deposit => self.rest_is_owed(row, session),
            Payment::Pass | Payment::Order | Payment::NotNeeded => Ok(false),
        }
    }

    fn rest_is_owed(&self, row: &BookingRow, session: &SessionRow) -> Result<bool, Stop> {
        let Some(deposit) = deposit_of(&row.id, self.repos)? else {
            return Ok(false);
        };
        let place = Place::of(session.clone(), self.repos)?;
        let rest = rest_after_deposit(row, &place, &deposit, self.repos, self.now)?;
        Ok(rest > Cents::ZERO)
    }
}

impl Query for GetMyArrival {
    type Answer = MyArrival;
    const FACTS: Facts = Facts {
        name: "get_my_arrival",
        path: "/api/v1/me/arrival",
        title: "What I am here for",
        description: "What the person who asks, and those they may book for, have booked today in the studio where they stand, and whether they can check themselves in now.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyArrival, Stop> {
        let Setting { studio, today } = setting(&self.studio_id, repos, ask)?;
        let rules = repos.places().rules(&studio.id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        let studio_name = studio.name.clone();
        if rules.booking.own_check_in == OwnCheckIn::Off {
            return Ok(MyArrival {
                studio_name,
                is_on: false,
                items: Vec::new(),
            });
        }
        let here = Here {
            studio,
            today,
            rules,
            sellers: Sellers::read(repos)?,
            repos,
            now: ask.now,
        };
        let mut items = Vec::new();
        for (person, given_name) in arriving(repos, ask)? {
            for row in repos.bookings().coming(&person, ask.now, MOST_COMING)? {
                items.extend(here.one(row, &given_name)?);
            }
        }
        // Whoever comes at the same time stays in the order of the family.
        items.sort_by_key(|item| item.opens_at);
        Ok(MyArrival {
            studio_name,
            is_on: true,
            items,
        })
    }
}

impl Command for CheckMyselfIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "check_myself_in",
        path: "/api/v1/bookings/check-in",
        title: "Check myself in",
        description: "Notes that the person who asks, or someone they may book for, is in the studio. Only where the studio allows it, from half an hour before the start to a quarter of an hour after it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            booking_id: Id::example(1),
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
        let place = Place::read(&row.session, repos)?;
        let is_on = place.rules.booking.own_check_in == OwnCheckIn::On && place.live.is_some();
        if !is_on || !is_held_here(&row, &place.session) {
            return Err(ProblemCode::NotOpen.into());
        }
        match step_of(row.state, &place.session.slot, ask.now) {
            Some(ArrivalStep::Here) => Ok(Done {}),
            Some(ArrivalStep::Open) => {
                let row = came(row, &place, repos, ask)?;
                repos.bookings().note_own_check_in(&row.id, ask.now)?;
                Ok(Done {})
            }
            Some(ArrivalStep::Early | ArrivalStep::Late) | None => Err(ProblemCode::NotOpen.into()),
        }
    }
}
