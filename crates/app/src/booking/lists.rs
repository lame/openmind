//! Who comes to a session, and what a person has booked.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_contract::bookings::{
    Bookings, GetRoster, LateCost, ListClientBookings, ListMyBookings, Payment, Roster, RosterLine,
    Visit,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::appointment::Way;
use openmind_core::booking::{BookingState, can_check_in};
use openmind_core::business::Business;
use openmind_core::id::{Id, Person, Studio};
use openmind_core::schedule::SessionState;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, PaidWith, RosterRow, VisitRow};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::places::{StudioRow, StudioRules};
use openmind_ports::repos::schedule::SessionRow;

use super::change::has_place;
use super::{Place, Sellers, is_over, leads_it, sees_who_comes};
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::fees::{late_did_cost, waiting};
use crate::instructors::shown_instructors;
use crate::notes::{DAY, standing};
use crate::photos::{for_staff, looks_up};
use crate::plan::when;

pub(super) const MOST_COMING: u32 = 200;
const MOST_PAST: u32 = 50;

pub(super) fn payment(row: &BookingRow, paid: PaidWith) -> Payment {
    match (paid, row.state) {
        (PaidWith::Pass, _) => Payment::Pass,
        (PaidWith::Bill, _) => Payment::Bill,
        (PaidWith::Deposit, BookingState::Held | BookingState::Booked) => Payment::Deposit,
        // What was kept is all that they pay. Once they came, there is a bill for the rest, if any.
        (PaidWith::Order | PaidWith::Deposit, _) => Payment::Order,
        (PaidWith::Nothing, BookingState::Held | BookingState::Booked | BookingState::Attended) => {
            Payment::Open
        }
        (PaidWith::LetGo, _)
        | (
            PaidWith::Nothing,
            BookingState::Waitlisted
            | BookingState::Offered
            | BookingState::Cancelled
            | BookingState::LateCancelled
            | BookingState::NoShow,
        ) => Payment::NotNeeded,
    }
}

/// From when a visit of a standing time is taken from a pass, while it is not due yet.
pub(super) fn paid_from(
    session: &SessionRow,
    payment: Payment,
    limit: Timestamp,
    now: Timestamp,
) -> Option<Timestamp> {
    let is_standing = session
        .private
        .as_ref()
        .is_some_and(|private| private.standing.is_some());
    (is_standing && payment == Payment::Open && now <= limit).then_some(limit)
}

/// What is said of the people in a session, beside their bookings.
struct Beside {
    unsigned: BTreeSet<Id<Person>>,
    notes: BTreeMap<Id<Person>, Vec<String>>,
    /// The person who asks sees the photo of everyone, and not only of whom they teach.
    all_photos: bool,
}

