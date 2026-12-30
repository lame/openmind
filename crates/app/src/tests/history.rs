//! One list of what happened with a client.

use openmind_contract::history::{ClientHistory, GetClientHistory};
use openmind_contract::notes::WriteNote;
use openmind_contract::people::{AddContact, ContactAddress};
use openmind_core::history::HistoryKind;
use openmind_core::id::Person;

use super::booking::{Desk, EVE};
use super::office::{ANA, BO, CY};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

fn history(desk: &Desk, before: &str) -> ClientHistory {
    let asked = format!("person_id={}{before}", id::<Person>(EVE));
    let office = &desk.classes.office;
    read(office.ask::<GetClientHistory>(CY, pairs(&asked)))
}

fn kinds(history: &ClientHistory) -> Vec<HistoryKind> {
    history.items.iter().map(|line| line.what).collect()
}

#[test]
fn it_tells_what_was_booked_and_changed_and_by_whom() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-08", 3);
    assert!(desk.book(EVE, &class).is_ok());
    desk.at("2027-01-05T15:00:00Z");
    let add = AddContact {
        person_id: id(EVE),
        address: ContactAddress::Phone {
            phone: "+12025550123".to_owned(),
        },
    };
    assert!(desk.act(CY, &add).is_ok());
    let note = WriteNote {
        person_id: id(EVE),
        ..WriteNote::example()
    };
    assert!(desk.act(CY, &note).is_ok());

    let told = history(&desk, "");
    // Not that there is a note: not everyone may read it.
    assert_eq!(
        kinds(&told),
        [HistoryKind::ContactsChanged, HistoryKind::Booked]
    );
    let by: Vec<_> = told.items.iter().map(|line| line.by.as_deref()).collect();
    assert_eq!(by, [Some("Cy Fox"), Some("Eve Hill")]);
    let session = told.items[1].session.as_ref().unwrap();
    assert_eq!(session.time_zone, "America/New_York");
    assert_eq!(told.next, None);
}

#[test]
fn it_tells_what_was_sent_and_nothing_that_was_not() {
    let desk = Desk::open();
    desk.classes.office.studio.script(
        r#"INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
             run_after, give_up_at, created_at)
           VALUES ('eff_1', 'TellOfBookings', '{}', 'background', 'a', 'safe', 'person:per_00000000050000000000000000', 'done', 1, 9, 0),
             ('eff_2', 'RemindOfVisit', '{}', 'background', 'b', 'safe', 'person:per_00000000050000000000000000', 'dropped', 2, 9, 0),
             ('eff_3', 'SendNotice', '{"about":{"notice":{"card":"declined"}}}', 'background', 'c', 'safe', 'person:per_00000000050000000000000000', 'done', 3, 9, 0),
             ('eff_4', 'SendNotice', '{"about":{"notice":"passkey_added"}}', 'background', 'd', 'safe', 'person:per_00000000050000000000000000', 'done', 4, 9, 0);"#
    );
    desk.classes.office.studio.script(
        "INSERT INTO auto_email_people (auto_email_id, studio_id, person_id, occasion, once_key,
           state, on_day, first_sent_at, created_at)
         VALUES ('a1', 'stu_00000000010000000000000000', 'per_00000000050000000000000000',
             'birthday', 'k1', 'sent', '2027-01-01', 5, 0),
           ('a2', 'stu_00000000010000000000000000', 'per_00000000050000000000000000',
             'birthday', 'k2', 'failed', '2027-01-02', 6, 0)",
    );
    let sent = [
        HistoryKind::SentCampaign,
        HistoryKind::SentSecurityNews,
        HistoryKind::SentCardNews,
        HistoryKind::SentBookingNews,
    ];
    assert_eq!(kinds(&history(&desk, "")), sent);
}

#[test]
fn a_long_one_comes_in_pages_that_cut_no_moment_in_two() {
    let desk = Desk::open();
    // Three things in each moment.
    desk.classes.office.studio.script(
        "WITH RECURSIVE n (i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 179)
         INSERT INTO events (kind, subject_kind, subject_id, actor_kind, event_json, at)
         SELECT 'PersonChanged', 'person', 'per_00000000050000000000000000', 'job', '{}', 1000 + i / 3 FROM n;"
    );
    let mut counted = 0;
    let mut before = String::new();
    loop {
        let page = history(&desk, &before);
        counted += page.items.len();
        let Some(next) = page.next else {
            break;
        };
        before = format!("&before={next}");
    }
    assert_eq!(counted, 180);
}

#[test]
fn only_those_who_know_all_clients_read_it() {
    let desk = Desk::open();
    let asked = format!("person_id={}", id::<Person>(EVE));
    let office = &desk.classes.office;
    assert!(office.ask::<GetClientHistory>(ANA, pairs(&asked)).is_ok());
    for person in [BO, EVE] {
        let outcome = office.ask::<GetClientHistory>(person, pairs(&asked));
        assert_eq!(code(outcome), Some(ProblemCode::NotAllowed));
    }
}
