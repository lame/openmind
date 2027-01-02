//! What repeats: made ahead, changed from a day on, ended, and kept going by the jobs.

use openmind_contract::people::ArchivePerson;
use openmind_contract::schedule::{
    CancelSession, ChangeSeries, ChangeSession, CreateSeries, CreateSession, EndSeries,
    GetSeriesReach, ListSeries, OfficeSession, Plan, Repeats, SeriesCreated, SeriesList,
    SeriesReach,
};
use openmind_contract::typed::Typed;
use openmind_core::access::OwnWork;
use openmind_core::booking::BookingState;
use openmind_core::id::{Id, Series, Session, Studio as StudioKind};
use openmind_core::schedule::{Day, SessionState};

use super::booking::{Desk, EVE, FLO, GUS};
use super::code;
use super::office::{ANA, BO, CY, wrong};
use super::schedule::{Classes, cancel, day_of, pairs};
use super::second_factor::read;
use super::telling::{give_addresses, mail, to};
use super::*;
use crate::jobs::run_at_once;

fn changed(series: &Id<Series>, from: &str, days: &[Day], plan: Plan) -> ChangeSeries {
    with_shift(series, from, days, plan, 0)
}

fn with_shift(
    series: &Id<Series>,
    from: &str,
    days: &[Day],
    plan: Plan,
    shift_days: i32,
) -> ChangeSeries {
    ChangeSeries {
        studio_id: id(1),
        series_id: series.clone(),
        from: from.to_owned().into(),
        repeats: weekly(days),
        plan,
        shift_days,
        version: 1,
    }
}

fn weekly(days: &[Day]) -> Repeats {
    Repeats {
        days: days.to_vec(),
        every_weeks: 1.into(),
        until: None,
    }
}

fn desk_with_clients() -> Desk {
    let desk = Desk::open();
    give_addresses(&desk.classes.office);
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 10);
    }
    desk
}

fn plan_of(classes: &Classes, time: &str, capacity: u32) -> Plan {
    Plan {
        capacity: capacity.into(),
        ..classes.plan(time)
    }
}

fn fridays(classes: &Classes, capacity: u32) -> SeriesCreated {
    let mut wanted = classes.every("2027-01-08", &[Day::Friday], "18:00");
    wanted.plan = plan_of(classes, "18:00", capacity);
    read(classes.office.act(ANA, &wanted))
}

fn series_of(classes: &Classes, from: &str, days: &[Day], time: &str) -> SeriesCreated {
    let wanted = classes.every(from, days, time);
    read(classes.office.act(ANA, &wanted))
}

fn session_on(sessions: &[OfficeSession], day: &str) -> Id<Session> {
    let found = sessions.iter().find(|one| one.when.day.to_string() == day);
    found.expect("a session on that day").session_id.clone()
}

fn until_may(classes: &Classes, from: &str) -> Vec<OfficeSession> {
    let mut all = classes.all(from, "2027-02-28");
    all.extend(classes.all("2027-03-01", "2027-04-20"));
    all.extend(classes.all("2027-04-21", "2027-05-20"));
    all
}

fn moved_to(sessions: &[OfficeSession], id: &Id<Session>) -> Option<String> {
    let found = sessions.iter().find(|one| one.session_id == *id);
    found.map(|one| one.when.day.to_string())
}

fn none_cancelled(sessions: &[OfficeSession]) {
    let open = sessions
        .iter()
        .all(|one| one.state != SessionState::Cancelled);
    assert!(open, "nothing was cancelled");
}

fn assert_kept(desk: &Desk, first: &Id<Session>, before_left: [Option<u32>; 3]) {
    let eve = desk.bookings(EVE).coming;
    assert_eq!(eve.len(), 2);
    assert!(eve.iter().all(|one| one.state == BookingState::Booked));
    let gus = desk.bookings(GUS).coming;
    assert_eq!(gus.len(), 1);
    assert_eq!(gus[0].state, BookingState::Waitlisted);
    assert_eq!(gus[0].session_id, *first);
    let left = [desk.left(EVE), desk.left(FLO), desk.left(GUS)];
    assert_eq!(left, before_left);
}

