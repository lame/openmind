//! Single times: who can plan them, what they take, and who sees them.

use openmind_contract::instructors::{Instructors, ListStaff, SetInstructor, Staff};
use openmind_contract::places::{
    ArchiveRoom, ChangeStudio, CloseStudio, CreateLocation, CreateRoom, LocationCreated,
    RoomCreated,
};
use openmind_contract::problem::Param;
use openmind_contract::schedule::{
    CancelSession, ChangeSession, CreateSession, GetOfficeSchedule, GetSchedule, OfficeSchedule,
    OfficeSession, OpenSession, Plan, Schedule, SessionCreated,
};
use openmind_contract::services::{ArchiveService, CreateService, ServiceCreated};
use openmind_core::id::{Person, Room, Service, Session, Studio as StudioKind};
use openmind_core::service::{Delivery, ServiceKind};

use super::code;
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::instructors::ListInstructors;

/// Studio 1 with a class and a room for ten, where Bo teaches and Cy sits at the desk.
pub struct Classes {
    pub office: Office,
    pub service: Id<Service>,
    pub room: Id<Room>,
}

impl Classes {
    pub fn open() -> Self {
        let office = Office::open();
        for (person, role) in [(BO, Role::Instructor), (CY, Role::FrontDesk)] {
            assert!(office.give(ANA, person, role, Some(1)).is_ok());
        }
        let place: LocationCreated = read(office.act(ANA, &CreateLocation::example()));
        let room = CreateRoom {
            studio_id: id(1),
            location_id: place.location_id,
            name: "Big room".into(),
            capacity: 10.into(),
        };
        let room: RoomCreated = read(office.act(ANA, &room));
        let service: ServiceCreated = read(office.act(ANA, &CreateService::example()));
        Self {
            office,
            service: service.service_id,
            room: room.room_id,
        }
    }

    /// An hour for ten in the room, with Bo.
    pub fn plan(&self, time: &str) -> Plan {
        Plan {
            time: time.to_owned().into(),
            minutes: 60.into(),
            capacity: 10.into(),
            online_capacity: 0.into(),
            room_id: Some(self.room.clone()),
            instructor_id: Some(id(BO)),
        }
    }

    pub fn on(&self, day: &str, plan: Plan) -> CreateSession {
        CreateSession {
            studio_id: id(1),
            service_id: self.service.clone(),
            day: day.to_owned().into(),
            plan,
            draft: false,
        }
    }

    pub fn planned(&self, day: &str, time: &str) -> Id<Session> {
        let made: SessionCreated = read(self.office.act(ANA, &self.on(day, self.plan(time))));
        made.session_id
    }

    pub fn all(&self, from: &str, to: &str) -> Vec<OfficeSession> {
        let asked = format!("studio_id={}&from={from}&to={to}", id::<StudioKind>(1));
        let schedule: OfficeSchedule =
            read(self.office.ask::<GetOfficeSchedule>(CY, pairs(&asked)));
        schedule.items
    }

    pub fn public(&self, more: &str) -> Schedule {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&from=2027-01-04&to=2027-01-10{more}");
        read(self.office.ask::<GetSchedule>(4, pairs(&asked)))
    }
}

pub fn pairs(text: &str) -> Sent<'_> {
    Sent {
        input: Input::Pairs(text),
        idempotency_key: None,
    }
}

/// The code, and the day it is about.
pub fn day_of(outcome: Outcome) -> (ProblemCode, String) {
    let problem = outcome.unwrap_err().problem;
    let day = match &problem.params["day"] {
        Param::Text(day) => day.clone(),
        Param::Number(number) => number.to_string(),
    };
    (problem.code, day)
}

pub fn change(session: Id<Session>, day: &str, plan: Plan, version: u32) -> ChangeSession {
    ChangeSession {
        studio_id: id(1),
        session_id: session,
        day: day.to_owned().into(),
        plan,
        version,
    }
}

pub fn cancel(session: Id<Session>) -> CancelSession {
    CancelSession {
        studio_id: id(1),
        session_id: session,
        reason: "Storm".into(),
    }
}

/// So that whoever cancels one knows whether they have to tell people themselves.
#[test]
fn staff_see_whether_clients_get_an_email_about_it() {
    let mut classes = Classes::open();
    classes.planned("2027-01-06", "09:30");
    let told = |classes: &Classes| classes.all("2027-01-06", "2027-01-06")[0].clients_are_told;
    assert!(!told(&classes), "nobody hears anything before it is live");
    let studio = &classes.office.studio;
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 0");
    assert!(told(&classes));
    classes.office.now = "2027-01-06T20:00:00Z".parse().unwrap();
    assert!(!told(&classes), "it is over");
}

#[test]
fn a_time_is_on_the_studios_clock_and_everyone_sees_it() {
    let classes = Classes::open();
    classes.planned("2027-01-06", "09:30");
    let seen = classes.public("");
    assert_eq!(seen.time_zone, "America/New_York");
    let one = &seen.items[0];
    assert_eq!(one.when.starts_at.to_string(), "2027-01-06T14:30:00Z");
    assert_eq!(one.when.ends_at.to_string(), "2027-01-06T15:30:00Z");
    assert_eq!(one.when.time, "09:30");
    assert_eq!(one.room.as_deref(), Some("Big room"));
    assert_eq!(one.instructor_id, None);
}

