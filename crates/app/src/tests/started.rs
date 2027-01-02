//! Long forms that are kept step by step, each for the person who types it.

use openmind_contract::services::CreateService;
use openmind_contract::started::{DropStarted, KeepStarted, StartedForms, StartedKept};
use openmind_core::started::{Answers, MOST_BYTES, Procedure};

use super::office::{ANA, BO, CY, Office};
use super::second_factor::read;
use super::*;
use crate::started::ListStarted;

fn says(name: &str, step: u32, version: u32) -> KeepStarted {
    KeepStarted {
        step: step.into(),
        answers: Answers::from([
            ("copy.name".to_owned(), vec![name.to_owned()]),
            ("on_sale".to_owned(), vec![]),
        ]),
        version,
        ..KeepStarted::example()
    }
}

fn forms(office: &Office, person: u8) -> StartedForms {
    read(office.look::<ListStarted>(person))
}

fn desk() -> Office {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         VALUES ('rol_00000000020000000000000000', 'per_00000000020000000000000000', 'manager', 0);",
    );
    office
}

#[test]
fn someone_goes_on_where_they_stopped_and_nobody_else_sees_it() {
    let office = desk();
    let kept: StartedKept = read(office.act(ANA, &says("Ten visits", 2, 0)));
    assert_eq!(kept.version, 1);
    let kept: StartedKept = read(office.act(ANA, &says("Twelve visits", 3, kept.version)));
    let [form] = <[_; 1]>::try_from(forms(&office, ANA).items).unwrap();
    assert_eq!((form.step, form.version), (3, kept.version));
    assert_eq!(form.answers["copy.name"], ["Twelve visits"]);
    // That a box was not ticked is known too.
    assert_eq!(form.answers["on_sale"].len(), 0);
    assert_eq!(forms(&office, BO).items.len(), 0);
    // A colleague's own one stands beside it.
    assert!(office.act(BO, &says("One visit", 2, 0)).is_ok());
    assert!(office.act(BO, &DropStarted::example()).is_ok());
    assert_eq!(forms(&office, ANA).items.len(), 1);
}

#[test]
fn what_another_device_kept_meanwhile_is_not_written_over() {
    let office = desk();
    assert!(office.act(ANA, &says("Ten visits", 2, 0)).is_ok());
    for old in [says("Five visits", 2, 0), says("Five visits", 2, 7)] {
        let refused = code(office.act(ANA, &old));
        assert_eq!(refused, Some(ProblemCode::ChangedMeanwhile));
    }
    // One for each thing that it is about.
    let other = KeepStarted {
        about: "stu_2".into(),
        ..says("Five visits", 2, 0)
    };
    assert!(office.act(ANA, &other).is_ok());
    let webinar = KeepStarted {
        procedure: Procedure::Webinar,
        ..says("Breathing", 2, 0)
    };
    assert!(office.act(ANA, &webinar).is_ok());
    assert_eq!(forms(&office, ANA).items.len(), 3);
}

#[test]
fn only_whoever_works_here_keeps_one_and_it_has_an_end() {
    let office = desk();
    let refused = code(office.act(CY, &says("Ten visits", 2, 0)));
    assert_eq!(refused, Some(ProblemCode::NotAllowed));
    assert_eq!(
        code(office.look::<ListStarted>(CY)),
        Some(ProblemCode::NotAllowed)
    );
    let long = says(&"a".repeat(MOST_BYTES), 2, 0);
    assert_eq!(code(office.act(ANA, &long)), Some(ProblemCode::WrongFields));
    let nowhere = says("Ten visits", 0, 0);
    assert_eq!(
        code(office.act(ANA, &nowhere)),
        Some(ProblemCode::WrongFields)
    );
}

#[test]
fn one_that_nobody_went_on_with_is_forgotten() {
    let mut office = desk();
    assert!(office.act(ANA, &says("Ten visits", 2, 0)).is_ok());
    for (day, left) in [("2027-03-05T14:00:00Z", 1), ("2027-03-08T14:00:00Z", 0)] {
        office.now = day.parse().unwrap();
        office.run_jobs();
        assert_eq!(forms(&office, ANA).items.len(), left, "{day}");
    }
}

/// Presses the last step of a form, which makes a service here.
fn last_step(office: &Office, person: u8, key: &str) -> Outcome {
    let actor = office.person(person);
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&CreateService::example()).unwrap()),
        idempotency_key: Some(key),
    };
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&actor)
    };
    execute::<CreateService>(&office.studio.store, &ask, sent)
}

fn services(office: &Office) -> i64 {
    office.studio.count("SELECT count(*) AS n FROM services")
}

#[test]
fn what_a_form_was_for_is_made_once_and_ends_it() {
    let office = desk();
    assert!(office.act(ANA, &says("Ten visits", 2, 0)).is_ok());
    assert!(office.act(ANA, &says("Ten visits", 3, 1)).is_ok());
    let key = "finish:product:2::0123456789";
    let first = last_step(&office, ANA, key).unwrap();
    assert_eq!(forms(&office, ANA).items.len(), 0);
    // The answer was lost, and the same try comes again.
    assert_eq!(last_step(&office, ANA, key).unwrap().body, first.body);
    // Another window still had it open.
    let other = last_step(&office, ANA, "finish:product:2::another-window");
    assert_eq!(code(other), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(services(&office), 1);
}

#[test]
fn a_last_step_that_is_refused_or_older_leaves_the_form() {
    let office = desk();
    assert!(office.act(BO, &says("Ten visits", 2, 0)).is_ok());
    assert!(office.act(BO, &says("Ten visits", 3, 1)).is_ok());
    let tries = [
        (
            ANA,
            "finish:product:2::not-their-own",
            ProblemCode::ChangedMeanwhile,
        ),
        (
            BO,
            "finish:product:1::an-older-one",
            ProblemCode::ChangedMeanwhile,
        ),
        (
            BO,
            "finish:course:2:stu_1:another",
            ProblemCode::ChangedMeanwhile,
        ),
        (
            BO,
            "finish:product:two::nonsense",
            ProblemCode::NeedsIdempotencyKey,
        ),
        (
            BO,
            "finish:something-else-again",
            ProblemCode::NeedsIdempotencyKey,
        ),
    ];
    for (person, key, refused) in tries {
        assert_eq!(
            code(last_step(&office, person, key)),
            Some(refused),
            "{key}"
        );
    }
    office.studio.script(
        "UPDATE role_grants SET role = 'front_desk' WHERE role_grant_id = 'rol_00000000020000000000000000';",
    );
    let refused = code(last_step(&office, BO, "finish:product:2::not-allowed"));
    assert_eq!(refused, Some(ProblemCode::NotAllowed));
    assert_eq!((forms(&office, BO).items.len(), services(&office)), (1, 0));
    // Nor is a newer one thrown away with an older one.
    assert!(office.act(BO, &DropStarted::example()).is_ok());
    assert_eq!(forms(&office, BO).items.len(), 1);
}
