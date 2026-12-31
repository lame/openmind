//! Asking for a time, for whoever cannot take one by themselves. The studio answers with a time that
//! is kept for a day, and the client's yes books it.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::bookings::BookingMade;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::requests::{
    AcceptOffer, AnswerRequest, AppointmentRequested, ListMyRequests, ListOpenRequests,
    OfferedTime, OpenRequest, OpenRequests, RequestAnswer, RequestAppointment, RequestInfo,
    Requests, WithdrawRequest,
};
use openmind_core::access::{ApiScope, Need, Scope};
use openmind_core::appointment::request::{RequestState, offer_ends, request_ends};
use openmind_core::appointment::{HeldAt, Way};
use openmind_core::booking::AskedBy;
use openmind_core::id::{AppointmentRequest, Id, Person};
use openmind_core::schedule::Slot;
use openmind_ports::decide::About;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::bookings::BookingSource;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::requests::{Offer, RequestRow};
use openmind_ports::repos::schedule::{Resource, SessionRow};
use openmind_ports::repos::{DomainEvent, Repos};

use super::book::{Taken, at_any_time, begin, example_time, session};
use super::option;
use super::times::{Search, check_shown, open_studio, staff_here};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::booking::client::{made, wish};
use crate::booking::paying;
use crate::booking::{Guest, sees_who_comes, works_the_desk};
use crate::family::on_behalf_of;
use crate::form::{Form, too_many};
use crate::homes::home;
use crate::instructors::shown_instructors;
use crate::plan::{check_free, setting, when};
use crate::run::require;
use crate::telling;

const MOST_TIMES: usize = 5;
const LONGEST_MESSAGE: usize = 1000;
/// As far ahead as anyone can be booked.
const AHEAD: SignedDuration = SignedDuration::from_hours(365 * 24);
const MOST_SHOWN: u32 = 50;
const MOST_A_DAY: u32 = 20;
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// After that nobody answers it any more.
const STAYS_OPEN: SignedDuration = SignedDuration::from_hours(30 * 24);

fn found(id: &Id<AppointmentRequest>, repos: &dyn Repos) -> Result<RequestRow, Stop> {
    let row = repos.requests().request(id)?;
    row.ok_or_else(|| ProblemCode::NotFound.into())
}