#[test]
fn an_instructor_is_public_only_once_the_company_shows_them() {
    let classes = Classes::open();
    classes.planned("2027-01-06", "09:30");
    let bo = format!("&instructor_id={}", id::<Person>(BO));
    assert_eq!(classes.public(&bo).items, []);
    let shown = SetInstructor {
        person_id: id(BO),
        ..SetInstructor::example()
    };
    let office = &classes.office;
    assert_eq!(code(office.act(BO, &shown)), Some(ProblemCode::NotAllowed));
    assert!(office.act(ANA, &shown).is_ok());
    assert_eq!(classes.public(&bo).items[0].instructor_id, Some(id(BO)));
    let hidden = SetInstructor {
        published: false,
        ..shown
    };
    assert!(office.act(ANA, &hidden).is_ok());
    assert_eq!(classes.public(&bo).items, []);
    let public: Instructors = read(office.look::<ListInstructors>(CY));
    assert_eq!(public.items, []);
}

#[test]
fn staff_of_a_studio_are_all_who_hold_a_role_there() {
    let classes = Classes::open();
    let asked = format!("studio_id={}", id::<StudioKind>(1));
    let staff: Staff = read(classes.office.ask::<ListStaff>(CY, pairs(&asked)));
    let names: Vec<_> = staff
        .items
        .iter()
        .map(|one| one.given_name.as_str())
        .collect();
    assert_eq!(names, ["Ana", "Bo", "Cy"]);
    let asked = format!("studio_id={}", id::<StudioKind>(11));
    let refused = classes.office.ask::<ListStaff>(CY, pairs(&asked));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_room_and_an_instructor_are_never_in_two_places() {
    let classes = Classes::open();
    let office = &classes.office;
    classes.planned("2027-01-06", "09:30");
    let taken = office.act(ANA, &classes.on("2027-01-06", classes.plan("10:29")));
    let day = "2027-01-06".to_owned();
    assert_eq!(day_of(taken), (ProblemCode::RoomTaken, day.clone()));
    let elsewhere = Plan {
        room_id: None,
        ..classes.plan("08:31")
    };
    let taken = office.act(ANA, &classes.on("2027-01-06", elsewhere));
    assert_eq!(day_of(taken), (ProblemCode::InstructorTaken, day));
    // One right after the other is fine.
    classes.planned("2027-01-06", "10:30");
    classes.planned("2027-01-06", "08:30");
}

#[test]
fn a_moved_or_cancelled_time_gives_its_room_back() {
    let classes = Classes::open();
    let office = &classes.office;
    let first = classes.planned("2027-01-06", "09:30");
    let moved = change(first.clone(), "2027-01-06", classes.plan("10:00"), 1);
    assert!(office.act(ANA, &moved).is_ok());
    let again = office.act(ANA, &moved);
    assert_eq!(code(again), Some(ProblemCode::ChangedMeanwhile));
    classes.planned("2027-01-06", "09:00");
    assert!(office.act(ANA, &cancel(first.clone())).is_ok());
    classes.planned("2027-01-06", "10:00");
    assert_eq!(
        code(office.act(ANA, &cancel(first))),
        Some(ProblemCode::NotOpen)
    );
    let seen = classes.public("").items;
    assert_eq!(seen.iter().filter(|one| one.cancelled).count(), 1);
    let all = classes.all("2027-01-06", "2027-01-06");
    let reasons = all.iter().filter_map(|one| one.cancelled_reason.as_deref());
    assert_eq!(reasons.collect::<Vec<_>>(), ["Storm"]);
}

#[test]
fn a_draft_is_for_staff_until_it_is_opened() {
    let classes = Classes::open();
    let draft = CreateSession {
        draft: true,
        ..classes.on("2027-01-06", classes.plan("09:30"))
    };
    let made: SessionCreated = read(classes.office.act(ANA, &draft));
    assert_eq!(classes.public("").items, []);
    assert_eq!(classes.all("2027-01-06", "2027-01-06").len(), 1);
    let open = OpenSession {
        studio_id: id(1),
        session_id: made.session_id,
    };
    assert!(classes.office.act(ANA, &open).is_ok());
    assert_eq!(classes.public("").items.len(), 1);
}

#[test]
fn a_plan_that_does_not_fit_is_refused_field_by_field() {
    let classes = Classes::open();
    let sent = |plan: Plan| {
        let outcome = classes.office.act(ANA, &classes.on("2027-01-06", plan));
        let fields = wrong(outcome).into_iter();
        fields.map(|(field, _)| field).collect::<Vec<_>>()
    };
    let good = classes.plan("09:30");
    let plan = |change: fn(&mut Plan)| {
        let mut plan = good.clone();
        change(&mut plan);
        sent(plan)
    };
    assert_eq!(plan(|it| it.time = "25:00".into()), ["plan.time"]);
    assert_eq!(plan(|it| it.time = "09:30:20".into()), ["plan.time"]);
    assert_eq!(plan(|it| it.minutes = 4.into()), ["plan.minutes"]);
    assert_eq!(plan(|it| it.capacity = 11.into()), ["plan.capacity"]);
    assert_eq!(plan(|it| it.capacity = 0.into()), ["plan.capacity"]);
    assert_eq!(
        plan(|it| it.online_capacity = 1.into()),
        ["plan.online_capacity"]
    );
    assert_eq!(plan(|it| it.room_id = Some(id(9))), ["plan.room_id"]);
    assert_eq!(
        plan(|it| it.instructor_id = Some(id(4))),
        ["plan.instructor_id"]
    );
}

#[test]
fn private_sessions_are_not_planned_as_classes() {
    let classes = Classes::open();
    let private = CreateService {
        kind: ServiceKind::Appointment,
        ..CreateService::example()
    };
    let private: ServiceCreated = read(classes.office.act(ANA, &private));
    let wanted = CreateSession {
        service_id: private.service_id,
        ..classes.on("2027-01-06", classes.plan("09:30"))
    };
    let refused = wrong(classes.office.act(ANA, &wanted));
    assert_eq!(refused, [("service_id".to_owned(), FieldCode::WrongForm)]);
}

#[test]
fn an_online_class_needs_no_room_and_lets_nobody_in() {
    let classes = Classes::open();
    let online = CreateService {
        delivery: Delivery::OnlineGroup,
        ..CreateService::example()
    };
    let online: ServiceCreated = read(classes.office.act(ANA, &online));
    let with = |capacity, online_capacity| CreateSession {
        service_id: online.service_id.clone(),
        ..classes.on(
            "2027-01-06",
            Plan {
                capacity,
                online_capacity,
                room_id: None,
                ..classes.plan("09:30")
            },
        )
    };
    let refused = wrong(classes.office.act(ANA, &with(1.into(), 20.into())));
    assert_eq!(refused.len(), 1);
    assert!(classes.office.act(ANA, &with(0.into(), 20.into())).is_ok());
    assert!(classes.public("").items[0].online);
}

#[test]
fn a_time_that_is_over_or_that_the_clocks_skip_is_refused() {
    let classes = Classes::open();
    let office = &classes.office;
    let past = office.act(ANA, &classes.on("2027-01-05", classes.plan("07:30")));
    assert_eq!(wrong(past)[0].0, "day");
    let skipped = office.act(ANA, &classes.on("2027-03-14", classes.plan("02:30")));
    let day = "2027-03-14".to_owned();
    assert_eq!(day_of(skipped), (ProblemCode::ClockChange, day));
}

#[test]
fn only_managers_plan_and_only_in_their_own_studio() {
    let classes = Classes::open();
    let office = &classes.office;
    let wanted = classes.on("2027-01-06", classes.plan("09:30"));
    for person in [BO, CY] {
        let refused = office.act(person, &wanted);
        assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    }
    let session = classes.planned("2027-01-06", "09:30");
    let elsewhere = CancelSession {
        studio_id: id(11),
        ..cancel(session)
    };
    assert_eq!(
        code(office.act(ANA, &elsewhere)),
        Some(ProblemCode::NotFound)
    );
}

#[test]
fn what_is_still_planned_keeps_its_room_service_and_studio() {
    let mut classes = Classes::open();
    classes.planned("2027-01-06", "09:30");
    let room = ArchiveRoom {
        studio_id: id(1),
        room_id: classes.room.clone(),
    };
    let service = ArchiveService {
        service_id: classes.service.clone(),
    };
    let close = CloseStudio { studio_id: id(1) };
    let zone = ChangeStudio {
        time_zone: "America/Chicago".into(),
        ..ChangeStudio::example()
    };
    let in_use = Some(ProblemCode::InUse);
    assert_eq!(code(classes.office.act(ANA, &room)), in_use);
    assert_eq!(code(classes.office.act(ANA, &service)), in_use);
    assert_eq!(code(classes.office.act(ANA, &close)), in_use);
    assert_eq!(code(classes.office.act(ANA, &zone)), in_use);
    classes.office.now = "2027-01-07T00:00:00Z".parse().unwrap();
    assert_eq!(code(classes.office.act(ANA, &room)), None);
    assert_eq!(code(classes.office.act(ANA, &service)), None);
    assert_eq!(code(classes.office.act(ANA, &zone)), None);
    assert_eq!(code(classes.office.act(ANA, &close)), None);
}

#[test]
fn a_schedule_is_asked_for_a_few_weeks_at_a_time() {
    let classes = Classes::open();
    let studio = id::<StudioKind>(1);
    let ask = |days: &str| {
        let asked = format!("studio_id={studio}&{days}");
        classes.office.ask::<GetSchedule>(CY, pairs(&asked))
    };
    assert!(ask("from=2027-01-01&to=2027-03-03").is_ok());
    for days in [
        "from=2027-01-01&to=2027-03-04",
        "from=2027-01-02&to=2027-01-01",
    ] {
        assert_eq!(wrong(ask(days))[0].0, "to");
    }
}
