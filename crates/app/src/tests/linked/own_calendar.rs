//! Times for tasks in the calendar of a single person.

use openmind_contract::board::{TaskCreated, TaskPlan};
use openmind_contract::linked::{MyCalendar, SetMyWorkHours};
use openmind_core::access::Strength;
use openmind_core::board::TaskState;
use openmind_core::day_blocks::WorkHours;
use openmind_core::id::Task;

use super::super::accounts::block;
use super::super::board::called;
use super::super::office::CY;
use super::*;

const BOS: &str = "bo@example.com";
/// The clock of the office stands at Tuesday the 5th, nine in the morning in New York.
const NINE: &str = "2027-01-05T14:00:00Z";

impl Rig {
    pub(super) fn own(&self, person: u8) -> MyCalendar {
        read(self.classes.office.look::<GetMyCalendar>(person))
    }

    pub(super) fn has_to_do(
        &self,
        person: u8,
        title: &str,
        due_on: &str,
        minutes: u16,
    ) -> Id<Task> {
        let plan = TaskPlan {
            person_id: Some(id(person)),
            due_on: Some(due_on.parse().unwrap()),
            minutes: Some(minutes.into()),
            ..called(title)
        };
        let made = self.classes.office.adds(person, TaskState::Todo, plan);
        read::<TaskCreated>(made).task_id
    }

    fn connects_own(&self, person: u8, account: &str) -> Outcome {
        let start = StartConnection { apps: vec![OWN] };
        let started: ConnectionStarted = read(self.act_in((person, 1), &start));
        let code = self.google.says_yes(&started.address, account, None);
        self.act_in((person, 1), &brings(&started, &code))
    }

    /// What Bo's calendar has: titles with the hours of New York.
    fn blocks(&self) -> Vec<String> {
        let events = self.google.events().into_iter();
        let zone: openmind_core::zone::Zone = "America/New_York".parse().unwrap();
        let part = |event: &serde_json::Value, edge: &str| {
            let at = event[edge]["dateTime"].as_str().unwrap();
            zone.stamp(at.parse().unwrap())
        };
        events
            .map(|event| {
                let (from, until) = (part(&event, "start"), part(&event, "end"));
                format!("{} {}-{}", &from[8..10], &from[11..16], &until[11..16])
            })
            .collect()
    }

    fn event(&self, number: usize) -> String {
        self.google.events()[number]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// A quarter of an hour later, when it looks again by itself.
    fn looks_again(&self) {
        self.clock.pass(SignedDuration::from_mins(15));
        self.works();
    }
}

#[test]
fn tasks_get_times_around_everything_else() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-06", 60);
    // Bo teaches at eleven, and has something to do at nine.
    rig.classes.planned("2027-01-05", "11:00");
    rig.google.is_busy(NINE, "2027-01-05T15:00:00Z");
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    // Not before a quarter past ten, and half an hour before the class: too short. So after it.
    assert_eq!(rig.blocks(), ["05 12:30-13:30"]);
    assert_eq!(
        rig.google.calendars(),
        [("Tasks, Harbour Yoga".to_owned(), 1)]
    );
    let event = &rig.google.events()[0];
    assert_eq!(event["summary"], "Newsletter");
    let own = rig.own(BO).connection.unwrap();
    assert_eq!((own.state, own.trouble), (LinkState::Working, None));
}

#[test]
fn what_comes_between_moves_it() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-06", 60);
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.blocks(), ["05 09:00-10:00"]);
    // It has begun, so it stays. The next one is not there yet.
    rig.google.is_busy(NINE, "2027-01-05T15:00:00Z");
    rig.has_to_do(BO, "Invoices", "2027-01-06", 60);
    rig.works_later();
    assert_eq!(rig.blocks(), ["05 09:00-10:00", "05 10:15-11:15"]);
    rig.google
        .is_busy("2027-01-05T15:30:00Z", "2027-01-05T17:00:00Z");
    rig.looks_again();
    assert_eq!(rig.blocks(), ["05 09:00-10:00", "05 12:15-13:15"]);
}