/// Its version goes up, so an answer to what was before is noticed.
fn keep(row: RequestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let version = row.version.saturating_add(1);
    let row = RequestRow { version, ..row };
    repos.requests().keep(&row)?;
    let event = DomainEvent::RequestMoved {
        request: row.id.clone(),
        to: row.state,
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    telling::requests::of_request(&row, repos, ask)
}

/// What the infos are told with.
struct Told {
    studios: Vec<StudioRow>,
    /// `None` for staff, who see everyone.
    shown: Option<BTreeSet<Id<Person>>>,
    now: Timestamp,
}

impl Told {
    fn info(&self, row: RequestRow) -> RequestInfo {
        let state = row.state.by(self.now, row.expires_at);
        let is_shown = |person: &Id<Person>| {
            let shown = self.shown.as_ref();
            shown.is_none_or(|shown| shown.contains(person))
        };
        let offer = row.offer.filter(|_| state == RequestState::Offered);
        let studio = self.studios.iter().find(|studio| studio.id == row.studio);
        let offer = offer.zip(studio).map(|(offer, studio)| {
            let slot = Slot::at(&studio.time_zone, offer.starts_at, offer.minutes);
            OfferedTime {
                when: when(&slot),
                time_zone: studio.time_zone.name().to_owned(),
                instructor_id: Some(offer.instructor).filter(is_shown),
            }
        });
        RequestInfo {
            request_id: row.id,
            studio_id: row.studio,
            appointment_option_id: row.option,
            instructor_id: row.instructor.filter(is_shown),
            client_place_id: row.home,
            times: row.times,
            message: row.message,
            state,
            offer,
            note: row.note,
            asked_at: row.created_at,
            expires_at: row.expires_at,
            version: row.version,
        }
    }
}

/// Someone who asks and takes back all day long has to stop at some point.
fn check_not_too_many(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let since = ask.now.saturating_sub(DAY).unwrap_or(ask.now);
    if repos.requests().asked_since(person, since)? >= MOST_A_DAY {
        return Err(too_many(DAY));
    }
    Ok(())
}

/// The message, once all of it can be asked.
fn message(asked: &RequestAppointment, ask: &Ask<'_>) -> Result<String, Stop> {
    let mut form = Form::default();
    let message = form.lines("message", &asked.message, LONGEST_MESSAGE);
    if asked.times.is_empty() {
        form.must_be_there("message", &message);
    }
    let can_be = |time: &Timestamp| can_begin(*time, ask);
    let fits = asked.times.len() <= MOST_TIMES && asked.times.iter().all(can_be);
    form.check("times", fits);
    form.finish()?;
    Ok(message)
}

fn can_begin(time: Timestamp, ask: &Ask<'_>) -> bool {
    let last = ask.now.saturating_add(AHEAD).unwrap_or(ask.now);
    time > ask.now && time <= last
}

/// Whether this can be asked for here, with this person.
fn check_offered(
    asked: &RequestAppointment,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let studio = open_studio(&asked.studio_id, repos, ask)?;
    let option = option(&asked.appointment_option_id, repos)?;
    check_shown(asked.instructor_id.as_ref(), repos)?;
    let home = home(
        &option,
        asked.client_place_id.as_ref(),
        person,
        (repos, ask),
    )?;
    let search = Search {
        option: &option,
        studio: &studio,
        with: asked.instructor_id.as_ref(),
        client: Some(person),
        own: None,
        home: home.as_ref(),
    };
    if option.way == Way::StaffOnly || staff_here(&search, repos)?.is_empty() {
        return Err(ProblemCode::NotFound.into());
    }
    Ok(())
}

impl Command for RequestAppointment {
    type Done = AppointmentRequested;
    const FACTS: Facts = Facts {
        name: "request_appointment",
        path: "/api/v1/appointments/requests/create",
        title: "Ask for a private session",
        description: "Asks the studio for a time, for the person who asks or for someone they look after. It holds nothing. The studio answers with a time that is kept for a day. Asking again for the same thing replaces what was asked before.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            appointment_option_id: Id::example(1),
            instructor_id: None,
            person_id: None,
            times: vec![example_time()],
            message: String::new(),
            client_place_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AppointmentRequested, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        check_offered(self, &person, repos, ask)?;
        let message = message(self, ask)?;
        let before =
            repos
                .requests()
                .open_request(&person, &self.appointment_option_id, &self.studio_id)?;
        if let Some(row) = &before {
            match row.state.by(ask.now, row.expires_at) {
                RequestState::Offered => return Err(ProblemCode::AlreadyThere.into()),
                RequestState::New
                    if row.instructor == self.instructor_id
                        && row.times == self.times
                        && row.message == message
                        && row.home == self.client_place_id =>
                {
                    return Ok(asked(row));
                }
                RequestState::New
                | RequestState::Agreed
                | RequestState::Declined
                | RequestState::Withdrawn
                | RequestState::Expired => repos.requests().let_go(&row.id)?,
            }
        }
        let (id, version) = if let Some(row) = before {
            (row.id, row.version)
        } else {
            check_not_too_many(&person, repos, ask)?;
            (ask.new_id()?, 0)
        };
        let row = RequestRow {
            id,
            version,
            option: self.appointment_option_id.clone(),
            person,
            studio: self.studio_id.clone(),
            instructor: self.instructor_id.clone(),
            home: self.client_place_id.clone(),
            times: self.times.clone(),
            message,
            state: RequestState::New,
            offer: None,
            note: String::new(),
            session: None,
            created_at: ask.now,
            expires_at: request_ends(ask.now, &self.times),
        };
        let done = asked(&row);
        keep(row, repos, ask)?;
        Ok(done)
    }
}

fn asked(row: &RequestRow) -> AppointmentRequested {
    AppointmentRequested {
        request_id: row.id.clone(),
        expires_at: row.expires_at,
    }
}

impl Query for ListMyRequests {
    type Answer = Requests;
    const FACTS: Facts = Facts {
        name: "list_my_requests",
        path: "/api/v1/me/requests",
        title: "What I asked for",
        description: "The private sessions that the person who asks, or someone they look after, asked for, with what the studio offers.",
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Requests, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let told = Told {
            studios: repos.places().studios()?,
            shown: Some(shown_instructors(repos)?),
            now: ask.now,
        };
        let rows = repos.requests().requests_of(&person, MOST_SHOWN)?;
        let items = rows.into_iter().map(|row| told.info(row));
        Ok(Requests {
            items: items.collect(),
        })
    }
}

fn at_the_desk(row: &RequestRow, ask: &Ask<'_>) -> bool {
    require(ask.actor, &works_the_desk(&row.studio)).is_ok()
}

/// Whether someone may answer it: whoever works the desk, and the instructor it is for. One that is
/// for anyone is for everyone who gives such a session. While a time is offered, it is for whoever
/// it is offered with.
fn is_for(row: &RequestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    if at_the_desk(row, ask) {
        return Ok(true);
    }
    let Ok(me) = ask.person() else {
        return Ok(false);
    };
    Ok(who_answers(row, repos, ask)?.contains(me))
}

/// The instructors it is for.
fn who_answers(
    row: &RequestRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<Id<Person>>, Stop> {
    let offer = row.offer.as_ref();
    let is_offered = row.state.by(ask.now, row.expires_at) == RequestState::Offered;
    let offered = offer.filter(|_| is_offered).map(|offer| &offer.instructor);
    if let Some(instructor) = offered.or(row.instructor.as_ref()) {
        return Ok(vec![instructor.clone()]);
    }
    let option = repos.appointments().option(&row.option)?;
    let staff = option.into_iter().flat_map(|option| option.staff);
    Ok(staff.map(|one| one.person_id).collect())
}

impl Query for ListOpenRequests {
    type Answer = OpenRequests;
    const FACTS: Facts = Facts {
        name: "list_open_requests",
        path: "/api/v1/appointments/requests",
        title: "Requests to answer",
        description: "What clients of a studio asked for in the last 30 days and is not settled. Instructors see what is for them, or for anyone who gives that session.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OpenRequests, Stop> {
        let told = Told {
            studios: repos.places().studios()?,
            shown: None,
            now: ask.now,
        };
        let since = ask.now.saturating_sub(STAYS_OPEN).unwrap_or(ask.now);
        let mut items = Vec::new();
        for (row, name) in repos.requests().unsettled(&self.studio_id, since)? {
            if is_for(&row, repos, ask)? {
                items.push(OpenRequest {
                    person_id: row.person.clone(),
                    given_name: name.given,
                    family_name: name.family,
                    request: told.info(row),
                });
            }
        }
        Ok(OpenRequests { items })
    }
}

/// The session as it would be, at a time and in a room that are free.
fn planned(
    row: &RequestRow,
    (option, studio): (&OptionRow, &StudioRow),
    (starts_at, instructor): (Timestamp, &Id<Person>),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SessionRow, Stop> {
    let home = home(option, row.home.as_ref(), &row.person, (repos, ask))?;
    let search = Search {
        option,
        studio,
        with: Some(instructor),
        client: Some(&row.person),
        own: None,
        home: home.as_ref(),
    };
    let taken = Taken {
        slot: Slot::at(&studio.time_zone, starts_at, option.minutes),
        instructor: instructor.clone(),
        room: None,
    };
    let session = session(&search, taken, ask.new_id()?);
    at_any_time(&search, session, repos, ask.now)
}

/// Finds a room, and keeps it and the instructor for the client.
fn offer(
    row: RequestRow,
    starts_at: Timestamp,
    instructor: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RequestRow, Stop> {
    if !can_begin(starts_at, ask) {
        return Err(Refusal::wrong("answer.starts_at").into());
    }
    if !at_the_desk(&row, ask) {
        // Only into their own calendar.
        require(ask.actor, &Need::Own(instructor.clone()))?;
    }
    let is_here = repos.directory().get(&row.person)?;
    if is_here.is_none_or(|person| person.presence != Presence::Active) {
        return Err(ProblemCode::NotFound.into());
    }
    let studio = setting(&row.studio, repos, ask)?.studio;
    let option = option(&row.option, repos)?;
    if (option.held_at == HeldAt::Client) != row.home.is_some() {
        // The option changed its place since. The client has to ask again.
        return Err(ProblemCode::NotOpen.into());
    }
    let planned = planned(
        &row,
        (&option, &studio),
        (starts_at, instructor),
        repos,
        ask,
    )?;
    let until = offer_ends(ask.now, starts_at);
    let room = planned.staging.room.clone();
    let takes = [
        room.as_ref().map(Resource::Room),
        Some(Resource::Person(instructor)),
    ];
    for resource in takes.into_iter().flatten() {
        let needed = planned.needed();
        repos.requests().hold(&row.id, resource, needed, until)?;
    }
    Ok(RequestRow {
        state: RequestState::Offered,
        offer: Some(Offer {
            starts_at,
            minutes: option.minutes,
            instructor: instructor.clone(),
            room,
        }),
        expires_at: until,
        ..row
    })
}

impl Command for AnswerRequest {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "answer_request",
        path: "/api/v1/appointments/requests/answer",
        title: "Answer a request",
        description: "Offers a client the time for a private session, or says that there is none. Only the desk can say no to a request that is for anyone. The time is kept for a day, and the client's yes books it. A new answer replaces the last one. Instructors can offer their own times.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            request_id: Id::example(1),
            answer: RequestAnswer::Offer {
                starts_at: example_time(),
                instructor_id: Id::example(1),
            },
            note: String::new(),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.requests().request(&self.request_id)?;
        let row = row.filter(|row| row.studio == self.studio_id);
        let calendar = match &self.answer {
            RequestAnswer::Offer { instructor_id, .. } => Some(instructor_id.clone()),
            RequestAnswer::Decline => row.as_ref().and_then(|row| row.instructor.clone()),
        };
        let leads = match &row {
            Some(row) => who_answers(row, repos, ask)?,
            None => Vec::new(),
        };
        Ok(About {
            leads,
            calendar,
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = found(&self.request_id, repos)?;
        if row.studio != self.studio_id || !is_for(&row, repos, ask)? {
            return Err(ProblemCode::NotFound.into());
        }
        if !row.state.can_be_answered() {
            return Err(ProblemCode::WrongMoment.into());
        }
        let is_mine = row.instructor.as_ref() == ask.person().ok();
        if self.answer == RequestAnswer::Decline && !is_mine {
            // For anyone: another instructor may have a time.
            require(ask.actor, &works_the_desk(&row.studio))?;
        }
        let mut form = Form::default();
        let note = form.lines("note", &self.note, LONGEST_MESSAGE);
        form.finish()?;
        repos.requests().let_go(&row.id)?;
        let row = RequestRow { note, ..row };
        let row = match &self.answer {
            RequestAnswer::Offer {
                starts_at,
                instructor_id,
            } => offer(row, *starts_at, instructor_id, repos, ask)?,
            RequestAnswer::Decline => RequestRow {
                state: RequestState::Declined,
                offer: None,
                ..row
            },
        };
        keep(row, repos, ask)?;
        Ok(Done {})
    }
}

/// What staff would have to put right is nothing to a client: the time is not there any more.
fn gone(stop: Stop) -> Stop {
    match stop {
        Stop::Refused(_) | Stop::RefusedAndNoted(_) => ProblemCode::TimeTaken.into(),
        Stop::Db(fault) => Stop::Db(fault),
    }
}

/// The session in the room and with the instructor that were kept for it. A series that was planned
/// since then takes neither.
fn kept_for(
    row: &RequestRow,
    offer: &Offer,
    (option, studio): (&OptionRow, &StudioRow),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SessionRow, Stop> {
    let home = home(option, row.home.as_ref(), &row.person, (repos, ask))?;
    let search = Search {
        option,
        studio,
        with: Some(&offer.instructor),
        client: Some(&row.person),
        own: None,
        home: home.as_ref(),
    };
    if staff_here(&search, repos)?.is_empty() {
        return Err(ProblemCode::TimeTaken.into());
    }
    let taken = Taken {
        slot: Slot::at(&studio.time_zone, offer.starts_at, offer.minutes),
        instructor: offer.instructor.clone(),
        room: offer.room.clone(),
    };
    let session = session(&search, taken, ask.new_id()?);
    check_free(&session, repos, ask.now)?;
    Ok(session)
}

impl Command for AcceptOffer {
    type Done = BookingMade;
    const FACTS: Facts = Facts {
        name: "accept_offer",
        path: "/api/v1/appointments/requests/accept",
        title: "Take the offered time",
        description: "Books the time that the studio offered, and takes the visit from a pass. Without one it is kept for ten minutes, as `book_appointment` says.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            request_id: Id::example(1),
            version: 2,
            pass_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.requests().request(&self.request_id)?;
        about::of_owner(row.map(|row| row.person), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingMade, Stop> {
        let row = found(&self.request_id, repos)?;
        on_behalf_of(Some(&row.person), repos, ask)?;
        if row.home.is_some() && ask.is_from_elsewhere() {
            return Err(ask.on_our_pages("/bookings"));
        }
        let state = row.state.by(ask.now, row.expires_at);
        let offer = row
            .offer
            .as_ref()
            .filter(|_| state == RequestState::Offered);
        let offer = offer.ok_or(ProblemCode::WrongMoment)?;
        if row.version != self.version {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        // What was kept for the client is now what the session takes.
        repos.requests().let_go(&row.id)?;
        let studio = open_studio(&row.studio, repos, ask)?;
        let option = option(&row.option, repos).map_err(gone)?;
        let session = kept_for(&row, offer, (&option, &studio), repos, ask).map_err(gone)?;
        let session_id = session.id.clone();
        let guest = Guest {
            person: &row.person,
            source: BookingSource::Client,
            by: None,
        };
        let how = (AskedBy::Client, wish(self.pass_id.as_ref()));
        let booking = begin(session, &guest, how, repos, ask)?;
        let row = RequestRow {
            state: RequestState::Agreed,
            session: Some(session_id),
            ..row
        };
        keep(row, repos, ask)?;
        paying::check_not_too_many(&booking, repos, ask)?;
        Ok(made(booking))
    }
}

impl Command for WithdrawRequest {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "withdraw_request",
        path: "/api/v1/appointments/requests/withdraw",
        title: "Take a request back",
        description: "Takes back what was asked for, or says no to the time that the studio offered.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            request_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.requests().request(&self.request_id)?;
        about::of_owner(row.map(|row| row.person), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = found(&self.request_id, repos)?;
        on_behalf_of(Some(&row.person), repos, ask)?;
        if row.state == RequestState::Withdrawn {
            return Ok(Done {});
        }
        if !row.state.can_be_answered() {
            return Err(ProblemCode::WrongMoment.into());
        }
        repos.requests().let_go(&row.id)?;
        let row = RequestRow {
            state: RequestState::Withdrawn,
            offer: None,
            ..row
        };
        keep(row, repos, ask)?;
        Ok(Done {})
    }
}
