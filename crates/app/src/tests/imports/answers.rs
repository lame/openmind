//! What the website's server passes on from the old system, compared with what we would say.

use openmind_contract::imports::{
    AnswerKeyMade, EndAnswerKey, GetPractice, MakeAnswerKey, Practice,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::import::Verdict;
use openmind_core::import::answers::{AHEAD, OLDEST, SaidAbout, SaidSide, Tally};
use openmind_core::keys::token_hash;
use openmind_testkit::mindbody::PASSWORD;
use serde_json::{Value, json};

use super::direct::{class, opened, pass_left};
use super::heard::keep_for;
use super::soon;
use super::*;
use crate::imports::answers::{self, News};
use crate::imports::job;

fn make_key(moving: &Moving) -> AnswerKeyMade {
    read(moving.office.act(
        ANA,
        &MakeAnswerKey {
            import_id: moving.import.clone(),
        },
    ))
}

fn end_key(moving: &Moving) {
    moving
        .office
        .act(
            ANA,
            &EndAnswerKey {
                import_id: moving.import.clone(),
            },
        )
        .unwrap();
}

fn practice(moving: &Moving) -> Practice {
    let asked = format!("import_id={}", moving.import);
    read(moving.office.ask::<GetPractice>(ANA, pairs(&asked)))
}

fn name(moving: &Moving) -> String {
    moving.import.as_str().to_owned()
}

fn hear(moving: &Moving, name: &str, key: Option<&str>, body: &Value) -> News {
    let body = serde_json::to_vec(body).unwrap();
    let actor = moving.office.person(ANA);
    let ask = Ask {
        now: moving.office.now,
        ..moving.office.studio.ask(&actor)
    };
    answers::hear(
        &moving.office.studio.store,
        &ask,
        name,
        (key, body.as_slice()),
    )
    .unwrap()
}

fn places(at: &str, class_id: &str, left: u32) -> Value {
    json!({
        "at": at,
        "said": { "type": "places", "classes": [{ "class_id": class_id, "left": left }] }
    })
}

fn client(at: &str, client_id: &str, classes: &[&str], passes: &[(&str, Option<u32>)]) -> Value {
    client_when(
        at,
        client_id,
        classes,
        passes,
        ("2028-01-01T00:00:00Z", "2020-01-01"),
    )
}

fn client_when(
    at: &str,
    client_id: &str,
    classes: &[&str],
    passes: &[(&str, Option<u32>)],
    (classes_until, passes_since): (&str, &str),
) -> Value {
    let passes: Vec<_> = passes
        .iter()
        .map(|(pass_id, left)| json!({ "pass_id": pass_id, "left": left }))
        .collect();
    json!({
        "at": at,
        "said": {
            "type": "client",
            "client_id": client_id,
            "classes_until": classes_until,
            "passes_since": passes_since,
            "classes": classes,
            "passes": passes,
        }
    })
}

fn rows(moving: &Moving, table: &str) -> usize {
    moving.all().get(table).map_or(0, Vec::len)
}

fn answer_places(
    moving: &Moving,
    name: &str,
    key: &str,
    (at, class_id, left): (&str, &str, u32),
) -> Practice {
    let said = places(at, class_id, left);
    assert_eq!(hear(moving, name, Some(key), &said), News::Taken);
    practice(moving)
}

fn answer_client(moving: &Moving, name: &str, key: &str, said: &Value) -> Practice {
    assert_eq!(hear(moving, name, Some(key), said), News::Taken);
    practice(moving)
}

fn only_difference(found: &Practice) -> &openmind_contract::imports::SaidDifference {
    assert_eq!(found.answers.differences.len(), 1);
    match found.answers.differences.first() {
        Some(one) => one,
        None => panic!("no difference"),
    }
}

fn without_answers(mut all: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    all.remove("old_answers");
    all.remove("old_answer_keys");
    all
}

#[test]
fn places_that_match_and_places_that_differ_are_kept() {
    let moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "8", 12));
    assert_eq!(
        found.answers.places,
        Tally {
            compared: 1,
            differ: 0
        }
    );
    assert_eq!(found.answers.differences.len(), 0);

    let found = answer_places(&moving, &name, &key, (&at, "8", 5));
    assert_eq!(
        found.answers.places,
        Tally {
            compared: 1,
            differ: 1
        }
    );
    let difference = only_difference(&found);
    assert!(matches!(difference.about, SaidAbout::Class { .. }));
    assert_eq!(difference.theirs, SaidSide::Places { left: 5 });
    assert_eq!(difference.ours, SaidSide::Places { left: 12 });
    assert_eq!(difference.at, moving.office.now);
    assert_eq!(difference.since, moving.office.now);
}