#[test]
fn what_the_person_moves_stays_and_what_they_remove_does_not_come_back() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 60);
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    let event = rig.event(0);
    rig.google
        .moves(&event, "2027-01-07T20:00:00Z", "2027-01-07T21:00:00Z");
    rig.looks_again();
    assert_eq!(rig.blocks(), ["07 15:00-16:00"]);
    // Not even something else that they have to do then moves it.
    rig.google
        .is_busy("2027-01-07T20:00:00Z", "2027-01-07T21:00:00Z");
    rig.looks_again();
    assert_eq!(rig.blocks(), ["07 15:00-16:00"]);
    rig.google.removes(&event);
    rig.looks_again();
    rig.looks_again();
    assert_eq!(rig.blocks(), [""; 0]);
    // The next week, it is planned again.
    rig.clock.pass(SignedDuration::from_hours(6 * 24));
    rig.works();
    assert_eq!(rig.blocks().len(), 1);
}

#[test]
fn a_task_that_takes_longer_leaves_what_the_person_moved() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 60);
    rig.google.is_busy(NINE, "2027-01-05T15:00:00Z");
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.blocks(), ["05 10:15-11:15"]);
    rig.google.moves(
        &rig.event(0),
        "2027-01-07T20:00:00Z",
        "2027-01-07T21:00:00Z",
    );
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE tasks SET minutes = 120");
    rig.looks_again();
    rig.looks_again();
    let mut blocks = rig.blocks();
    blocks.sort();
    assert_eq!(blocks, ["05 10:15-11:15", "07 15:00-16:00"]);
}

#[test]
fn what_they_remove_stays_away_also_where_some_was_worked() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 120);
    let studio = &rig.classes.office.studio;
    studio.script(
        "INSERT INTO time_lines (time_line_id, studio_id, person_id, day, minutes, task_id, note, written_by, written_at)
         SELECT 'tln_1', studio_id, assigned_to, '2027-01-04', 60, task_id, '', assigned_to, 0 FROM tasks",
    );
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.blocks().len(), 1);
    rig.google.removes(&rig.event(0));
    rig.looks_again();
    rig.looks_again();
    assert_eq!(rig.blocks(), [""; 0]);
}

/// The copy knows a time that has moved since, and not the one that is there.
#[test]
fn after_a_restore_what_is_missing_is_planned_anew() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 60);
    rig.google.is_busy(NINE, "2027-01-05T15:00:00Z");
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    let studio = &rig.classes.office.studio;
    studio.script(
        "UPDATE task_blocks SET outside_event = 'one that is gone'; DELETE FROM own_calendars",
    );
    rig.looks_again();
    assert_eq!(rig.blocks(), ["05 10:15-11:15"]);
    assert_eq!(studio.count("SELECT count(*) AS n FROM task_blocks"), 1);
}

/// We took it out, and the answer was lost.
#[test]
fn what_we_take_out_does_not_seem_removed_by_the_person() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 60);
    rig.google.is_busy(NINE, "2027-01-05T15:00:00Z");
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE task_blocks SET state = 'leaving'");
    rig.google.removes(&rig.event(0));
    rig.looks_again();
    assert_eq!(rig.blocks(), ["05 10:15-11:15"]);
    assert_eq!(studio.count("SELECT count(*) AS n FROM task_blocks"), 1);
}

#[test]
fn a_finished_task_and_one_with_another_name_are_followed() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 60);
    rig.has_to_do(BO, "Invoices", "2027-01-08", 60);
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.titles(), ["Newsletter", "Invoices"]);
    rig.classes.office.studio.script(
        "UPDATE tasks SET title = 'Bills' WHERE title = 'Invoices';
         UPDATE tasks SET state = 'done', closed_at = 1 WHERE title = 'Newsletter';",
    );
    rig.works_later();
    assert_eq!(rig.titles(), ["Bills"]);
}

/// Such as after the answer was lost, or after the database was brought back from a copy.
#[test]
fn what_we_wrote_and_do_not_know_any_more_goes() {
    let rig = Rig::open();
    rig.has_to_do(BO, "Newsletter", "2027-01-08", 60);
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE task_blocks SET outside_event = 'other'; DELETE FROM task_blocks");
    // What the person added themselves stays.
    rig.google
        .moves("abcde", "2027-01-05T15:15:00Z", "2027-01-05T16:15:00Z");
    rig.looks_again();
    assert_eq!(
        rig.blocks(),
        ["05 09:15-09:45", "05 10:15-11:15", "05 11:30-12:00"]
    );
    rig.looks_again();
    assert_eq!(rig.blocks().len(), 3);
}

