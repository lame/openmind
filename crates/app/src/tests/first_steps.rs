//! What is left to set up, read from the studio itself.

use openmind_contract::first_steps::{FirstSteps, LeaveOutFirstStep};
use openmind_contract::services::CreateService;
use openmind_core::first_steps::{Part, Standing};

use super::office::{ANA, BO, Office};
use super::second_factor::read;
use super::*;
use crate::first_steps::GetFirstSteps;

fn steps(office: &Office) -> FirstSteps {
    read(office.look::<GetFirstSteps>(ANA))
}

fn stands(steps: &FirstSteps, part: Part) -> (Standing, Option<Part>) {
    let step = steps.items.iter().find(|step| step.part == part).unwrap();
    (step.standing, step.waits_for)
}

#[test]
fn a_part_is_done_once_it_is_there() {
    let office = Office::open();
    let before = steps(&office);
    assert_eq!(stands(&before, Part::Services), (Standing::Open, None));
    assert_eq!(
        stands(&before, Part::Timetable),
        (Standing::Open, Some(Part::Services))
    );
    assert!(office.act(ANA, &CreateService::example()).is_ok());
    let after = steps(&office);
    assert_eq!(stands(&after, Part::Services), (Standing::Done, None));
    assert_eq!(stands(&after, Part::Timetable), (Standing::Open, None));
}

#[test]
fn a_part_can_be_left_out_and_taken_up_again_but_not_the_opening() {
    let office = Office::open();
    let leave = |part, left_out| office.act(ANA, &LeaveOutFirstStep { part, left_out });
    let after: FirstSteps = read(leave(Part::Cards, true));
    assert_eq!(stands(&after, Part::Cards).0, Standing::LeftOut);
    assert!(leave(Part::Cards, true).is_ok());
    let after: FirstSteps = read(leave(Part::Cards, false));
    assert_eq!(stands(&after, Part::Cards).0, Standing::Open);
    assert_eq!(
        code(leave(Part::Opening, true)),
        Some(ProblemCode::WrongFields)
    );
    let other = LeaveOutFirstStep {
        part: Part::Cards,
        left_out: true,
    };
    assert_eq!(code(office.act(BO, &other)), Some(ProblemCode::NotAllowed));
}

const OFFER: &str = "INSERT INTO services VALUES
  ('svc_00000000010000000000000000', 'class', 'flow', '{}', 60, 10, 'in_person', NULL, NULL, 1);";

/// `state`, the day, and whether the studio is the open one.
fn one_class(state: &str, day: &str, studio: &str) -> String {
    format!(
        "INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on,
           local_time, capacity, state, place, version)
         VALUES ('ses_00000000010000000000000000', '{studio}', 'svc_00000000010000000000000000',
           0, 1, '{day}', '10:00', 10, '{state}', 'studio', 1);"
    )
}

fn series(until: &str) -> String {
    format!(
        "INSERT INTO series (series_id, service_id, studio_id, weekdays, every_weeks, local_time,
           minutes, capacity, from_on, until_on, made_until_on, version)
         VALUES ('ser_00000000010000000000000000', 'svc_00000000010000000000000000', '{OPEN}', 1, 1,
           '10:00', 60, 10, '2026-01-05', {until}, '2026-02-02', 1);"
    )
}

fn place(studio: &str) -> String {
    format!(
        "INSERT INTO locations VALUES ('loc_00000000010000000000000000', '{studio}', 'Harbour', '{{}}', NULL, 1);
         INSERT INTO rooms VALUES ('roo_00000000010000000000000000', 'loc_00000000010000000000000000', 'Big', 9, 0, NULL, 1);"
    )
}

fn rules(json: &str) -> String {
    format!("UPDATE studios SET policy_json = '{json}' WHERE studio_id = '{OPEN}';")
}

const OPEN: &str = "stu_00000000010000000000000000";
const CLOSED: &str = "stu_00000000130000000000000000";

#[test]
fn what_is_over_called_off_or_closed_does_not_count() {
    use Standing::{Done, Open};
    let cases = [
        (Part::Address, place(OPEN), Done),
        (Part::Address, place(CLOSED), Open),
        (Part::Rooms, place(OPEN), Done),
        (Part::Rooms, place(CLOSED), Open),
        (
            Part::Rooms,
            format!("{} UPDATE locations SET archived_at = 1;", place(OPEN)),
            Open,
        ),
        (Part::Rules, rules(r#"{"booking":{}}"#), Done),
        (Part::Rules, rules(r#"{"desk":{}}"#), Open),
        (Part::Timetable, one_class("open", "2030-01-01", OPEN), Done),
        (Part::Timetable, one_class("open", "2026-01-01", OPEN), Open),
        (
            Part::Timetable,
            one_class("cancelled", "2030-01-01", OPEN),
            Open,
        ),
        (
            Part::Timetable,
            one_class("open", "2030-01-01", CLOSED),
            Open,
        ),
        (Part::Timetable, series("NULL"), Done),
        (Part::Timetable, series("'2026-02-02'"), Open),
        (
            Part::Clients,
            "UPDATE people SET state = 'archived' WHERE given_name <> 'Ana';".into(),
            Open,
        ),
        (Part::Clients, String::new(), Done),
        (
            Part::Look,
            r##"UPDATE company SET brand_json = '{"color":"#336699"}';"##.into(),
            Done,
        ),
        (
            Part::Look,
            r#"UPDATE company SET brand_json = '{"color":null}';"#.into(),
            Open,
        ),
    ];
    for (part, script, standing) in cases {
        let office = Office::open();
        office.studio.script(format!("{OFFER} {script}").leak());
        let found = stands(&steps(&office), part).0;
        assert_eq!(found, standing, "{part:?} {script}");
    }
}
