//! Who hears that something changed.

use openmind_contract::sign_in::SetPassword;
use openmind_contract::tags::CreateTag;
use openmind_core::id::{AuthSession, Person};

use super::booking::{Desk, EVE};
use super::office::{ANA, BO, CY, Office};
use super::*;
use crate::live::{News, newest, news, topics};

fn heard_by(role: Option<Role>) -> Vec<String> {
    let roles = role.map(|role| RoleAt {
        role: HeldRole::Named(role),
        at: Scope::Company,
    });
    let actor = Actor::Person {
        id: id(BO),
        roles: roles.into_iter().collect(),
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    let session = id::<AuthSession>(1);
    let mut heard = topics(&actor, Some(&session)).unwrap();
    assert_eq!(heard.remove(0), format!("person:{}", id::<Person>(BO)));
    assert_eq!(heard.remove(0), format!("session:{session}"));
    heard
}

fn since(office: &Office, seq: i64) -> News {
    news(&office.studio.store, seq).unwrap()
}

#[test]
fn everyone_hears_only_of_what_they_may_see() {
    let nothing: [&str; 0] = [];
    assert_eq!(heard_by(None), nothing);
    assert_eq!(heard_by(Some(Role::Bookkeeper)), ["office"]);
    assert_eq!(heard_by(Some(Role::Instructor)), ["office", "schedule"]);
    let desk = ["office", "schedule", "people"];
    assert_eq!(heard_by(Some(Role::FrontDesk)), desk);
    assert_eq!(topics(&Actor::Visitor, None), None);
}

#[test]
fn a_change_is_told_once() {
    let office = Office::open();
    let before = newest(&office.studio.store).unwrap();
    assert!(office.act(ANA, &CreateTag::example()).is_ok());
    let first = since(&office, before);
    assert_eq!(first.tell, ["office".to_owned()].into());
    assert_eq!(first.close, [].into());
    assert_eq!(newest(&office.studio.store), Ok(first.seq));
    let again = since(&office, first.seq);
    assert_eq!((again.tell, again.seq), ([].into(), first.seq));
}

#[test]
fn who_gets_a_role_comes_in_again() {
    let office = Office::open();
    let before = newest(&office.studio.store).unwrap();
    assert!(office.give(ANA, CY, Role::Manager, None).is_ok());
    let cy = format!("person:{}", id::<Person>(CY));
    let news = since(&office, before);
    assert_eq!(news.close, [cy.clone()].into());
    assert_eq!(news.tell, [cy, "people".to_owned()].into());
}

#[test]
fn a_device_that_is_signed_out_hears_no_more() {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO events (kind, subject_kind, subject_id, actor_kind, event_json, at) VALUES
           ('SessionEnded', 'person', 'per_1', 'person', '{\"session\":\"aus_1\",\"v\":1}', 0)",
    );
    let news = since(&office, 0);
    assert_eq!(news.close, ["session:aus_1".to_owned()].into());
    assert_eq!(news.tell, [].into());
}

#[test]
fn a_new_password_ends_what_other_devices_hear() {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO auth_sessions (auth_session_id, person_id, token_hash, client, strength,
           created_at, last_seen_at, expires_at)
         VALUES ('aus_00000000010000000000000000', 'per_00000000010000000000000000', 'x', 'web',
           'password', 0, 0, 9000000000000)",
    );
    let before = newest(&office.studio.store).unwrap();
    assert!(office.act(ANA, &SetPassword::example()).is_ok());
    let gone = format!("session:{}", id::<AuthSession>(1));
    assert_eq!(since(&office, before).close, [gone].into());
}

#[test]
fn a_client_hears_of_their_own_booking_and_the_desk_of_all() {
    let desk = Desk::open();
    desk.give_pass(EVE, 10);
    let class = desk.class("2027-01-08", 3);
    let before = newest(&desk.classes.office.studio.store).unwrap();
    assert!(desk.book(EVE, &class).is_ok());
    let eve = format!("person:{}", id::<Person>(EVE));
    let heard = since(&desk.classes.office, before);
    let topics = [eve, "people".to_owned(), "schedule".to_owned()];
    assert_eq!(heard.tell, topics.into());
}