#[test]
fn clients_that_match_and_clients_that_differ_are_kept() {
    let moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let equal = client(&at, "100", &["5", "7"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &equal);
    assert_eq!(
        found.answers.clients,
        Tally {
            compared: 1,
            differ: 0
        }
    );
    assert_eq!(found.answers.differences.len(), 0);

    let different = client(&at, "100", &["7", "8"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &different);
    assert_eq!(
        found.answers.clients,
        Tally {
            compared: 1,
            differ: 1
        }
    );
    let difference = only_difference(&found);
    assert_eq!(
        difference.about,
        SaidAbout::Client {
            person_id: moving.eve(),
            person_name: "Eve Hill".to_owned(),
        }
    );
}

#[test]
fn a_pending_notice_skips_a_class() {
    let mut moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    moving.after_hours(1);
    assert!(keep_for(&moving, "8", "100", moving.office.now));
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "8", 12));
    assert_eq!(found.answers.skipped, 1);
    assert_eq!(found.answers.places.compared, 0);
    assert_eq!(found.answers.differences.len(), 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn a_pending_notice_skips_a_client() {
    let mut moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    moving.after_hours(1);
    assert!(keep_for(&moving, "8", "100", moving.office.now));
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let said = client(&at, "100", &["7"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.skipped, 1);
    assert_eq!(found.answers.clients.compared, 0);
    assert_eq!(found.answers.differences.len(), 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn unknown_and_past_numbers_keep_no_row() {
    let moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    for class_id in ["999", "5"] {
        let said = places(&at, class_id, 3);
        assert_eq!(hear(&moving, &name, Some(&key), &said), News::Taken);
    }
    let said = client(&at, "999", &[], &[]);
    assert_eq!(hear(&moving, &name, Some(&key), &said), News::Taken);
    let said = client(&at, "100", &["999"], &[]);
    assert_eq!(hear(&moving, &name, Some(&key), &said), News::Taken);
    let found = practice(&moving);
    assert_eq!(found.answers.unknown, 4);
    assert_eq!(found.answers.places.compared, 0);
    assert_eq!(found.answers.clients.compared, 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn a_later_equal_answer_clears_the_difference_and_newer_answers_win() {
    let mut moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    let first_at = moving.office.now;
    let found = answer_places(&moving, &name, &key, (&first_at.to_string(), "8", 5));
    assert_eq!(found.answers.places.differ, 1);

    moving.after_hours(1);
    let second_at = moving.office.now;
    let found = answer_places(&moving, &name, &key, (&second_at.to_string(), "8", 12));
    assert_eq!(found.answers.places.differ, 0);
    assert_eq!(found.answers.differences.len(), 0);
    assert_eq!(rows(&moving, "old_answers"), 1);

    // An older answer does not win over what is newer.
    let found = answer_places(&moving, &name, &key, (&first_at.to_string(), "8", 5));
    assert_eq!(found.answers.places.differ, 0);

    moving.after_hours(1);
    let third_at = moving.office.now;
    let found = answer_places(&moving, &name, &key, (&third_at.to_string(), "8", 5));
    let difference = only_difference(&found);
    assert_eq!(difference.since, third_at);
}

#[test]
fn an_answer_too_old_or_too_far_ahead_is_taken_and_not_compared() {
    let moving = Moving::brought();
    let key = make_key(&moving);
    let key = key.key.0.reveal().to_owned();
    let name = name(&moving);
    let now = moving.office.now;
    let second = jiff::SignedDuration::from_secs(1);
    let old = now
        .checked_sub(OLDEST)
        .unwrap()
        .checked_sub(second)
        .unwrap();
    let ahead = now.checked_add(AHEAD).unwrap().checked_add(second).unwrap();
    for at in [old, ahead] {
        let said = places(&at.to_string(), "8", 5);
        assert_eq!(hear(&moving, &name, Some(&key), &said), News::Taken);
    }
    let found = practice(&moving);
    assert_eq!(found.answers.places.compared, 0);
    assert_eq!(found.answers.unknown, 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn every_wrong_or_absent_key_gives_the_same_answer() {
    let moving = Moving::brought();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let said = places(&at, "8", 12);
    assert_eq!(hear(&moving, &name, None, &said), News::NotAllowed);
    assert_eq!(
        hear(&moving, &name, Some("oak.wrong"), &said),
        News::NotAllowed
    );
    let first = make_key(&moving).key.0.reveal().to_owned();
    assert_eq!(
        hear(&moving, &name, Some("oak.wrong"), &said),
        News::NotAllowed
    );
    let second = make_key(&moving).key.0.reveal().to_owned();
    assert_eq!(hear(&moving, &name, Some(&first), &said), News::NotAllowed);
    assert_eq!(hear(&moving, &name, Some(&second), &said), News::Taken);
    end_key(&moving);
    assert_eq!(hear(&moving, &name, Some(&second), &said), News::NotAllowed);

    let other = Moving::brought();
    let other_key = make_key(&other).key.0.reveal().to_owned();
    assert_eq!(
        hear(&moving, &name, Some(&other_key), &said),
        News::NotAllowed
    );
    let absent = "imp_00000000000000000000000000";
    assert_eq!(
        hear(&moving, absent, Some(&other_key), &said),
        News::NotAllowed
    );
    // Only the one right key kept its answer.
    assert_eq!(rows(&moving, "old_answers"), 1);
}

#[test]
fn an_answer_not_of_the_shape_is_unreadable() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let actor = moving.office.person(ANA);
    let ask = Ask {
        now: moving.office.now,
        ..moving.office.studio.ask(&actor)
    };
    let body = b"{\"at\":\"2027-01-05T14:00:00Z\",\"said\":{\"type\":\"other\"}}";
    let news = answers::hear(
        &moving.office.studio.store,
        &ask,
        &name,
        (Some(&key), body.as_slice()),
    )
    .unwrap();
    assert_eq!(news, News::Unreadable);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn only_whoever_runs_the_company_makes_a_key_and_the_key_is_in_no_table() {
    let moving = Moving::brought();
    let command = MakeAnswerKey {
        import_id: moving.import.clone(),
    };
    let refused = moving.office.act(BO, &command);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(!practice(&moving).answers.has_key);
    assert_eq!(rows(&moving, "old_answer_keys"), 0);

    let made = read::<AnswerKeyMade>(moving.office.act(ANA, &command));
    let key = made.key.0.reveal();
    assert!(key.starts_with("oak."));
    assert_eq!(key.strip_prefix("oak.").map(str::len), Some(43));
    assert_eq!(
        made.address,
        format!("https://studio.example/hooks/answers/{}", moving.import)
    );
    let all = moving.all();
    assert!(
        all.values().flatten().all(|row| !row.contains(key)),
        "the key itself stands in a table"
    );
    let keys = all.get("old_answer_keys").map_or(&[][..], Vec::as_slice);
    let [kept] = keys else {
        panic!("{keys:?}");
    };
    assert!(kept.contains(&token_hash(key)));
    assert!(practice(&moving).answers.has_key);
}

#[test]
fn nothing_is_sent_booked_or_charged() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let snapshot = |moving: &Moving| {
        let all = moving.all();
        ["effects", "orders", "journal_entries", "journal_lines"]
            .map(|table| all.get(table).cloned().unwrap_or_default())
    };
    let before = snapshot(&moving);
    let studio_before = without_answers(moving.all());
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let said = [
        places(&at, "8", 5),
        client(&at, "100", &["7", "8"], &[("55", left)]),
    ];
    for one in &said {
        assert_eq!(hear(&moving, &name, Some(&key), one), News::Taken);
    }
    assert_eq!(snapshot(&moving), before);
    assert_eq!(without_answers(moving.all()), studio_before);
}

#[test]
fn taking_the_import_back_leaves_no_answer_or_key() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    assert_eq!(
        hear(&moving, &name, Some(&key), &places(&at, "8", 12)),
        News::Taken
    );
    assert_eq!(rows(&moving, "old_answers"), 1);
    assert_eq!(rows(&moving, "old_answer_keys"), 1);
    assert!(moving.does_undo());
    assert_eq!(rows(&moving, "old_answers"), 0);
    assert_eq!(rows(&moving, "old_answer_keys"), 0);
    assert_eq!(
        hear(&moving, &name, Some(&key), &places(&at, "8", 12)),
        News::NotAllowed
    );
}

#[test]
fn a_clock_change_does_not_move_which_classes_are_still_to_come() {
    let moving = opened();
    moving.lets(|studio| {
        studio.classes[2]["StartDateTime"] = json!("2027-03-14T18:00:00");
        studio.classes[2]["EndDateTime"] = json!("2027-03-14T19:00:00");
    });
    let mut moving = moving;
    moving.connects(PASSWORD).unwrap();
    moving.does(ImportWork::Fetch);
    moving.decides();
    moving.does(ImportWork::Apply);
    moving.old.asked();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);

    moving.office.now = "2027-03-14T21:30:00Z".parse().unwrap();
    let at = moving.office.now.to_string();
    assert_eq!(
        hear(&moving, &name, Some(&key), &places(&at, "8", 12)),
        News::Taken
    );
    let found = practice(&moving);
    assert_eq!(found.answers.places.compared, 1);
    assert_eq!(found.answers.unknown, 0);
    assert_eq!(found.answers.places.differ, 0);

    moving.office.now = "2027-03-14T22:30:00Z".parse().unwrap();
    let at = moving.office.now.to_string();
    assert_eq!(
        hear(&moving, &name, Some(&key), &places(&at, "8", 12)),
        News::Taken
    );
    let found = practice(&moving);
    assert_eq!(found.answers.unknown, 1);
}

#[test]
fn a_client_without_our_id_is_unknown() {
    let moving = Moving::brought();
    moving.office.studio.script(
        "UPDATE import_rows SET our_id = NULL WHERE part = 'people' AND outside_id = '100'",
    );
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let said = client(&at, "100", &["7"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.unknown, 1);
    assert_eq!(found.answers.clients.compared, 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn a_client_difference_whose_person_is_gone_is_left_out() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let said = client(&at, "100", &["7", "8"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.differences.len(), 1);
    moving.office.studio.script(
        "UPDATE import_rows SET our_id = NULL WHERE part = 'people' AND outside_id = '100'",
    );
    let found = practice(&moving);
    assert_eq!(found.answers.differences.len(), 0);
}

#[test]
fn a_places_difference_keeps_its_class_after_its_row_is_dropped() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "7", 5));
    assert_eq!(found.answers.differences.len(), 1);
    moving
        .office
        .studio
        .script("DELETE FROM import_rows WHERE part = 'sessions' AND outside_id = '7'");
    let gone = "SELECT count(*) AS n FROM import_rows WHERE part = 'sessions' AND outside_id = '7' AND our_id IS NOT NULL";
    assert_eq!(moving.counts(gone), 0);
    let found = practice(&moving);
    let difference = only_difference(&found);
    let SaidAbout::Class { name, starts_at } = &difference.about else {
        panic!("{:?}", difference.about);
    };
    assert_eq!(name, "Flow");
    assert_eq!(starts_at.to_string(), "2027-01-06T23:00:00Z");
}

fn make_busy(moving: &Moving, fault: Option<&str>) {
    let id = moving.import.clone();
    let now = moving.office.now;
    job::change(&moving.office.studio.store, |repos| {
        let mut import = repos.imports().get(&id)?.unwrap();
        if let Some(fault) = fault {
            import.step = None;
            import.fault = Some(fault.to_owned());
        } else {
            let day: jiff::civil::Date = "2027-01-05".parse().unwrap();
            let round = import.round;
            let fetch = openmind_core::import::fetch::Fetch::classes(
                vec!["8".to_owned()],
                openmind_core::import::fetch::around_today(day),
            );
            import.step = Some(openmind_core::import::plan::Step::Fetch(fetch));
            if let Some(fetched) = import.fetched.as_mut() {
                fetched.soon = Some(openmind_core::import::plan::Soon {
                    at: now,
                    began_at: now,
                    round,
                    classes: vec!["8".to_owned()],
                    left: Vec::new(),
                    goes_on: true,
                    day,
                    asked: 1,
                    is_over: false,
                    stopped: false,
                });
            }
            import.fault = None;
        }
        repos.imports().change(&import)?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn an_answer_during_a_quick_reading_is_all_skipped() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    make_busy(&moving, None);
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "8", 12));
    assert_eq!(found.answers.skipped, 1);
    assert_eq!(found.answers.places.compared, 0);
    let left = pass_left(&moving, "55");
    let said = client(&at, "100", &["7"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.skipped, 2);
    assert_eq!(found.answers.clients.compared, 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn an_answer_while_the_import_is_stopped_is_all_skipped() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    make_busy(&moving, Some("gone_much"));
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "8", 12));
    assert_eq!(found.answers.skipped, 1);
    assert_eq!(found.answers.places.compared, 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn a_system_that_takes_visits_later_has_more_left() {
    let moving = Moving::brought();
    moving
        .office
        .studio
        .script("UPDATE imports SET future_uses = 'not_yet'");
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let later = left.map(|left| left.saturating_add(1));
    let equal = client(&at, "100", &["7"], &[("55", later)]);
    let found = answer_client(&moving, &name, &key, &equal);
    assert_eq!(found.answers.clients.differ, 0);
    assert_eq!(found.answers.differences.len(), 0);
    let different = client(&at, "100", &["7"], &[("55", left)]);
    let found = answer_client(&moving, &name, &key, &different);
    assert_eq!(found.answers.clients.differ, 1);
}

#[test]
fn a_pass_that_is_over_and_not_named_is_no_difference() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let said = client(&at, "100", &["7"], &[]);
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.clients.differ, 1);
    moving.office.studio.script(
        "UPDATE entitlements SET state = 'expired' WHERE entitlement_id =
           (SELECT our_id FROM import_rows WHERE part = 'passes' AND outside_id = '55')",
    );
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.clients.differ, 0);
    let named = client(&at, "100", &["7"], &[("55", Some(99))]);
    let found = answer_client(&moving, &name, &key, &named);
    assert_eq!(found.answers.clients.differ, 1);
}

#[test]
fn a_notice_since_the_daily_reading_leaves_passes_out_of_a_client_answer() {
    let (mut moving, notice_name) = soon::ready();
    soon::add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    let message = soon::created("m-book-pass", &at, 8, 9, "100");
    assert_eq!(
        soon::deliver(&moving, &notice_name, &message),
        crate::checkout::news::News::Taken
    );
    soon::advance(&mut moving, 5);
    moving.works();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let fewer = left.map(|left| left.saturating_sub(1));
    let same = client(&at, "100", &["7", "8"], &[("55", fewer)]);
    let found = answer_client(&moving, &name, &key, &same);
    assert_eq!(found.answers.clients.differ, 0);
    assert_eq!(found.answers.differences.len(), 0);
    let different = client(&at, "100", &["7"], &[("55", fewer)]);
    let found = answer_client(&moving, &name, &key, &different);
    assert_eq!(found.answers.clients.differ, 1);
    assert_eq!(found.answers.differences.len(), 1);
}

#[test]
fn an_answer_while_rows_wait_to_be_brought_over_is_skipped() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let people = "Client ID,First Name,Last Name,Email,Mobile Phone,Birth Date,Tags\n\
        104,Ida,Lee,ida@example.com,,,\n";
    moving.brings(ImportPart::People, people);
    moving.does(ImportWork::Read);
    assert!(
        moving
            .view()
            .counts
            .iter()
            .any(|count| count.verdict == Verdict::Create)
    );
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "8", 12));
    assert_eq!(found.answers.skipped, 1);
    assert_eq!(found.answers.places.compared, 0);
    assert_eq!(rows(&moving, "old_answers"), 0);
}

#[test]
fn a_named_pass_that_is_not_here_is_unknown_and_no_difference() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let said = client(&at, "100", &["7"], &[("55", left), ("999", Some(6))]);
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(found.answers.unknown, 1);
    assert_eq!(
        found.answers.clients,
        Tally {
            compared: 1,
            differ: 0
        }
    );
    assert_eq!(found.answers.differences.len(), 0);
}

#[test]
fn a_class_with_a_lost_booking_is_skipped_for_places() {
    let moving = Moving::brought();
    moving.office.studio.script(
        "UPDATE import_rows SET verdict = 'left_out'
         WHERE part = 'bookings' AND outside_id = '3'",
    );
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "7", 10));
    assert_eq!(found.answers.skipped, 1);
    assert_eq!(found.answers.places.compared, 0);
    assert_eq!(found.answers.differences.len(), 0);
}

