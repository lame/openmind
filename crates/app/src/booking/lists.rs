//! Who comes to a session, and what a person has booked.

use std::collections::{BTreeMap, BTreeSet};

use openmind_contract::bookings::{
    Bookings, GetRoster, ListClientBookings, ListMyBookings, Payment, Roster, RosterLine, Visit,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::booking::{BookingState, can_check_in};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::schedule::SessionState;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, PaidWith, RosterRow, VisitRow};
use openmind_ports::repos::places::{StudioRow, StudioRules};

use super::{Place, is_over, leads_it, sees_who_comes};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::family::on_behalf_of;
use crate::instructors::shown_instructors;
use crate::plan::when;

const MOST_COMING: u32 = 200;
const MOST_PAST: u32 = 50;

fn payment(row: &BookingRow, paid: PaidWith) -> Payment {
    match (paid, row.state) {
        (PaidWith::Pass, _) => Payment::Pass,
        (PaidWith::Order, _) => Payment::Order,
        (PaidWith::Nothing, BookingState::Held | BookingState::Booked | BookingState::Attended) => {
            Payment::Open
        }
        (
            PaidWith::Nothing,
            BookingState::Waitlisted
            | BookingState::Offered
            | BookingState::Cancelled
            | BookingState::LateCancelled
            | BookingState::NoShow,
        ) => Payment::NotNeeded,
    }
}

fn line(row: RosterRow, unsigned: &BTreeSet<Id<Person>>) -> RosterLine {
    let has_place = match row.booking.state {
        BookingState::Held
        | BookingState::Booked
        | BookingState::Attended
        | BookingState::Offered => true,
        BookingState::Waitlisted
        | BookingState::Cancelled
        | BookingState::LateCancelled
        | BookingState::NoShow => false,
    };
    RosterLine {
        form_missing: has_place && unsigned.contains(&row.booking.person),
        payment: payment(&row.booking, row.payment),
        booking_id: row.booking.id,
        person_id: row.booking.person,
        given_name: row.name.given,
        family_name: row.name.family,
        attendance: row.booking.mode,
        state: row.booking.state,
        first_visit: row.is_first_visit,
    }
}

impl Query for GetRoster {
    type Answer = Roster;
    const FACTS: Facts = Facts {
        name: "get_roster",
        path: "/api/v1/desk/roster",
        title: "Who comes",
        description: "Everyone who has a place in a session, waits for one, or cancelled late. Instructors see that of their own sessions.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Roster, Stop> {
        let place = Place::in_studio(&self.session_id, &self.studio_id, repos)?;
        leads_it(&place, ask)?;
        let mut rows = repos.bookings().roster(&place.session.id)?;
        rows.retain(|row| !is_over(&row.booking, ask.now));
        // The order of the names stays, but for those who wait.
        rows.sort_by_key(|row| row.booking.waitlist_order);
        let unsigned = repos.forms().unsigned(&place.session.id, ask.now)?;
        let items = rows.into_iter().map(|row| line(row, &unsigned));
        Ok(Roster {
            items: items.collect(),
            check_in_open: can_check_in(&place.facts(), ask.now),
        })
    }
}

/// What a visit is told with.
struct Known {
    studios: BTreeMap<Id<Studio>, (StudioRow, StudioRules)>,
    shown: BTreeSet<Id<Person>>,
}

fn known(repos: &dyn Repos) -> Result<Known, Stop> {
    let mut studios = BTreeMap::new();
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        studios.insert(studio.id.clone(), (studio, rules));
    }
    let shown = shown_instructors(repos)?;
    Ok(Known { studios, shown })
}

fn visit(row: VisitRow, known: &Known) -> Option<Visit> {
    let instructor = row.session.staging.instructor;
    let (studio, rules) = known.studios.get(&row.session.studio)?;
    let private = row.session.private.as_ref();
    let home = private.and_then(|private| private.home.clone());
    let standing = private.and_then(|private| private.standing.clone());
    Some(Visit {
        payment: payment(&row.booking, row.payment),
        booking_id: row.booking.id,
        session_id: row.session.id,
        service_id: row.session.service,
        studio_id: row.session.studio,
        client_place_id: home,
        standing_id: standing.map(|standing| standing.id),
        appointment_option_id: row.session.private.map(|private| private.option),
        instructor_id: instructor.filter(|person| known.shown.contains(person)),
        when: when(&row.session.slot),
        time_zone: studio.time_zone.name().to_owned(),
        attendance: row.booking.mode,
        state: row.booking.state,
        kept_until: row.booking.runs_out_at,
        session_cancelled: row.session.state == SessionState::Cancelled,
        cancel_until: rules.booking.cancel_until(row.session.slot.starts_at),
    })
}

fn bookings_of(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Bookings, Stop> {
    let known = known(repos)?;
    let told = |rows: Vec<VisitRow>| {
        let rows = rows.into_iter();
        let still_counts = rows.filter(|row| !is_over(&row.booking, ask.now));
        still_counts.filter_map(|row| visit(row, &known)).collect()
    };
    Ok(Bookings {
        coming: told(repos.bookings().coming(person, ask.now, MOST_COMING)?),
        past: told(repos.bookings().past(person, ask.now, MOST_PAST)?),
    })
}

impl Query for ListMyBookings {
    type Answer = Bookings;
    const FACTS: Facts = Facts {
        name: "list_my_bookings",
        path: "/api/v1/me/bookings",
        title: "My bookings",
        description: "What the person who asks, or someone they look after, has booked or waits for, and their last visits.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Bookings, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        bookings_of(&person, repos, ask)
    }
}

impl Query for ListClientBookings {
    type Answer = Bookings;
    const FACTS: Facts = Facts {
        name: "list_client_bookings",
        path: "/api/v1/people/bookings",
        title: "The bookings of a client",
        description: "What one person has booked or waits for, and their last visits.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Bookings, Stop> {
        bookings_of(&self.person_id, repos, ask)
    }
}