#[test]
fn they_keep_to_the_hours_of_the_person() {
    let rig = Rig::open();
    let usual = rig.own(BO);
    assert_eq!(
        (usual.hours, usual.connection),
        (WorkHours::default(), None)
    );
    let hours = WorkHours {
        days: vec![6],
        from: "18:00".parse().unwrap(),
        until: "20:00".parse().unwrap(),
    };
    let set = SetMyWorkHours {
        hours: hours.clone(),
    };
    rig.act_in((BO, 1), &set).unwrap();
    assert_eq!(rig.own(BO).hours, hours);
    rig.has_to_do(BO, "Newsletter", "2027-01-20", 60);
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.blocks(), ["09 18:00-19:00"]);
    let wrong = SetMyWorkHours {
        hours: WorkHours {
            days: vec![],
            ..hours
        },
    };
    assert_eq!(
        code(rig.act_in((BO, 1), &wrong)),
        Some(ProblemCode::WrongFields)
    );
}

/// Each has their own, beside the one of the company.
#[test]
fn nobody_else_sees_or_ends_the_calendar_of_a_person() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.connects_own(BO, BOS).unwrap();
    rig.connects_own(CY, "cy@example.com").unwrap();
    assert!(rig.list().iter().all(|info| info.app != OWN));
    assert_eq!(rig.state(CALENDAR).unwrap().account, MINE);
    assert_eq!(rig.own(ANA).connection, None);
    let own = rig.own(BO).connection.unwrap();
    assert_eq!(own.account, BOS);
    let ends = DisconnectApp {
        connection_id: own.connection_id,
    };
    assert_eq!(code(rig.act(&ends)), Some(ProblemCode::NotFound));
    assert_eq!(
        code(rig.act_in((CY, 1), &ends)),
        Some(ProblemCode::NotFound)
    );
    let company = DisconnectApp {
        connection_id: rig.state(CALENDAR).unwrap().connection_id,
    };
    assert_eq!(
        code(rig.act_in((BO, 1), &company)),
        Some(ProblemCode::NotAllowed)
    );
    rig.act_in((BO, 1), &ends).unwrap();
    assert_eq!(rig.own(BO).connection, None);
    assert!(rig.own(CY).connection.is_some());
}

#[test]
fn the_apps_of_the_company_are_not_for_everyone() {
    let rig = Rig::open();
    let start = |apps| code(rig.act_in((BO, 1), &StartConnection { apps }));
    assert_eq!(start(vec![CALENDAR]), Some(ProblemCode::NotAllowed));
    assert_eq!(start(vec![OWN, CALENDAR]), Some(ProblemCode::NotAllowed));
    let both = StartConnection {
        apps: vec![OWN, CALENDAR],
    };
    assert_eq!(code(rig.act(&both)), Some(ProblemCode::WrongFields));
}

#[test]
fn it_ends_with_the_work_of_the_person() {
    let rig = Rig::open();
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.google.allows(), 1);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE role_grants SET revoked_at = 1 WHERE person_id = (SELECT person_id FROM connections)");
    rig.works_later();
    assert_eq!(rig.google.allows(), 0);
    let left = "SELECT count(*) AS n FROM connections WHERE state <> 'removed'";
    assert_eq!(studio.count(left), 0);
}

#[test]
fn it_ends_at_once_for_whoever_is_kept_out() {
    let rig = Rig::open();
    rig.connects_own(BO, BOS).unwrap();
    rig.works();
    assert_eq!(rig.google.allows(), 1);
    rig.classes.office.act(ANA, &block(id(BO))).unwrap();
    rig.works();
    assert_eq!(rig.google.allows(), 0);
}

/// What opens the studio's account needs a second factor, whatever a person's own needs.
#[test]
fn to_disconnect_an_app_of_the_company_still_needs_a_second_factor() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    let Actor::Person { id, roles, .. } = rig.classes.office.person(ANA) else {
        panic!("a person");
    };
    let weak = Actor::Person {
        id,
        roles,
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    let ends = DisconnectApp {
        connection_id: rig.state(CALENDAR).unwrap().connection_id,
    };
    let studio = &rig.classes.office.studio;
    let input = serde_json::to_string(&ends).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some("a-weak-sign-in-tries-it"),
    };
    let tried = execute::<DisconnectApp>(&studio.store, &studio.ask(&weak), sent);
    assert_eq!(code(tried), Some(ProblemCode::NeedsStrongSignIn));
    assert!(rig.state(CALENDAR).is_some());
}
