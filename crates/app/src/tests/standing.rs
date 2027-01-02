//! A client has the same time every week, and each session can go its own way.

use openmind_contract::appointments::{ArchiveAppointmentOption, MoveAppointment, OptionPlan};
use openmind_contract::bookings::{BookForClient, LateLoss, MarkNoShow, Payment, Visit};
use openmind_contract::people::ArchivePerson;
use openmind_contract::schedule::{
    ChangeSeries, ChangeSession, CreateSeries, Plan, Repeats, SeriesCreated, SessionCreated,
};
use openmind_contract::standing::{
    EndStandingTime, ListMyStandingTimes, ListStandingTimes, StandingTimeInfo, StandingTimeStarted,
    StandingTimes, StartStandingTime,
};
use openmind_core::access::OwnWork;
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, MissedRule};
use openmind_core::id::{Room, StandingTime, Studio as StudioKind};
use openmind_core::schedule::Day;
use openmind_ports::repos::{Ending, Store};

use super::booking::{EVE, FLO};
use super::office::{ANA, BO, CY, wrong};
use super::private::{FRIDAY, Private};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::booking::later::pay_due;

impl Private {
    fn fridays(&self, person: u8) -> StartStandingTime {
        StartStandingTime {
            appointment_option_id: self.option.clone(),
            instructor_id: id(BO),
            person_id: id(person),
            from: FRIDAY.to_owned().into(),
            ..StartStandingTime::example()
        }
    }

    pub fn start(&self, person: u8) -> StandingTimeStarted {
        read(self.desk.act(CY, &self.fridays(person)))
    }

    fn standing(&self) -> Vec<StandingTimeInfo> {
        let studio = id::<StudioKind>(1);
        let office = &self.desk.classes.office;
        let asked = format!("studio_id={studio}");
        let found: StandingTimes = read(office.ask::<ListStandingTimes>(CY, pairs(&asked)));
        found.items
    }

    fn my_standing(&self, person: u8) -> Vec<StandingTimeInfo> {
        let office = &self.desk.classes.office;
        let found: StandingTimes = read(office.look::<ListMyStandingTimes>(person));
        found.items
    }

    fn ends(&self, who: u8, standing: &Id<StandingTime>, last_day: &str) -> Outcome {
        let version = self.standing().first().map_or(1, |one| one.version);
        let end = EndStandingTime {
            studio_id: id(1),
            standing_id: standing.clone(),
            last_day: last_day.to_owned().into(),
            version,
        };
        self.desk.act(who, &end)
    }

    fn coming(&self, person: u8) -> Vec<Visit> {
        self.desk.bookings(person).coming
    }

    fn days(&self, person: u8) -> Vec<String> {
        let live = self.coming(person).into_iter();
        live.map(|one| format!("{} {}", one.when.day, one.when.time))
            .collect()
    }

    fn work(&self) {
        self.desk.classes.work();
    }
}

#[test]
fn the_same_time_every_week_is_booked_four_weeks_ahead() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    let started = private.start(EVE);
    assert_eq!((started.sessions, started.not_free.len()), (4, 0));
    let first = [
        "2027-01-08 10:00",
        "2027-01-15 10:00",
        "2027-01-22 10:00",
        "2027-01-29 10:00",
    ];
    assert_eq!(private.days(EVE), first);
    let visit = &private.coming(EVE)[0];
    assert_eq!(visit.standing_id, Some(started.standing_id.clone()));
    let one = &private.standing()[0];
    assert_eq!((one.weekday, one.time.as_str()), (Day::Friday, "10:00"));
    assert_eq!(one.given_name, "Eve");
    let mine = private.my_standing(EVE);
    // Bo is not shown to clients.
    assert_eq!((mine.len(), &mine[0].instructor_id), (1, &None));
    assert_eq!(private.my_standing(FLO), []);
    private.desk.at("2027-01-12T15:00:00Z");
    private.work();
    private.work();
    assert_eq!(private.days(EVE).last().unwrap(), "2027-02-05 10:00");
    assert_eq!(private.days(EVE).len(), 4);
}