/// The pinned notes that the person who asks may read. Whoever leads the session reads them until
/// a day after it.
fn pinned(
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BTreeMap<Id<Person>, Vec<String>>, Stop> {
    let ended = place.session.slot.ends_at;
    let leads = place.session.staging.instructor.as_ref() == Some(ask.person()?);
    let teaches_them = leads && ask.now.duration_since(ended) < DAY;
    let reader = standing(teaches_them, &Scope::Studio(place.studio.id.clone()), ask);
    let mut notes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for row in repos.notes().pinned(&place.session.id)? {
        if reader.may_read(row.audience, row.sensitive) {
            notes.entry(row.person).or_default().push(row.body);
        }
    }
    Ok(notes)
}

fn line(
    row: RosterRow,
    place: &Place,
    beside: &mut Beside,
    (repos, now): (&dyn Repos, Timestamp),
) -> Result<RosterLine, Stop> {
    let payment = payment(&row.booking, row.payment);
    let limit = place.cancel_until();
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
    Ok(RosterLine {
        photo: for_staff(
            &row.booking.person,
            row.photo
                .as_ref()
                .filter(|_| has_place || beside.all_photos),
        ),
        fee: waiting(&row.booking, place, repos)?,
        form_missing: has_place && beside.unsigned.contains(&row.booking.person),
        notes: beside
            .notes
            .remove(&row.booking.person)
            .filter(|_| has_place)
            .unwrap_or_default(),
        paid_from: paid_from(&place.session, payment, limit, now),
        payment,
        booking_id: row.booking.id,
        person_id: row.booking.person,
        given_name: row.name.given,
        family_name: row.name.family,
        attendance: row.booking.mode,
        state: row.booking.state,
        by_themselves: row.is_own_check_in,
        first_visit: row.is_first_visit,
    })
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

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::in_session(&self.session_id, &self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Roster, Stop> {
        let place = Place::in_studio(&self.session_id, &self.studio_id, repos)?;
        leads_it(&place.session, ask)?;
        let mut rows = repos.bookings().roster(&place.session.id)?;
        rows.retain(|row| !is_over(&row.booking, ask.now));
        // The order of the names stays, but for those who wait.
        rows.sort_by_key(|row| row.booking.waitlist_order);
        let mut beside = Beside {
            unsigned: repos.forms().unsigned(&place.session.id, ask.now)?,
            notes: pinned(&place, repos, ask)?,
            all_photos: looks_up(ask),
        };
        let items = rows
            .into_iter()
            .map(|row| line(row, &place, &mut beside, (repos, ask.now)));
        Ok(Roster {
            items: items.collect::<Result<_, Stop>>()?,
            check_in_open: can_check_in(&place.facts(), ask.now),
        })
    }
}

/// What a visit is told with.
pub(super) struct Known {
    studios: BTreeMap<Id<Studio>, (StudioRow, StudioRules)>,
    shown: BTreeSet<Id<Person>>,
    sellers: Sellers,
}

pub(super) fn known(repos: &dyn Repos) -> Result<Known, Stop> {
    let mut studios = BTreeMap::new();
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        studios.insert(studio.id.clone(), (studio, rules));
    }
    let shown = shown_instructors(repos)?;
    Ok(Known {
        studios,
        shown,
        sellers: Sellers::read(repos)?,
    })
}

/// What a client may move by themselves: `move_appointment` asks the same.
fn can_move(
    row: &VisitRow,
    limit: Timestamp,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<bool, DbFault> {
    let is_open = row.session.state == SessionState::Open;
    let is_kept = row.booking.state == BookingState::Booked && is_open && now <= limit;
    let Some(private) = row.session.private.as_ref().filter(|_| is_kept) else {
        return Ok(false);
    };
    let option = repos.appointments().option(&private.option)?;
    Ok(option.is_some_and(|option| option.way == Way::AtOnce))
}

/// What a client may change by themselves: `change_class` asks the same. Whoever joined a course has
/// a place in each of its classes.
fn can_change(
    row: &VisitRow,
    seller: (&MerchantRow, Option<Business>),
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<bool, DbFault> {
    let (merchant, line) = seller;
    let is_class = row.session.private.is_none() && row.session.state == SessionState::Open;
    let is_kept = row.booking.state == BookingState::Booked && now < row.session.slot.starts_at;
    match &row.session.course {
        _ if !is_class || !is_kept || merchant.live(line).is_none() => Ok(false),
        Some(run) => Ok(!repos.courses().is_enrolled(run, &row.booking.person)?),
        None => Ok(true),
    }
}

/// They have the place again, or had it, so what they had cancelled of it is told no more.
fn is_booked_again(late: &VisitRow, all: &[VisitRow]) -> bool {
    let at = |row: &VisitRow| {
        let private = row.session.private.as_ref();
        private.map(|private| (private.option.clone(), row.session.slot.starts_at))
    };
    late.booking.state == BookingState::LateCancelled
        && all.iter().any(|row| {
            has_place(row.booking.state)
                && (row.session.id == late.session.id
                    || (at(late).is_some() && at(row) == at(late)))
        })
}

/// A private session is cancelled with its last booking, and has no places then.
fn is_cancelled_by_studio(session: &SessionRow) -> bool {
    let places = session
        .staging
        .capacity
        .max(session.staging.online_capacity);
    session.state == SessionState::Cancelled && places > 0
}

fn late(
    row: &VisitRow,
    seller: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<LateCost>, Stop> {
    if row.booking.state != BookingState::LateCancelled {
        return Ok(None);
    }
    late_did_cost(&row.booking.id, seller, repos, ask).map(Some)
}

pub(super) fn visit(
    row: VisitRow,
    known: &Known,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Visit>, Stop> {
    let now = ask.now;
    let Some((studio, rules)) = known.studios.get(&row.session.studio) else {
        return Ok(None);
    };
    let cancel_until = rules.booking.cancel_until(row.session.slot.starts_at);
    let can_move = can_move(&row, cancel_until, repos, now)?;
    let seller = known.sellers.of(&rules.merchant, &row.session)?;
    let can_change = can_change(&row, seller, repos, now)?;
    let late = late(&row, seller.0, repos, ask)?;
    let payment = payment(&row.booking, row.payment);
    let session_cancelled = is_cancelled_by_studio(&row.session);
    let paid_from = paid_from(&row.session, payment, cancel_until, now);
    let instructor = row.session.staging.instructor;
    let private = row.session.private.as_ref();
    let home = private.and_then(|private| private.home.clone());
    let standing = private.and_then(|private| private.standing.clone());
    Ok(Some(Visit {
        payment,
        paid_from,
        can_move,
        can_change,
        late,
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
        session_cancelled,
        cancel_until,
    }))
}

fn bookings_of(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Bookings, Stop> {
    let known = known(repos)?;
    let told = |rows: Vec<VisitRow>| {
        let again: BTreeSet<_> = rows
            .iter()
            .filter(|row| is_booked_again(row, &rows))
            .map(|row| row.booking.id.clone())
            .collect();
        rows.into_iter()
            .filter(|row| !is_over(&row.booking, ask.now) && !again.contains(&row.booking.id))
            .filter_map(|row| visit(row, &known, repos, ask).transpose())
            .collect::<Result<_, Stop>>()
    };
    Ok(Bookings {
        coming: told(repos.bookings().coming(person, ask.now, MOST_COMING)?)?,
        past: told(repos.bookings().past(person, ask.now, MOST_PAST)?)?,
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

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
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