#[test]
fn the_client_answer_limits_the_classes_and_passes_of_both_sides() {
    let moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let left = pass_left(&moving, "55");
    let early = client_when(&at, "100", &[], &[], ("2027-01-06T22:00:00Z", "2027-01-01"));
    let found = answer_client(&moving, &name, &key, &early);
    assert_eq!(found.answers.clients.differ, 0);
    let late = client_when(&at, "100", &[], &[], ("2027-01-07T00:00:00Z", "2027-01-01"));
    let found = answer_client(&moving, &name, &key, &late);
    assert_eq!(found.answers.clients.differ, 1);
    let named = client_when(
        &at,
        "100",
        &["7"],
        &[("55", left)],
        ("2028-01-01T00:00:00Z", "2020-01-01"),
    );
    let found = answer_client(&moving, &name, &key, &named);
    assert_eq!(found.answers.clients.differ, 0);
    let after = client_when(
        &at,
        "100",
        &["7"],
        &[],
        ("2028-01-01T00:00:00Z", "2027-01-01"),
    );
    let found = answer_client(&moving, &name, &key, &after);
    assert_eq!(found.answers.clients.differ, 0);
    let before = client_when(
        &at,
        "100",
        &["7"],
        &[],
        ("2028-01-01T00:00:00Z", "2026-11-01"),
    );
    let found = answer_client(&moving, &name, &key, &before);
    assert_eq!(found.answers.clients.differ, 1);
}