#[test]
fn it_stays_at_ten_when_the_clocks_change() {
    let mut private = Private::open();
    private.start(EVE);
    private.desk.at("2027-03-01T15:00:00Z");
    private.work();
    let starts: Vec<_> = private
        .coming(EVE)
        .iter()
        .map(|one| (one.when.time.clone(), one.when.starts_at.to_string()))
        .collect();
    let at = |starts_at: &str| ("10:00".to_owned(), starts_at.to_owned());
    // Weeks that went by while nothing ran are not made up.
    let expected = [
        at("2027-03-05T15:00:00Z"),
        at("2027-03-12T15:00:00Z"),
        at("2027-03-19T14:00:00Z"),
        at("2027-03-26T14:00:00Z"),
    ];
    assert_eq!(starts, expected);
}

#[test]
fn a_pack_is_used_when_a_session_can_no_longer_be_cancelled_for_free() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.start(EVE);
    private.work();
    assert_eq!(private.desk.left(EVE), Some(5));
    assert_eq!(private.coming(EVE)[0].payment, Payment::Open);
    // Twelve hours before, to the minute, it is still free.
    private.desk.at("2027-01-08T03:00:00Z");
    private.work();
    assert_eq!(private.desk.left(EVE), Some(5));
    private.desk.at("2027-01-08T04:00:01Z");
    private.work();
    private.work();
    assert_eq!(private.desk.left(EVE), Some(4));
    let paid: Vec<_> = private.coming(EVE).iter().map(|one| one.payment).collect();
    assert_eq!(paid[..2], [Payment::Pass, Payment::Open]);
}

#[test]
fn a_late_cancel_costs_the_visit_also_before_the_job_was_there() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.start(EVE);
    let visits = private.coming(EVE);
    let early = private.desk.cancel(EVE, &visits[1].booking_id);
    assert_eq!(early.state, BookingState::Cancelled);
    assert_eq!(private.desk.left(EVE), Some(5));
    private.desk.at("2027-01-08T05:00:00Z");
    let late = private.desk.cancel(EVE, &visits[0].booking_id);
    assert_eq!(late.state, BookingState::LateCancelled);
    assert_eq!(private.desk.left(EVE), Some(4));
    // It stays in sight, with what it cost.
    let gone = &private.coming(EVE)[0];
    assert_eq!(gone.state, BookingState::LateCancelled);
    assert_eq!(gone.late.as_ref().unwrap().loss, LateLoss::Visit);
    assert_eq!(
        private.days(EVE),
        ["2027-01-08 10:00", "2027-01-22 10:00", "2027-01-29 10:00"]
    );
}

#[test]
fn a_missed_session_is_paid_only_if_the_studio_keeps_the_visit() {
    for (no_show, left) in [(MissedRule::KeepUse, 4), (MissedRule::GiveBack, 5)] {
        let mut private = Private::open();
        let rules = BookingPolicy {
            no_show,
            ..BookingPolicy::default()
        };
        assert!(private.desk.rules(rules).is_ok());
        private.desk.give_pass(EVE, 5);
        private.start(EVE);
        let missed = MarkNoShow {
            studio_id: id(1),
            booking_id: private.coming(EVE)[0].booking_id.clone(),
        };
        private.desk.at("2027-01-08T15:30:00Z");
        assert!(private.desk.act(BO, &missed).is_ok());
        assert_eq!(private.desk.left(EVE), Some(left));
        private.desk.at("2027-01-10T15:30:00Z");
        private.work();
        assert_eq!(private.desk.left(EVE), Some(left), "{no_show:?}");
    }
}

#[test]
fn without_a_pass_the_session_stays_and_is_paid_there() {
    let mut private = Private::open();
    private.start(EVE);
    private.desk.at("2027-01-08T14:00:00Z");
    private.work();
    let visit = &private.coming(EVE)[0];
    assert_eq!(
        (visit.state, visit.payment),
        (BookingState::Booked, Payment::Open)
    );
}

