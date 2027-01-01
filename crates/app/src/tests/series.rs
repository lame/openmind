//! What repeats: made ahead, changed from a day on, ended, and kept going by the jobs.

use openmind_contract::people::ArchivePerson;
use openmind_contract::schedule::{
    CancelSession, ChangeSeries, ChangeSession, CreateSeries, CreateSession, EndSeries, ListSeries,
    OfficeSession, Plan, Repeats, SeriesCreated, SeriesList,
};
use openmind_contract::typed::Typed;
use openmind_core::access::OwnWork;
use openmind_core::id::{Series, Studio as StudioKind};
use openmind_core::schedule::{Day, SessionState};

use super::code;
use super::office::{ANA, BO, CY, wrong};
use super::schedule::{Classes, day_of};
use super::second_factor::read;
use super::*;
use crate::jobs::run_at_once;

fn changed(series: &Id<Series>, from: &str, days: &[Day], plan: Plan) -> ChangeSeries {
    ChangeSeries {
        studio_id: id(1),
        series_id: series.clone(),
        from: from.to_owned().into(),
        repeats: weekly(days),
        plan,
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