fn wrong_fields(outcome: Outcome) -> Vec<String> {
    let fields = wrong(outcome).into_iter();
    fields.map(|(field, _)| field).collect()
}

fn reach_of(classes: &Classes, series: &Id<Series>, studio: u8, from: &str) -> Outcome {
    let asked = format!(
        "studio_id={}&series_id={series}&from={from}",
        id::<StudioKind>(studio)
    );
    classes.office.ask::<GetSeriesReach>(ANA, pairs(&asked))
}

type FridaysBooked = (SeriesCreated, Id<Session>, Id<Session>, [Option<u32>; 3]);

fn booked_fridays(desk: &mut Desk) -> FridaysBooked {
    let made = fridays(&desk.classes, 2);
    let january = desk.classes.all("2027-01-08", "2027-01-22");
    let first = session_on(&january, "2027-01-08");
    let later = session_on(&january, "2027-01-22");
    assert!(desk.book(EVE, &first).is_ok());
    assert!(desk.book(FLO, &first).is_ok());
    assert_eq!(desk.wait(GUS, &first).state, BookingState::Waitlisted);
    assert!(desk.book(EVE, &later).is_ok());
    let before_left = [desk.left(EVE), desk.left(FLO), desk.left(GUS)];
    assert_ne!(mail(&mut desk.classes.office), []);
    (made, first, later, before_left)
}

fn books_and_waits(desk: &Desk, session: &Id<Session>) {
    assert!(desk.book(EVE, session).is_ok());
    assert_eq!(desk.wait(FLO, session).state, BookingState::Waitlisted);
}

impl Classes {
    fn every(&self, from: &str, days: &[Day], time: &str) -> CreateSeries {
        CreateSeries {
            studio_id: id(1),
            service_id: self.service.clone(),
            from: from.to_owned().into(),
            repeats: weekly(days),
            plan: self.plan(time),
        }
    }

    pub fn tuesdays(&self) -> SeriesCreated {
        let wanted = self.every("2027-01-05", &[Day::Tuesday], "09:30");
        read(self.office.act(ANA, &wanted))
    }

    fn series(&self) -> SeriesList {
        let input = format!("studio_id={}", id::<StudioKind>(1));
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        read(self.office.ask::<ListSeries>(CY, sent))
    }