#[test]
fn moving_one_leaves_the_others() {
    let mut private = Private::open();
    private.start(EVE);
    let moved = MoveAppointment {
        booking_id: private.coming(EVE)[1].booking_id.clone(),
        starts_at: "2027-01-14T14:00:00Z".parse().unwrap(),
        instructor_id: None,
    };
    let answer = private.desk.act(EVE, &moved);
    assert!(answer.is_ok(), "{answer:?}");
    private.desk.at("2027-01-12T15:00:00Z");
    private.work();
    let after = [
        "2027-01-14 09:00",
        "2027-01-22 10:00",
        "2027-01-29 10:00",
        "2027-02-05 10:00",
    ];
    assert_eq!(private.days(EVE), after);
    assert!(private.coming(EVE)[0].standing_id.is_some());
}

#[test]
fn nobody_else_gets_the_time_beyond_the_days_that_are_made() {
    let private = Private::open();
    private.desk.give_pass(FLO, 5);
    private.start(EVE);
    let around = ["11:30", "12:00"];
    assert_eq!(private.times(FLO, "2027-01-15"), around);
    assert_eq!(private.times(FLO, "2027-02-19"), around);
    let by_staff = private.for_client(FLO, "2027-02-19T15:30:00Z");
    assert!(private.desk.act(CY, &by_staff).is_err());
    let second = private.desk.act(CY, &private.fridays(FLO));
    assert_eq!(code(second), Some(ProblemCode::RoomTaken));
    // A class would need the room, now and in some months.
    let classes = &private.desk.classes;
    let class = |day| {
        private
            .desk
            .act(ANA, &classes.on(day, classes.plan("10:30")))
    };
    assert_eq!(code(class("2027-01-15")), Some(ProblemCode::RoomTaken));
    assert_eq!(code(class("2027-04-02")), Some(ProblemCode::RoomTaken));
    let series = |time| CreateSeries {
        studio_id: id(1),
        service_id: classes.service.clone(),
        from: "2027-02-05".into(),
        repeats: Repeats {
            days: vec![Day::Friday],
            every_weeks: 1.into(),
            until: None,
        },
        plan: classes.plan(time),
    };
    assert_eq!(
        code(private.desk.act(ANA, &series("10:30"))),
        Some(ProblemCode::RoomTaken)
    );
    assert!(private.desk.act(ANA, &series("15:00")).is_ok());
}

#[test]
fn it_tells_on_which_days_it_cannot_be() {
    let mut private = Private::open();
    private.desk.classes.planned("2027-01-15", "10:30");
    private.desk.classes.planned("2027-03-05", "10:30");
    let started = private.start(EVE);
    let days: Vec<_> = started.not_free.iter().map(ToString::to_string).collect();
    assert_eq!(days, ["2027-01-15", "2027-03-05"]);
    assert_eq!(started.sessions, 3);
    private.desk.at("2027-02-10T15:00:00Z");
    private.work();
    let expected = ["2027-02-12 10:00", "2027-02-19 10:00", "2027-02-26 10:00"];
    assert_eq!(private.days(EVE), expected);
    let told = "SELECT count(*) AS n FROM events WHERE subject_kind = 'standing_time'
                AND event_json LIKE '%2027-03-05%'";
    assert_eq!(private.desk.classes.office.studio.count(told), 1);
}

#[test]
fn a_client_who_is_elsewhere_on_the_first_day_gets_none() {
    let private = Private::open();
    // In a class of someone else, outside.
    let classes = &private.desk.classes;
    let plan = Plan {
        room_id: None,
        instructor_id: None,
        ..classes.plan("10:30")
    };
    let class: SessionCreated = read(private.desk.act(ANA, &classes.on(FRIDAY, plan)));
    private.desk.give_pass(EVE, 1);
    assert!(private.desk.book(EVE, &class.session_id).is_ok());
    let refused = private.desk.act(CY, &private.fridays(EVE));
    assert_eq!(code(refused), Some(ProblemCode::BookedElsewhere));
    assert_eq!(private.standing(), []);
}