#[test]
fn a_private_session_that_takes_visits_later_adds_them_back() {
    let moving = opened();
    moving.has_private_sessions();
    moving.office.studio.script(
        r#"INSERT INTO products VALUES ('prd_00000000080000000000000000',
             'mer_00000000010000000000000000', 'pack', '{"en":{"name":"Ten classes"}}',
             '{"type":"pack","uses":10,"valid":{"starts":"purchase","lasts":{"type":"forever"}}}',
             'none', NULL, NULL, 0, 1, NULL);
           INSERT INTO product_coverage (product_id, line, appointment_option_id) VALUES
             ('prd_00000000080000000000000000', 0, NULL),
             ('prd_00000000080000000000000000', 1, 'opt_00000000090000000000000000');"#,
    );
    moving.lets(|studio| {
        studio.staff = vec![json!({ "Id": 4, "Name": "Ana Diaz" })];
        studio.kinds = vec![json!({ "Id": 3, "Name": "Private" })];
        studio.appointments.push(json!({
            "Id": 9,
            "ClientId": "100",
            "Status": "Booked",
            "StartDateTime": "2027-01-08T10:00:00",
            "EndDateTime": "2027-01-08T11:00:00",
            "SessionTypeId": 3,
            "StaffId": 4,
            "ClientServiceId": 55,
        }));
    });
    moving.connects(PASSWORD).unwrap();
    moving.does(ImportWork::Fetch);
    moving.decides();
    let run = openmind_contract::imports::RunImport {
        import_id: moving.import.clone(),
        work: ImportWork::Apply,
        visits_taken_when_booked: Some(false),
    };
    assert!(moving.office.act(ANA, &run).is_ok());
    moving.works();
    assert_eq!(pass_left(&moving, "55"), Some(5));
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let at = moving.office.now.to_string();
    let said = client_when(
        &at,
        "100",
        &["7"],
        &[("55", Some(7))],
        ("2028-01-01T00:00:00Z", "2026-01-01"),
    );
    let found = answer_client(&moving, &name, &key, &said);
    assert_eq!(
        found.answers.clients,
        Tally {
            compared: 1,
            differ: 0
        }
    );
    assert_eq!(found.answers.differences.len(), 0);
}

