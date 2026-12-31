//! Books a private session. The session, its place and the visit of a pass are made together, so of
//! two clients who take the same time one gets it and the other gets nothing.

use jiff::Timestamp;
use openmind_contract::appointments::{BookAppointment, BookAppointmentForClient};
use openmind_contract::bookings::BookingMade;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::appointment::{HeldAt, Way};
use openmind_core::booking::{AskedBy, BookingAsk, BookingState, IfFull, PayWish};
use openmind_core::id::{Id, Person, Room, Session};
use openmind_core::pass::Wish;
use openmind_core::schedule::{Changed, SessionState, Slot};
use openmind_ports::decide::About;
use openmind_ports::repos::bookings::{BookingRow, BookingSource};
use openmind_ports::repos::schedule::{Private, Resource, SessionRow, Staging};
use openmind_ports::repos::{DomainEvent, Repos};

use super::option;
use super::times::{Later, Search, check_shown, open_studio, pick, rooms_here, staff_here};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::booking::client::{made, wish};
use crate::booking::paying::check_not_too_many;
use crate::booking::waitlist::fill;
use crate::booking::{Guest, Place, book, is_over, works_the_desk};
use crate::due::due_now;
use crate::family::on_behalf_of;
use crate::fees::agree;
use crate::homes::home;
use crate::plan::{check_free, on_day, setting};

/// The time, and what it takes.
#[derive(Clone, Debug)]
pub struct Taken {
    pub slot: Slot,
    pub instructor: Id<Person>,
    pub room: Option<Id<Room>>,
}

pub fn staging(held_at: HeldAt, instructor: Id<Person>, room: Option<Id<Room>>) -> Staging {
    // One place: whoever the client brings comes with the client.
    let (capacity, online_capacity) = match held_at {
        HeldAt::Studio | HeldAt::Client => (1, 0),
        HeldAt::Online => (0, 1),
    };
    Staging {
        room,
        instructor: Some(instructor),
        capacity,
        online_capacity,
    }
}

pub fn session(search: &Search<'_>, taken: Taken, id: Id<Session>) -> SessionRow {
    let option = search.option;
    SessionRow {
        id,
        service: option.service.clone(),
        studio: search.studio.id.clone(),
        in_series: None,
        course: None,
        slot: taken.slot,
        staging: staging(option.held_at, taken.instructor, taken.room),
        private: Some(Private {
            option: option.id.clone(),
            around: search.around(),
            standing: None,
            home: search.home.map(|home| home.id.clone()),
        }),
        state: SessionState::Open,
        changed: Changed::default(),
        cancelled_reason: None,
        version: 1,
    }
}