#[test]
fn it_ends_after_a_last_day_and_the_time_is_free_again() {
    let private = Private::open();
    let started = private.start(EVE);
    let id = &started.standing_id;
    assert_eq!(wrong(private.ends(CY, id, "2027-01-01"))[0].0, "last_day");
    assert!(private.ends(BO, id, "2027-01-15").is_ok());
    let left: Vec<_> = private
        .coming(EVE)
        .into_iter()
        .filter(|one| !one.session_cancelled)
        .map(|one| one.when.day.to_string())
        .collect();
    assert_eq!(left, ["2027-01-08", "2027-01-15"]);
    assert_eq!(private.times(FLO, "2027-02-19").len(), 7);
    let stale = EndStandingTime {
        studio_id: super::id(1),
        standing_id: id.clone(),
        last_day: "2027-01-10".into(),
        version: 1,
    };
    assert_eq!(
        code(private.desk.act(CY, &stale)),
        Some(ProblemCode::ChangedMeanwhile)
    );
}

#[test]
fn one_that_ends_before_it_began_leaves_nothing() {
    let private = Private::open();
    let started = private.start(EVE);
    assert!(private.ends(CY, &started.standing_id, "2027-01-07").is_ok());
    assert_eq!(private.standing(), []);
    assert_eq!(private.my_standing(EVE), []);
}

#[test]
fn what_a_standing_time_needs_is_not_archived() {
    let private = Private::open();
    let started = private.start(EVE);
    let option = ArchiveAppointmentOption {
        appointment_option_id: private.option.clone(),
    };
    assert_eq!(
        code(private.desk.act(ANA, &option)),
        Some(ProblemCode::InUse)
    );
    for visit in private.coming(EVE) {
        private.desk.cancel(EVE, &visit.booking_id);
    }
    let client = ArchivePerson { person_id: id(EVE) };
    assert_eq!(
        code(private.desk.act(ANA, &client)),
        Some(ProblemCode::InUse)
    );
    assert!(private.ends(CY, &started.standing_id, "2027-01-07").is_ok());
    assert!(private.desk.act(ANA, &client).is_ok());
    assert!(private.desk.act(ANA, &option).is_ok());
}

#[test]
fn only_the_desk_or_who_gives_it_starts_one() {
    let private = Private::open();
    let asked = private.fridays(EVE);
    let by_client = private.desk.act(EVE, &asked);
    assert_eq!(code(by_client), Some(ProblemCode::NotAllowed));
    let odd = StartStandingTime {
        time: "25:00".into(),
        every_weeks: 0.into(),
        ..asked.clone()
    };
    let past = StartStandingTime {
        from: "2026-12-01".into(),
        until: Some("2026-11-01".into()),
        ..asked.clone()
    };
    for (odd, expected) in [(odd, ["time", "every_weeks"]), (past, ["from", "until"])] {
        let fields = wrong(private.desk.act(BO, &odd)).into_iter();
        let fields: Vec<_> = fields.map(|(field, _)| field).collect();
        assert_eq!(fields, expected);
    }
    assert!(private.desk.act(BO, &asked).is_ok());
}

fn class_series(private: &Private, from: &str, time: &str) -> CreateSeries {
    let classes = &private.desk.classes;
    CreateSeries {
        studio_id: id(1),
        service_id: classes.service.clone(),
        from: from.to_owned().into(),
        repeats: Repeats {
            days: vec![Day::Friday],
            every_weeks: 1.into(),
            until: None,
        },
        plan: classes.plan(time),
    }
}