#[test]
fn a_notice_removes_the_answers_that_it_explains_and_keeps_older_ones() {
    let mut moving = soon::with_studio(|studio| {
        studio.classes.push(class(6, "2027-01-20", 0));
    });
    soon::put_key(&moving);
    let notice_name = soon::connection(&moving);
    soon::advance(&mut moving, 1);
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let now = moving.office.now;
    let older = now
        .checked_sub(jiff::SignedDuration::from_mins(5))
        .unwrap()
        .to_string();
    let old = places(&older, "6", 12);
    assert_eq!(hear(&moving, &name, Some(&key), &old), News::Taken);
    let at = now.to_string();
    let on_class = places(&at, "8", 5);
    assert_eq!(hear(&moving, &name, Some(&key), &on_class), News::Taken);
    let on_client = client(&at, "100", &["7", "8"], &[]);
    assert_eq!(hear(&moving, &name, Some(&key), &on_client), News::Taken);
    let found = practice(&moving);
    assert_eq!(found.answers.differences.len(), 2);
    let message = soon::created("m-explain", &at, 8, 9, "100");
    assert_eq!(
        soon::deliver(&moving, &notice_name, &message),
        crate::checkout::news::News::Taken
    );
    let found = practice(&moving);
    assert_eq!(found.answers.differences.len(), 0);
    assert_eq!(rows(&moving, "old_answers"), 1);
}