/// Adds the session, for whoever is to come to it.
pub fn plan(row: SessionRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Place, Stop> {
    repos.schedule().add_session(&row)?;
    let session = row.id.clone();
    let event = DomainEvent::SessionPlanned { session };
    repos.events().add(&event, ask.actor, ask.now)?;
    Place::of(row, repos)
}

/// Plans the session, and books its place.
pub(super) fn begin(
    row: SessionRow,
    guest: &Guest<'_>,
    (by, pay): (AskedBy, PayWish),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let place = plan(row, repos, ask)?;
    place.check_ours()?;
    if by == AskedBy::Client && place.live.is_none() {
        return Err(ProblemCode::NotLive.into());
    }
    let wish = BookingAsk {
        by,
        mode: place.usual_mode(),
        pay,
        if_full: IfFull::Refuse,
    };
    let row = book(&place, guest, &wish, repos, ask)?;
    if row.state == BookingState::Held && due_now(&row, &place, repos, ask)?.is_none() {
        // It would be kept, and there is nothing to pay it with.
        return Err(ProblemCode::NoUsablePass.into());
    }
    Ok(row)
}

/// The same session, booked a moment ago. Whoever taps twice gets one.
fn booked_before(
    search: &Search<'_>,
    person: &Id<Person>,
    starts_at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<BookingRow>, Stop> {
    let coming = repos.bookings().coming(person, ask.now, MOST_COMING)?;
    let same = coming.into_iter().find(|visit| {
        let option = visit.session.private.as_ref().map(|one| &one.option);
        option == Some(&search.option.id)
            && visit.session.slot.starts_at == starts_at
            && visit.session.studio == search.studio.id
            && visit.booking.state.is_live()
            && visit
                .session
                .private
                .as_ref()
                .and_then(|one| one.home.as_ref())
                == search.home.map(|home| &home.id)
            && (search.with.is_none() || search.with == visit.session.staging.instructor.as_ref())
    });
    let Some(visit) = same else {
        return Ok(None);
    };
    if is_over(&visit.booking, ask.now) {
        // Nobody paid in time. The time is free again, also for whoever let it go.
        fill(&Place::of(visit.session, repos)?, repos, ask)?;
        return Ok(None);
    }
    Ok(Some(visit.booking))
}

/// A time that is kept is booked, if they have a pass for it by now.
fn pay_for(
    row: BookingRow,
    guest: &Guest<'_>,
    pay: PayWish,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let place = Place::read(&row.session, repos)?;
    if row.state != BookingState::Held || place.live.is_none() {
        return Ok(row);
    }
    let wish = BookingAsk {
        by: AskedBy::Client,
        mode: row.mode,
        pay,
        if_full: IfFull::Refuse,
    };
    book(&place, guest, &wish, repos, ask)
}

const MOST_COMING: u32 = 200;

impl Command for BookAppointment {
    type Done = BookingMade;
    const FACTS: Facts = Facts {
        name: "book_appointment",
        path: "/api/v1/appointments/book",
        title: "Book a private session",
        description: "Books a free time for the person who asks, or for someone they look after, and takes the visit from a pass. A time that someone else took meanwhile is refused, with the closest ones that are free. Where it is paid at booking, whoever has no pass gets the state `held`: the time is kept for ten minutes. Then `start_checkout` with this `booking_id` and no lines pays what is due, and books it.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            appointment_option_id: Id::example(1),
            starts_at: example_time(),
            instructor_id: None,
            person_id: None,
            pass_id: None,
            client_place_id: None,
            agrees_to_fees: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingMade, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let studio = open_studio(&self.studio_id, repos, ask)?;
        let option = option(&self.appointment_option_id, repos)?;
        if option.way == Way::StaffOnly {
            return Err(ProblemCode::NotFound.into());
        }
        check_shown(self.instructor_id.as_ref(), repos)?;
        let home = home(
            &option,
            self.client_place_id.as_ref(),
            &person,
            (repos, ask),
        )?;
        let search = Search {
            option: &option,
            studio: &studio,
            with: self.instructor_id.as_ref(),
            client: Some(&person),
            own: None,
            home: home.as_ref(),
        };
        let guest = Guest {
            person: &person,
            source: BookingSource::Client,
            by: None,
        };
        let how = (AskedBy::Client, wish(self.pass_id.as_ref()));
        if let Some(row) = booked_before(&search, &person, self.starts_at, repos, ask)? {
            agree(&row.id, self.agrees_to_fees.as_ref(), repos, ask)?;
            return Ok(made(pay_for(row, &guest, how.1, repos, ask)?));
        }
        let time = pick(&search, self.starts_at, repos, ask.now)?;
        let taken = Taken {
            slot: time.slot,
            instructor: time.staff,
            room: time.room,
        };
        let row = session(&search, taken, ask.new_id()?);
        let row = begin(row, &guest, how, repos, ask)?;
        check_not_too_many(&row, repos, ask)?;
        agree(&row.id, self.agrees_to_fees.as_ref(), repos, ask)?;
        Ok(made(row))
    }
}

pub fn example_time() -> Timestamp {
    // Tuesday 5 January 2027, ten in the morning in New York.
    Timestamp::constant(1_799_161_200, 0)
}

/// A session at a time that staff chose, in the first of its rooms that is free then.
pub fn at_any_time(
    search: &Search<'_>,
    row: SessionRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<SessionRow, Stop> {
    if staff_here(search, repos)?.is_empty() {
        return Err(Refusal::wrong("instructor_id").into());
    }
    let mut row = row;
    let later = Later::around(&row, search.studio, repos)?;
    if !search.option.rooms.is_empty() {
        let rooms = rooms_here(search, repos)?;
        // The last one, if none is free. The check below then says so.
        row.staging.room = rooms.last().cloned();
        if rooms.is_empty() {
            return Err(Refusal::wrong("appointment_option_id").into());
        }
        for room in rooms {
            let resource = Resource::Room(&room);
            let holder = repos
                .schedule()
                .holder(resource, row.needed(), &row.id, now)?;
            if holder.is_none() && !later.needs(resource, row.needed()) {
                row.staging.room = Some(room);
                break;
            }
        }
    }
    check_free(&row, repos, now)?;
    let room = row.staging.room.as_ref().map(Resource::Room);
    if room.is_some_and(|room| later.needs(room, row.needed())) {
        return Err(on_day(ProblemCode::RoomTaken, row.slot.day).into());
    }
    let person = row.staging.instructor.as_ref().map(Resource::Person);
    if person.is_some_and(|person| later.needs(person, row.needed())) {
        return Err(on_day(ProblemCode::InstructorTaken, row.slot.day).into());
    }
    Ok(row)
}

impl Command for BookAppointmentForClient {
    type Done = BookingMade;
    const FACTS: Facts = Facts {
        name: "book_appointment_for_client",
        path: "/api/v1/appointments/book-for-client",
        title: "Book a private session for a client",
        description: "Books any time at which the instructor and a room are free, also outside the usual hours and without notice. It takes the visit from a pass of the client. Without one they pay at the session. Instructors can do it for their own sessions.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            appointment_option_id: Id::example(1),
            starts_at: example_time(),
            instructor_id: Id::example(1),
            person_id: Id::example(1),
            pass_id: None,
            pays_at_desk: false,
            client_place_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::AnyOf(vec![
            works_the_desk(&self.studio_id),
            Need::Own(self.instructor_id.clone()),
        ])
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingMade, Stop> {
        let studio = setting(&self.studio_id, repos, ask)?.studio;
        let option = option(&self.appointment_option_id, repos)?;
        let at = self.client_place_id.as_ref();
        let home = home(&option, at, &self.person_id, (repos, ask))?;
        let search = Search {
            option: &option,
            studio: &studio,
            with: Some(&self.instructor_id),
            client: Some(&self.person_id),
            own: None,
            home: home.as_ref(),
        };
        let taken = Taken {
            slot: Slot::at(&studio.time_zone, self.starts_at, option.minutes),
            instructor: self.instructor_id.clone(),
            room: None,
        };
        let row = session(&search, taken, ask.new_id()?);
        let row = at_any_time(&search, row, repos, ask.now)?;
        let pay = match &self.pass_id {
            _ if self.pays_at_desk => PayWish::AtDesk,
            Some(pass) => PayWish::Pass(Wish::This(pass.clone())),
            None => PayWish::PassOrDesk,
        };
        let guest = Guest {
            person: &self.person_id,
            source: BookingSource::Staff,
            by: None,
        };
        Ok(made(begin(row, &guest, (AskedBy::Staff, pay), repos, ask)?))
    }
}