#[test]
fn a_series_that_was_there_first_goes_on() {
    let mut private = Private::open();
    let series = class_series(&private, "2027-02-19", "10:30");
    assert!(private.desk.act(ANA, &series).is_ok());
    let started = private.start(EVE);
    assert_eq!(started.not_free[0].to_string(), "2027-02-19");
    for month in ["02", "03", "04", "05"] {
        private.desk.at(&format!("2027-{month}-10T15:00:00Z"));
        private.work();
    }
    let june = private.desk.classes.all("2027-06-01", "2027-06-30");
    assert_eq!(june.len(), 4);
    assert_eq!(private.days(EVE), Vec::<String>::new());
}

#[test]
fn a_class_that_has_its_time_can_still_be_edited() {
    let private = Private::open();
    let classes = &private.desk.classes;
    let class: SessionCreated = read(
        private
            .desk
            .act(ANA, &classes.on("2027-03-05", classes.plan("10:30"))),
    );
    private.start(EVE);
    let edit = |time, capacity| ChangeSession {
        studio_id: id(1),
        session_id: class.session_id.clone(),
        day: "2027-03-05".into(),
        plan: Plan {
            capacity,
            ..classes.plan(time)
        },
        version: 1,
    };
    let later = private.desk.act(ANA, &edit("10:15", 8.into()));
    assert_eq!(code(later), Some(ProblemCode::RoomTaken));
    assert!(private.desk.act(ANA, &edit("10:30", 8.into())).is_ok());
}

#[test]
fn an_option_that_changes_its_rooms_takes_the_standing_time_along() {
    let private = Private::open();
    private.desk.classes.office.studio.script(
        "INSERT INTO rooms SELECT 'roo_00000000090000000000000000', location_id, 'Small', capacity,
           0, NULL, 1 FROM rooms LIMIT 1;",
    );
    private.start(EVE);
    let small = OptionPlan {
        room_ids: vec![id(9)],
        ..private.plan.clone()
    };
    let changed = private.change(small);
    assert!(changed.is_ok(), "{changed:?}");
    let classes = &private.desk.classes;
    let class = |room: Id<Room>| {
        let plan = Plan {
            room_id: Some(room),
            instructor_id: None,
            ..classes.plan("10:30")
        };
        private.desk.act(ANA, &classes.on("2027-04-02", plan))
    };
    assert!(class(classes.room.clone()).is_ok());
    assert_eq!(code(class(id(9))), Some(ProblemCode::RoomTaken));
}

#[test]
fn the_client_must_be_here_and_free_also_months_ahead() {
    let private = Private::open();
    let far = |person| StartStandingTime {
        from: "2027-02-19".into(),
        ..private.fridays(person)
    };
    let nobody = private.desk.act(CY, &far(88));
    assert_eq!(code(nobody), Some(ProblemCode::NotFound));
    let archive = ArchivePerson { person_id: id(FLO) };
    assert!(private.desk.act(ANA, &archive).is_ok());
    let gone = private.desk.act(CY, &far(FLO));
    assert_eq!(code(gone), Some(ProblemCode::NotFound));
    let classes = &private.desk.classes;
    let plan = Plan {
        room_id: None,
        instructor_id: None,
        ..classes.plan("10:30")
    };
    let class: SessionCreated = read(private.desk.act(ANA, &classes.on("2027-02-19", plan)));
    let place = BookForClient {
        session_id: class.session_id,
        person_id: id(EVE),
        ..BookForClient::example()
    };
    assert!(private.desk.act(CY, &place).is_ok());
    let elsewhere = private.desk.act(CY, &far(EVE));
    assert_eq!(code(elsewhere), Some(ProblemCode::BookedElsewhere));
    let started = private.start(EVE);
    assert_eq!(started.not_free[0].to_string(), "2027-02-19");
    let seconds = StartStandingTime {
        time: "10:00:30".into(),
        ..private.fridays(EVE)
    };
    assert_eq!(wrong(private.desk.act(CY, &seconds))[0].0, "time");
}

