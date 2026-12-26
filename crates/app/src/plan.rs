//! What a session and a series have in common: how something is held, and what it takes.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::schedule::{Plan, When};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Id, Room, Service, Studio};
use openmind_core::schedule::{Slot, slot};
use openmind_core::service::Delivery;
use openmind_core::studio::StudioState;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::schedule::{Resource, SessionRow, Staging, UsedBy};

use crate::action::{Ask, Refusal, Stop};
use crate::appointments::times::StandingNeeds;
use crate::form::Form;
use crate::places::MOST_PLACES;
use crate::services::{LONGEST_MINUTES, SHORTEST_MINUTES};

/// Where something is planned, and what day it is there.
pub struct Setting {
    pub studio: StudioRow,
    pub today: Date,
}

pub fn edits(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::ScheduleEdit, Scope::Studio(studio.clone()))
}

pub fn setting(id: &Id<Studio>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Setting, Stop> {
    let mut rows = repos.places().studios()?.into_iter();
    let studio = rows
        .find(|row| row.id == *id && row.state != StudioState::Closed)
        .ok_or(ProblemCode::NotFound)?;
    let today = studio.time_zone.day(ask.now);
    Ok(Setting { studio, today })
}

/// A plan that was read.
pub struct Planned {
    pub time: Time,
    pub minutes: u32,
    pub staging: Staging,
}

/// Reads a plan for something of this service. The answer counts only once the form has passed.
pub fn read_plan(
    form: &mut Form,
    plan: &Plan,
    service: &Id<Service>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<Planned, DbFault> {
    let time: Time = form.read("plan.time", &plan.time).unwrap_or_default();
    form.check(
        "plan.time",
        time.second() == 0 && time.subsec_nanosecond() == 0,
    );
    let fits = (SHORTEST_MINUTES..=LONGEST_MINUTES).contains(&plan.minutes);
    form.check("plan.minutes", fits);
    match delivery(service, repos)? {
        Some(delivery) => check_places(form, plan, delivery),
        None => form.check("service_id", false),
    }
    if let Some(room) = &plan.room_id {
        let most = room_for(room, studio, repos)?;
        form.check("plan.room_id", most.is_some());
        form.check(
            "plan.capacity",
            most.is_none_or(|most| plan.capacity <= most),
        );
    }
    if let Some(instructor) = &plan.instructor_id {
        let mut staff = repos.schedule().staff_of(studio)?.into_iter();
        let works_there = staff.any(|one| one.person == *instructor);
        form.check("plan.instructor_id", works_there);
    }
    Ok(Planned {
        time,
        minutes: plan.minutes,
        staging: Staging {
            room: plan.room_id.clone(),
            instructor: plan.instructor_id.clone(),
            capacity: plan.capacity,
            online_capacity: plan.online_capacity,
        },
    })
}

/// How people take part in something that has times of its own. `None` for anything else.
fn delivery(service: &Id<Service>, repos: &dyn Repos) -> Result<Option<Delivery>, DbFault> {
    let mut rows = repos.services().all()?.into_iter();
    let row = rows.find(|row| row.id == *service && row.kind.is_planned());
    Ok(row.map(|row| row.delivery))
}

/// Someone can come, and nobody is let in where nothing is held.
fn check_places(form: &mut Form, plan: &Plan, delivery: Delivery) {
    let in_room = if delivery.is_in_person() {
        MOST_PLACES
    } else {
        0
    };
    let online = if delivery.is_online() { MOST_PLACES } else { 0 };
    form.check("plan.capacity", plan.capacity <= in_room);
    form.check("plan.online_capacity", plan.online_capacity <= online);
    form.check(
        "plan.capacity",
        plan.capacity > 0 || plan.online_capacity > 0,
    );
}

/// How many fit in a room of the studio. `None` if it has no such room.
pub fn room_for(
    id: &Id<Room>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<Option<u32>, DbFault> {
    let mut rooms = repos.places().rooms()?.into_iter();
    let Some(room) = rooms.find(|room| room.id == *id) else {
        return Ok(None);
    };
    let mut locations = repos.places().locations()?.into_iter();
    let is_here =
        locations.any(|location| location.id == room.location && location.studio == *studio);
    Ok(is_here.then_some(room.capacity))
}

pub fn on_day(code: ProblemCode, day: Date) -> Refusal {
    let mut refusal: Refusal = code.into();
    let day = Param::Text(day.to_string());
    refusal.params.insert("day".to_owned(), day);
    refusal
}

pub fn slot_on(zone: &Zone, day: Date, time: Time, minutes: u32) -> Result<Slot, Refusal> {
    slot(zone, day, time, minutes).map_err(|_| on_day(ProblemCode::ClockChange, day))
}

/// Nothing else has its room or its instructor then.
pub fn check_free(session: &SessionRow, repos: &dyn Repos, now: Timestamp) -> Result<(), Stop> {
    let staging = &session.staging;
    let room = staging.room.as_ref();
    let room = room.map(|room| (Resource::Room(room), ProblemCode::RoomTaken));
    let person = staging.instructor.as_ref();
    let person = person.map(|person| (Resource::Person(person), ProblemCode::InstructorTaken));
    for (resource, code) in [room, person].into_iter().flatten() {
        let holder = repos
            .schedule()
            .holder(resource, session.needed(), &session.id, now)?;
        if holder.is_some() {
            return Err(on_day(code, session.slot.day).into());
        }
    }
    Ok(())
}

/// The same for a class that staff plan. Nobody's standing time is given away months ahead. What the
/// class held before, if there `was` one, it keeps.
pub fn check_free_for_class(
    session: &SessionRow,
    was: Option<&SessionRow>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(), Stop> {
    check_free(session, repos, now)?;
    let needs = StandingNeeds::of_staging(&session.staging, session.slot.day, repos)?;
    check_standing(session, was, &needs)
}

/// The part of it about standing times.
pub fn check_standing(
    session: &SessionRow,
    was: Option<&SessionRow>,
    needs: &StandingNeeds,
) -> Result<(), Stop> {
    let was = was.filter(|was| was.slot == session.slot);
    let was = was.map(|was| &was.staging);
    let room = session.staging.room.as_ref();
    let room = room.filter(|room| was.and_then(|was| was.room.as_ref()) != Some(room));
    let person = session.staging.instructor.as_ref();
    let person =
        person.filter(|person| was.and_then(|was| was.instructor.as_ref()) != Some(person));
    let room = room.map(|room| (Resource::Room(room), ProblemCode::RoomTaken));
    let person = person.map(|person| (Resource::Person(person), ProblemCode::InstructorTaken));
    for (resource, code) in [room, person].into_iter().flatten() {
        if needs.need(resource, session) {
            return Err(on_day(code, session.slot.day).into());
        }
    }
    Ok(())
}

pub fn check_unused(by: UsedBy<'_>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if repos.schedule().is_used(by, ask.now)? {
        return Err(ProblemCode::InUse.into());
    }
    Ok(())
}

pub fn clock(time: Time) -> String {
    time.strftime("%H:%M").to_string()
}

pub fn when(slot: &Slot) -> When {
    When {
        starts_at: slot.starts_at,
        ends_at: slot.ends_at,
        day: slot.day,
        time: clock(slot.time),
    }
}

pub fn told(time: Time, minutes: u32, staging: Staging) -> Plan {
    Plan {
        time: clock(time),
        minutes,
        capacity: staging.capacity,
        online_capacity: staging.online_capacity,
        room_id: staging.room,
        instructor_id: staging.instructor,
    }
}

pub fn example_plan() -> Plan {
    Plan {
        time: "09:30".to_owned(),
        minutes: 60,
        capacity: 12,
        online_capacity: 0,
        room_id: None,
        instructor_id: None,
    }
}