    pub fn work(&self) -> Timestamp {
        let studio = &self.office.studio;
        let ask = Ask {
            now: self.office.now,
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        run_at_once(&studio.store, &ask).unwrap()
    }
}

/// Day and time of each.
fn times(sessions: &[OfficeSession]) -> Vec<String> {
    let sessions = sessions.iter();
    sessions
        .map(|one| format!("{} {}", one.when.day, one.when.time))
        .collect()
}

fn end(series: &Id<Series>, last_day: &str, version: u32) -> EndSeries {
    EndSeries {
        studio_id: id(1),
        series_id: series.clone(),
        last_day: last_day.to_owned().into(),
        version,
    }
}

#[test]
fn a_series_is_in_the_schedule_for_months_and_keeps_its_time_across_a_clock_change() {
    let classes = Classes::open();
    let made = classes.tuesdays();
    // 5 January to 4 May.
    assert_eq!(made.sessions, 18);
    let spring = classes.all("2027-03-08", "2027-03-17");
    assert_eq!(times(&spring), ["2027-03-09 09:30", "2027-03-16 09:30"]);
    let starts: Vec<_> = spring
        .iter()
        .map(|one| one.when.starts_at.to_string())
        .collect();
    assert_eq!(starts, ["2027-03-09T14:30:00Z", "2027-03-16T13:30:00Z"]);
    assert_eq!(classes.series().items.len(), 1);
}

#[test]
fn a_series_that_would_meet_another_or_a_clock_change_is_refused_whole() {
    let classes = Classes::open();
    classes.tuesdays();
    let days = [Day::Monday, Day::Tuesday];
    let clash = classes.every("2027-01-06", &days, "10:00");
    let day = "2027-01-12".to_owned();
    assert_eq!(
        day_of(classes.office.act(ANA, &clash)),
        (ProblemCode::RoomTaken, day)
    );
    let skipped = classes.every("2027-01-05", &[Day::Sunday], "02:30");
    let day = "2027-03-14".to_owned();
    assert_eq!(
        day_of(classes.office.act(ANA, &skipped)),
        (ProblemCode::ClockChange, day)
    );
    assert_eq!(classes.series().items.len(), 1);
    assert_eq!(classes.all("2027-01-05", "2027-01-31").len(), 4);
}

#[test]
fn a_series_needs_a_day_to_be_held_on() {
    let classes = Classes::open();
    let good = classes.every("2027-01-05", &[Day::Friday], "09:30");
    let sent = |change: fn(&mut CreateSeries)| {
        let mut series = good.clone();
        change(&mut series);
        wrong(classes.office.act(ANA, &series)).remove(0).0
    };
    assert_eq!(sent(|it| it.from = "2027-01-04".into()), "from");
    assert_eq!(sent(|it| it.repeats.days = Vec::new()), "repeats.days");
    assert_eq!(
        sent(|it| it.repeats.every_weeks = 9.into()),
        "repeats.every_weeks"
    );
    let until = |it: &mut CreateSeries| it.repeats.until = Some("2027-01-07".into());
    assert_eq!(sent(until), "repeats.until");
}

#[test]
fn a_change_keeps_the_past_and_what_was_changed_by_hand() {
    let classes = Classes::open();
    let made = classes.tuesdays();
    let january = classes.all("2027-01-05", "2027-01-31");
    let by_hand = ChangeSession {
        studio_id: id(1),
        session_id: january[2].session_id.clone(),
        day: "2027-01-20".into(),
        plan: classes.plan("18:00"),
        version: 1,
    };
    assert!(classes.office.act(ANA, &by_hand).is_ok());
    let cancelled = CancelSession {
        studio_id: id(1),
        session_id: january[3].session_id.clone(),
        reason: String::new().into(),
    };
    assert!(classes.office.act(ANA, &cancelled).is_ok());
    let smaller = Plan {
        capacity: 8.into(),
        ..classes.plan("10:00")
    };
    let days = [Day::Tuesday, Day::Thursday];
    let change = changed(&made.series_id, "2027-01-12", &days, smaller);
    let new: SeriesCreated = read(classes.office.act(ANA, &change));
    let after = classes.all("2027-01-05", "2027-01-31");
    let expected = [
        "2027-01-05 09:30",
        "2027-01-12 10:00",
        "2027-01-14 10:00",
        "2027-01-20 18:00",
        "2027-01-21 10:00",
        "2027-01-26 09:30",
        "2027-01-28 10:00",
    ];
    assert_eq!(times(&after), expected);
    assert_eq!(after[1].session_id, january[1].session_id);
    assert_eq!(after[3].plan.capacity, 8.into());
    assert_eq!(after[5].state, SessionState::Cancelled);
    let list = classes.series().items;
    let ends: Vec<_> = list
        .iter()
        .map(|one| one.repeats.until.as_ref().map(Typed::as_typed))
        .collect();
    assert_eq!(ends, [Some("2027-01-11"), None]);
    assert_eq!(list[1].series_id, new.series_id);
    let again = classes.office.act(ANA, &change);
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
}

#[test]
fn a_series_can_move_into_its_own_place() {
    let classes = Classes::open();
    let days = [Day::Tuesday, Day::Wednesday];
    let wanted = classes.every("2027-01-05", &days, "09:30");
    let made: SeriesCreated = read(classes.office.act(ANA, &wanted));
    let later = classes.plan("10:00");
    let change = changed(&made.series_id, "2027-01-06", &days, later);
    assert!(classes.office.act(ANA, &change).is_ok());
    let january = times(&classes.all("2027-01-05", "2027-01-12"));
    let expected = ["2027-01-05 09:30", "2027-01-06 10:00", "2027-01-12 10:00"];
    assert_eq!(january, expected);
}

#[test]
fn an_ended_series_leaves_the_days_after_free() {
    let classes = Classes::open();
    let made = classes.tuesdays();
    let office = &classes.office;
    let past = office.act(ANA, &end(&made.series_id, "2027-01-04", 1));
    assert_eq!(wrong(past)[0].0, "last_day");
    let stale = office.act(ANA, &end(&made.series_id, "2027-01-12", 7));
    assert_eq!(code(stale), Some(ProblemCode::ChangedMeanwhile));
    let ended = office.act(ANA, &end(&made.series_id, "2027-01-12", 1));
    assert!(ended.is_ok());
    let left = classes.all("2027-01-05", "2027-02-28");
    assert_eq!(times(&left), ["2027-01-05 09:30", "2027-01-12 09:30"]);
    let next = classes.every("2027-01-19", &[Day::Tuesday], "09:30");
    assert!(office.act(ANA, &next).is_ok());
}

#[test]
fn an_instructor_with_classes_ahead_is_not_archived() {
    let classes = Classes::open();
    let made = classes.tuesdays();
    let office = &classes.office;
    let archive = ArchivePerson { person_id: id(BO) };
    office
        .studio
        .script("UPDATE role_grants SET revoked_at = 1 WHERE role = 'instructor'");
    let refused = office.act(ANA, &archive);
    assert_eq!(code(refused), Some(ProblemCode::InUse));
    assert!(
        office
            .act(ANA, &end(&made.series_id, "2027-01-05", 1))
            .is_ok()
    );
    let mut classes = classes;
    classes.office.now = "2027-01-06T14:00:00Z".parse().unwrap();
    assert!(classes.office.act(ANA, &archive).is_ok());
}

#[test]
fn the_jobs_plan_further_ahead_and_finish_what_is_over() {
    let mut classes = Classes::open();
    classes.tuesdays();
    classes.work();
    classes.office.now = "2027-01-13T14:00:00Z".parse().unwrap();
    // Something else has the room on the day that comes next.
    let single = CreateSession {
        studio_id: id(1),
        service_id: classes.service.clone(),
        day: "2027-05-11".into(),
        plan: classes.plan("09:00"),
        draft: false,
    };
    assert!(classes.office.act(ANA, &single).is_ok());
    classes.work();
    let states = classes.all("2027-01-05", "2027-01-19").into_iter();
    let states: Vec<_> = states.map(|one| one.state).collect();
    let (over, open) = (SessionState::Finished, SessionState::Open);
    assert_eq!(states, [over, over, open]);
    assert_eq!(times(&classes.all("2027-05-04", "2027-05-31")).len(), 2);
    let studio = &classes.office.studio;
    let missed = "SELECT count(*) AS n FROM events WHERE kind = 'SessionNotMade'";
    assert_eq!(studio.count(missed), 1);
    classes.office.now = "2027-01-20T14:00:00Z".parse().unwrap();
    classes.work();
    let may = times(&classes.all("2027-05-12", "2027-05-31"));
    assert_eq!(may, ["2027-05-18 09:30"]);
}

#[test]
fn a_job_that_fails_waits_longer_each_time() {
    let mut classes = Classes::open();
    let broken = "ALTER TABLE sessions RENAME TO sessions_away";
    classes.office.studio.script(broken);
    let start = classes.office.now;
    let mut waits = Vec::new();
    for _ in 0..3 {
        let next = classes.work();
        waits.push(next.duration_since(classes.office.now).as_mins());
        classes.office.now = next;
    }
    assert_eq!(waits, [1, 2, 4]);
    assert!(classes.office.now > start);
    let faults = "SELECT faults_in_a_row AS n FROM jobs WHERE job = 'finish_sessions'";
    assert_eq!(classes.office.studio.count(faults), 3);
}

#[test]
fn a_series_that_moves_keeps_its_bookings_and_tells_each_who_booked() {
    let mut desk = desk_with_clients();
    let (made, first, later, before_left) = booked_fridays(&mut desk);
    let plan = plan_of(&desk.classes, "18:00", 2);
    let change = with_shift(&made.series_id, "2027-01-08", &[Day::Thursday], plan, -1);
    assert!(desk.act(ANA, &change).is_ok());
    let after = desk.classes.all("2027-01-04", "2027-01-31");
    assert_eq!(
        times(&after),
        [
            "2027-01-07 18:00",
            "2027-01-14 18:00",
            "2027-01-21 18:00",
            "2027-01-28 18:00",
        ]
    );
    assert_eq!(moved_to(&after, &first).as_deref(), Some("2027-01-07"));
    assert_eq!(moved_to(&after, &later).as_deref(), Some("2027-01-21"));
    none_cancelled(&until_may(&desk.classes, "2027-01-07"));
    assert_kept(&desk, &first, before_left);
    let sent = mail(&mut desk.classes.office);
    assert_eq!(to(&sent), ["eve@example.com", "flo@example.com"]);
    assert_eq!(sent.len(), 2);
}

#[test]
fn a_move_and_a_move_back_before_the_minute_is_over_tells_nobody() {
    let mut desk = desk_with_clients();
    let made = fridays(&desk.classes, 2);
    let january = desk.classes.all("2027-01-08", "2027-01-08");
    let first = session_on(&january, "2027-01-08");
    assert!(desk.book(EVE, &first).is_ok());
    assert_ne!(mail(&mut desk.classes.office), []);
    let plan = plan_of(&desk.classes, "18:00", 2);
    let there = with_shift(
        &made.series_id,
        "2027-01-08",
        &[Day::Thursday],
        plan.clone(),
        -1,
    );
    let moved: SeriesCreated = read(desk.act(ANA, &there));
    let back = with_shift(&moved.series_id, "2027-01-07", &[Day::Friday], plan, 1);
    assert!(desk.act(ANA, &back).is_ok());
    let after = desk.classes.all("2027-01-04", "2027-01-31");
    assert_eq!(
        times(&after),
        [
            "2027-01-08 18:00",
            "2027-01-15 18:00",
            "2027-01-22 18:00",
            "2027-01-29 18:00",
        ]
    );
    assert_eq!(mail(&mut desk.classes.office), []);
}

#[test]
fn a_clash_after_a_move_refuses_all_of_it_and_names_the_day() {
    let classes = Classes::open();
    let made = fridays(&classes, 2);
    classes.planned("2027-02-04", "18:00");
    let before = times(&classes.all("2027-01-04", "2027-02-10"));
    let plan = plan_of(&classes, "18:00", 2);
    let change = with_shift(&made.series_id, "2027-01-08", &[Day::Thursday], plan, -1);
    let refused = classes.office.act(ANA, &change);
    let day = "2027-02-04".to_owned();
    assert_eq!(day_of(refused), (ProblemCode::RoomTaken, day));
    assert_eq!(times(&classes.all("2027-01-04", "2027-02-10")), before);
    assert_eq!(classes.series().items.len(), 1);
}

#[test]
fn a_shift_leaves_what_was_changed_or_cancelled_by_hand_where_it_is() {
    let classes = Classes::open();
    let made = fridays(&classes, 2);
    let january = classes.all("2027-01-08", "2027-01-29");
    let moved_id = session_on(&january, "2027-01-15");
    let cancelled_id = session_on(&january, "2027-01-22");
    let by_hand = ChangeSession {
        studio_id: id(1),
        session_id: moved_id.clone(),
        day: "2027-01-20".into(),
        plan: classes.plan("10:00"),
        version: 1,
    };
    assert!(classes.office.act(ANA, &by_hand).is_ok());
    let stop = cancel(cancelled_id.clone());
    assert!(classes.office.act(ANA, &stop).is_ok());
    let plan = plan_of(&classes, "18:00", 2);
    let change = with_shift(&made.series_id, "2027-01-08", &[Day::Thursday], plan, -1);
    assert!(classes.office.act(ANA, &change).is_ok());
    let after = classes.all("2027-01-04", "2027-02-01");
    let moved = after.iter().find(|one| one.session_id == moved_id);
    assert_eq!(
        moved.map(|one| (one.when.day.to_string(), one.when.time.as_str())),
        Some(("2027-01-20".to_owned(), "10:00"))
    );
    let cancelled = after.iter().find(|one| one.session_id == cancelled_id);
    assert_eq!(
        cancelled.map(|one| one.state),
        Some(SessionState::Cancelled)
    );
    let days: Vec<_> = after.iter().map(|one| one.when.day.to_string()).collect();
    assert!(!days.iter().any(|day| day == "2027-01-14"));
    assert!(!days.iter().any(|day| day == "2027-01-21"));
}

#[test]
fn a_series_of_two_days_moves_across_the_week_without_losing_a_session() {
    let classes = Classes::open();
    let days = [Day::Saturday, Day::Sunday];
    let made = series_of(&classes, "2027-01-09", &days, "09:30");
    let before = until_may(&classes, "2027-01-09");
    let last = before.last().expect("a last session");
    assert_eq!(last.when.day.to_string(), "2027-05-02");
    let last_id = last.session_id.clone();
    let change = with_shift(
        &made.series_id,
        "2027-01-09",
        &[Day::Sunday, Day::Monday],
        classes.plan("09:30"),
        1,
    );
    assert!(classes.office.act(ANA, &change).is_ok());
    let after = until_may(&classes, "2027-01-09");
    assert_eq!(after.len(), before.len());
    none_cancelled(&after);
    assert_eq!(moved_to(&after, &last_id).as_deref(), Some("2027-05-03"));
    assert_eq!(
        times(&classes.all("2027-04-25", "2027-05-10")),
        [
            "2027-04-25 09:30",
            "2027-04-26 09:30",
            "2027-05-02 09:30",
            "2027-05-03 09:30",
        ]
    );
}

#[test]
fn a_series_of_two_days_moves_forward_by_six_without_losing_a_session() {
    let classes = Classes::open();
    let days = [Day::Saturday, Day::Sunday];
    let made = series_of(&classes, "2027-01-09", &days, "09:30");
    let before = until_may(&classes, "2027-01-09");
    let last = before.last().expect("a last session");
    assert_eq!(last.when.day.to_string(), "2027-05-02");
    let last_id = last.session_id.clone();
    let change = with_shift(
        &made.series_id,
        "2027-01-09",
        &[Day::Friday, Day::Saturday],
        classes.plan("09:30"),
        6,
    );
    assert!(classes.office.act(ANA, &change).is_ok());
    let after = until_may(&classes, "2027-01-09");
    assert_eq!(after.len(), before.len());
    none_cancelled(&after);
    assert_eq!(moved_to(&after, &last_id).as_deref(), Some("2027-05-08"));
    assert_eq!(
        times(&classes.all("2027-04-30", "2027-05-20")),
        [
            "2027-04-30 09:30",
            "2027-05-01 09:30",
            "2027-05-07 09:30",
            "2027-05-08 09:30",
        ]
    );
}

#[test]
fn every_second_week_moves_from_a_day_between_its_weeks() {
    let classes = Classes::open();
    let mut wanted = classes.every("2027-01-08", &[Day::Friday], "18:00");
    wanted.repeats.every_weeks = 2.into();
    let made: SeriesCreated = read(classes.office.act(ANA, &wanted));
    let before = until_may(&classes, "2027-01-08");
    let last_id = before.last().expect("a last session").session_id.clone();
    let mut change = with_shift(
        &made.series_id,
        "2027-01-11",
        &[Day::Thursday],
        classes.plan("18:00"),
        -1,
    );
    change.repeats.every_weeks = 2.into();
    assert!(classes.office.act(ANA, &change).is_ok());
    let after = until_may(&classes, "2027-01-08");
    assert_eq!(after.len(), before.len());
    none_cancelled(&after);
    assert_eq!(moved_to(&after, &last_id).as_deref(), Some("2027-04-29"));
    assert_eq!(
        times(&classes.all("2027-01-04", "2027-03-01")),
        [
            "2027-01-08 18:00",
            "2027-01-21 18:00",
            "2027-02-04 18:00",
            "2027-02-18 18:00",
        ]
    );
}

#[test]
fn every_second_week_across_the_week_border_is_refused() {
    let classes = Classes::open();
    let mut wanted = classes.every("2027-01-09", &[Day::Saturday, Day::Sunday], "09:30");
    wanted.repeats.every_weeks = 2.into();
    let made: SeriesCreated = read(classes.office.act(ANA, &wanted));
    let mut change = with_shift(
        &made.series_id,
        "2027-01-09",
        &[Day::Sunday, Day::Monday],
        classes.plan("09:30"),
        1,
    );
    change.repeats.every_weeks = 2.into();
    assert_eq!(
        wrong_fields(classes.office.act(ANA, &change)),
        ["shift_days"]
    );
    assert_eq!(classes.series().items.len(), 1);
}

#[test]
fn a_shift_names_its_wrong_fields() {
    let classes = Classes::open();
    let made = fridays(&classes, 2);
    let plan = plan_of(&classes, "18:00", 2);
    let good = with_shift(&made.series_id, "2027-01-08", &[Day::Thursday], plan, -1);
    let fields = |change: &ChangeSeries| wrong_fields(classes.office.act(ANA, change));
    let mut over = good.clone();
    over.shift_days = 7;
    assert_eq!(fields(&over), ["shift_days"]);
    let mut under = good.clone();
    under.shift_days = -7;
    assert_eq!(fields(&under), ["shift_days"]);
    let mut other_days = good.clone();
    other_days.repeats.days = vec![Day::Friday];
    assert_eq!(fields(&other_days), ["repeats.days"]);
    let mut short = good.clone();
    short.repeats.until = Some("2027-02-01".into());
    assert_eq!(fields(&short), ["repeats.until"]);
    let wanted = classes.every("2027-01-06", &[Day::Wednesday], "09:30");
    let made: SeriesCreated = read(classes.office.act(ANA, &wanted));
    let today = with_shift(
        &made.series_id,
        "2027-01-06",
        &[Day::Tuesday],
        classes.plan("09:30"),
        -1,
    );
    assert_eq!(fields(&today), ["from"]);
}

#[test]
fn the_reach_of_a_change_counts_what_would_move() {
    let desk = desk_with_clients();
    let classes = &desk.classes;
    let mut wanted = classes.every("2027-01-08", &[Day::Friday], "18:00");
    wanted.plan = plan_of(classes, "18:00", 1);
    wanted.repeats.until = Some("2027-01-31".into());
    let made: SeriesCreated = read(desk.act(ANA, &wanted));
    let january = classes.all("2027-01-08", "2027-01-31");
    let first = session_on(&january, "2027-01-08");
    let second = session_on(&january, "2027-01-15");
    let third = session_on(&january, "2027-01-22");
    let fourth = session_on(&january, "2027-01-29");
    books_and_waits(&desk, &first);
    books_and_waits(&desk, &second);
    books_and_waits(&desk, &third);
    assert!(desk.book(EVE, &fourth).is_ok());
    assert!(desk.act(ANA, &cancel(fourth)).is_ok());
    let series = &made.series_id;
    let reach: SeriesReach = read(reach_of(classes, series, 1, "2027-01-15"));
    let expected = SeriesReach {
        sessions: 2,
        bookings: 2,
        waiting: 1,
    };
    assert_eq!(reach, expected);
    classes.office.studio.script(
        "INSERT INTO studios VALUES
           ('stu_00000000020000000000000000', 'both', 'mer_00000000010000000000000000', 'y', 'Y', 'America/New_York',
            'en', '{}', 'open', 0, 1);",
    );
    let other = reach_of(classes, series, 2, "2027-01-15");
    assert_eq!(code(other), Some(ProblemCode::NotFound));
    assert_eq!(
        wrong_fields(reach_of(classes, series, 1, "2027-01-05")),
        ["from"]
    );
}