#[test]
fn a_day_on_which_the_client_is_elsewhere_leaves_nothing_behind() {
    let private = Private::open();
    let count = |sql| private.desk.classes.office.studio.count(sql);
    let classes = &private.desk.classes;
    let plan = Plan {
        room_id: None,
        instructor_id: None,
        ..classes.plan("10:30")
    };
    let class: SessionCreated = read(private.desk.act(ANA, &classes.on("2027-01-15", plan)));
    private.desk.give_pass(EVE, 1);
    assert!(private.desk.book(EVE, &class.session_id).is_ok());
    let started = private.start(EVE);
    assert_eq!((started.sessions, started.not_free.len()), (3, 1));
    let odd = "SELECT count(*) AS n FROM events WHERE subject_kind = 'session'
               AND subject_id NOT IN (SELECT session_id FROM sessions)";
    assert_eq!(count(odd), 0);
}

#[test]
fn every_second_week_leaves_the_other_weeks_free() {
    let private = Private::open();
    let started: StandingTimeStarted = read(private.desk.act(
        CY,
        &StartStandingTime {
            every_weeks: 2.into(),
            until: Some("2027-02-19".into()),
            ..private.fridays(EVE)
        },
    ));
    assert_eq!(started.sessions, 2);
    assert_eq!(private.days(EVE), ["2027-01-08 10:00", "2027-01-22 10:00"]);
    assert_eq!(private.times(FLO, "2027-02-12").len(), 7);
    assert_eq!(private.times(FLO, "2027-02-19").len(), 2);
    assert_eq!(private.times(FLO, "2027-03-05").len(), 7);
}

#[test]
fn a_visit_is_also_taken_if_only_the_last_job_was_there() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.start(EVE);
    let visit = &private.coming(EVE)[0];
    // It is not due yet, and says from when it is.
    assert_eq!(visit.payment, Payment::Open);
    assert_eq!(visit.paid_from, Some(visit.cancel_until));
    private.desk.at("2027-01-09T17:00:00Z");
    private.work();
    assert_eq!(private.desk.left(EVE), Some(4));
}