#[test]
fn a_class_that_has_begun_is_no_difference_but_still_compared() {
    let mut moving = Moving::brought();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    moving.office.now = "2027-01-06T22:59:00Z".parse().unwrap();
    let at = moving.office.now.to_string();
    let found = answer_places(&moving, &name, &key, (&at, "7", 5));
    assert_eq!(
        found.answers.places,
        Tally {
            compared: 1,
            differ: 1
        }
    );
    assert_eq!(found.answers.differences.len(), 1);
    moving.office.now = "2027-01-06T23:00:00Z".parse().unwrap();
    let found = practice(&moving);
    assert_eq!(
        found.answers.places,
        Tally {
            compared: 1,
            differ: 0
        }
    );
    assert_eq!(found.answers.differences.len(), 0);
}

#[test]
fn a_pass_difference_stays_when_only_classes_are_compared() {
    let (mut moving, notice_name) = soon::ready();
    let key = make_key(&moving).key.0.reveal().to_owned();
    let name = name(&moving);
    let now = moving.office.now;
    let older = now
        .checked_sub(jiff::SignedDuration::from_mins(5))
        .unwrap()
        .to_string();
    let left = pass_left(&moving, "55");
    let fewer = left.map(|left| left.saturating_sub(1));
    let older_said = client(&older, "100", &["7"], &[("55", fewer)]);
    let found = answer_client(&moving, &name, &key, &older_said);
    assert_eq!(found.answers.clients.differ, 1);
    let before = only_difference(&found);
    let since = before.since;
    assert_eq!(
        before.theirs,
        SaidSide::Client {
            classes: vec!["7".to_owned()],
            passes: vec![openmind_core::import::answers::SaidPass {
                pass_id: "55".to_owned(),
                left: fewer,
            }],
        }
    );
    soon::add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    let notice = soon::created("m-pass-diff", &at, 8, 9, "100");
    assert_eq!(
        soon::deliver(&moving, &notice_name, &notice),
        crate::checkout::news::News::Taken
    );
    soon::advance(&mut moving, 5);
    moving.works();
    let at = moving.office.now.to_string();
    let class_only = client(&at, "100", &["7", "8"], &[]);
    let found = answer_client(&moving, &name, &key, &class_only);
    put_pass_difference_check(&found, &since);
}

fn put_pass_difference_check(found: &Practice, since: &jiff::Timestamp) {
    let difference = only_difference(found);
    assert_eq!(difference.since, *since);
    assert_eq!(
        difference.theirs,
        SaidSide::Client {
            classes: vec!["7".to_owned(), "8".to_owned()],
            passes: vec![openmind_core::import::answers::SaidPass {
                pass_id: "55".to_owned(),
                left: Some(6)
            }],
        }
    );
    assert_eq!(
        difference.ours,
        SaidSide::Client {
            classes: vec!["7".to_owned(), "8".to_owned()],
            passes: vec![openmind_core::import::answers::SaidPass {
                pass_id: "55".to_owned(),
                left: Some(7)
            }],
        }
    );
}