#[test]
fn those_without_a_pass_hold_up_nobody() {
    let mut private = Private::open();
    private.desk.give_pass(FLO, 5);
    private.start(EVE);
    let later = StartStandingTime {
        time: "11:30".into(),
        ..private.fridays(FLO)
    };
    assert!(private.desk.act(CY, &later).is_ok());
    private.desk.at("2027-01-08T14:00:00Z");
    let studio = &private.desk.classes.office.studio;
    let ask = Ask {
        now: private.desk.classes.office.now,
        ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    // One in each go.
    let mut goes = Vec::new();
    for _ in 0..3 {
        let done = studio.store.change(&mut |repos| {
            goes.push(pay_due(repos, &ask, 1).ok());
            Ok(Ending::Keep)
        });
        assert_eq!(done, Ok(()));
    }
    assert_eq!(goes, [Some(true), Some(true), Some(false)]);
    assert_eq!(private.desk.left(FLO), Some(4));
}

#[test]
fn an_instructor_sees_and_ends_only_their_own() {
    let private = Private::open();
    let started = private.start(EVE);
    private.desk.classes.office.studio.script(
        "UPDATE standing_appointments SET instructor_id = 'per_00000000010000000000000000';",
    );
    let refused = private.ends(BO, &started.standing_id, "2027-01-15");
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    let asked = format!("studio_id={}", id::<StudioKind>(1));
    let office = &private.desk.classes.office;
    let seen: StandingTimes = read(office.ask::<ListStandingTimes>(BO, pairs(&asked)));
    assert_eq!(seen.items, []);
}

#[test]
fn a_new_series_never_gets_a_standing_time_however_late_they_meet() {
    let private = Private::open();
    private.start(EVE);
    // Its first class is after all that is made now.
    let far = class_series(&private, "2027-05-14", "10:30");
    let far = private.desk.act(ANA, &far);
    assert_eq!(code(far), Some(ProblemCode::RoomTaken));
    let other = Private::open();
    let eighth = StartStandingTime {
        every_weeks: 8.into(),
        ..other.fridays(EVE)
    };
    assert!(other.desk.act(CY, &eighth).is_ok());
    // They meet in June for the first time.
    let mut third = class_series(&other, "2027-01-29", "10:30");
    third.repeats.every_weeks = 3.into();
    let third = other.desk.act(ANA, &third);
    assert_eq!(code(third), Some(ProblemCode::RoomTaken));
}

#[test]
fn a_series_that_was_there_first_can_still_be_changed_but_not_into_more() {
    let mut private = Private::open();
    let series = class_series(&private, "2027-02-19", "10:30");
    let made: SeriesCreated = read(private.desk.act(ANA, &series));
    private.start(EVE);
    // The job was not here yet today.
    private.desk.at("2027-01-07T15:00:00Z");
    let change = |time, capacity| ChangeSeries {
        studio_id: id(1),
        series_id: made.series_id.clone(),
        from: "2027-02-19".into(),
        repeats: series.repeats.clone(),
        plan: Plan {
            capacity,
            ..private.desk.classes.plan(time)
        },
        shift_days: 0,
        version: 1,
    };
    let moved = private.desk.act(ANA, &change("10:15", 8.into()));
    assert_eq!(code(moved), Some(ProblemCode::RoomTaken));
    let smaller = private.desk.act(ANA, &change("10:30", 8.into()));
    assert!(smaller.is_ok(), "{smaller:?}");
}

#[test]
fn new_rooms_are_given_out_one_by_one_and_in_the_same_studio() {
    let private = Private::open();
    let studio = &private.desk.classes.office.studio;
    studio.script(
        "INSERT INTO rooms SELECT 'roo_00000000080000000000000000', location_id, 'Small', capacity,
           0, NULL, 1 FROM rooms LIMIT 1;
         INSERT INTO rooms SELECT 'roo_00000000090000000000000000', location_id, 'Other', capacity,
           0, NULL, 1 FROM rooms LIMIT 1;",
    );
    private.start(EVE);
    let second = StartStandingTime {
        time: "11:30".into(),
        ..private.fridays(FLO)
    };
    assert!(private.desk.act(CY, &second).is_ok());
    // As if the other were with a colleague at the same hour.
    studio.script("UPDATE standing_appointments SET local_time = '10:00';");
    let moved = OptionPlan {
        room_ids: vec![id(8), id(9)],
        ..private.plan.clone()
    };
    assert!(private.change(moved).is_ok());
    let rooms = "SELECT count(DISTINCT room_id) AS n FROM standing_appointments
                 WHERE room_id IN ('roo_00000000080000000000000000',
                   'roo_00000000090000000000000000')";
    assert_eq!(studio.count(rooms), 2);
}

#[test]
fn a_client_is_not_given_the_same_hour_twice() {
    let private = Private::open();
    let far = StartStandingTime {
        from: "2027-02-19".into(),
        ..private.fridays(EVE)
    };
    assert!(private.desk.act(CY, &far).is_ok());
    // As if it were with a colleague in another room.
    private.desk.classes.office.studio.script(
        "UPDATE standing_appointments SET room_id = NULL,
           instructor_id = 'per_00000000010000000000000000';",
    );
    let again = private.desk.act(CY, &far);
    assert_eq!(code(again), Some(ProblemCode::BookedElsewhere));
    let earlier = private.start(EVE);
    assert_eq!(earlier.not_free[0].to_string(), "2027-02-19");
}

#[test]
fn a_studio_in_set_up_takes_visits_by_the_same_rule() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.start(EVE);
    private
        .desk
        .classes
        .office
        .studio
        .script("UPDATE merchants SET state = 'setup', live_from_at = NULL;");
    private.desk.at("2027-01-08T04:00:01Z");
    private.work();
    assert_eq!(private.desk.left(EVE), Some(4));
}
