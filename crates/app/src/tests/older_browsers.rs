//! Browsers whose connection a quantum computer could open later.

use openmind_contract::older_browsers::{BrowserDay, BrowserUse, NoteBrowser, SetOlderClients};
use openmind_contract::sign_in::FinishEmailSignIn;
use openmind_core::connection::{BrowserOf, OlderClients};
use openmind_core::sign_in::Client;

use super::office::{ANA, BO, CY, Office, on_website};
use super::sign_in::Desk;
use super::*;
use crate::older_browsers::{GetBrowserUse, check};

const OLD: Option<ProblemCode> = Some(ProblemCode::OldConnection);

/// What comes of a request by this one, over this connection.
fn comes_in(office: &Office, actor: &Actor, connection: Connection) -> Option<ProblemCode> {
    let ask = Ask {
        connection,
        ..office.studio.ask(actor)
    };
    check(&office.studio.store, &ask).err()
}

fn with_one_factor(actor: &Actor) -> Actor {
    let Actor::Person { id, roles, .. } = actor else {
        panic!("not a person");
    };
    Actor::Person {
        id: id.clone(),
        roles: Vec::new(),
        held_back: roles.clone(),
        strength: Strength::Fresh,
    }
}

fn use_of(office: &Office, days: u16) -> BrowserUse {
    let days = format!("days={days}");
    let sent = Sent {
        input: Input::Pairs(&days),
        idempotency_key: None,
    };
    let actor = office.person(ANA);
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&actor)
    };
    let answer = answer::<GetBrowserUse>(&office.studio.store, &ask, sent).unwrap();
    serde_json::from_str(&answer.body).unwrap()
}

#[test]
fn staff_are_refused_and_clients_are_not_until_the_studio_says_so() {
    let office = Office::open();
    let owner = office.person(ANA);
    let (on_the_website, _) = on_website(ANA);
    let clients = [office.person(BO), Actor::Visitor, on_the_website];
    assert_eq!(comes_in(&office, &owner, Connection::Older), OLD);
    let of_clients = |office: &Office, connection| {
        clients
            .iter()
            .map(|client| comes_in(office, client, connection))
            .collect::<Vec<_>>()
    };
    assert_eq!(of_clients(&office, Connection::Older), [None; 3]);
    let refuse = SetOlderClients {
        clients: OlderClients::Refuse,
    };
    office.act(ANA, &refuse).unwrap();
    assert_eq!(of_clients(&office, Connection::Older), [OLD; 3]);
    for connection in [Connection::PostQuantum, Connection::Unknown] {
        assert_eq!(of_clients(&office, connection), [None; 3]);
        assert_eq!(comes_in(&office, &owner, connection), None);
    }
    let warn = SetOlderClients {
        clients: OlderClients::Warn,
    };
    office.act(ANA, &warn).unwrap();
    assert_eq!(comes_in(&office, &Actor::Visitor, Connection::Older), None);
    assert_eq!(code(office.act(BO, &refuse)), Some(ProblemCode::NotAllowed));
}

#[test]
fn staff_are_refused_before_they_show_their_second_factor_too() {
    let office = Office::open();
    let held = with_one_factor(&office.person(ANA));
    assert_eq!(comes_in(&office, &held, Connection::Older), OLD);
    assert_eq!(comes_in(&office, &held, Connection::PostQuantum), None);
}

#[test]
fn whoever_works_here_cannot_sign_in_and_the_code_stays_good_for_another_browser() {
    let desk = Desk::open();
    let finish = |code: String, sent: &openmind_contract::sign_in::CodeSent, connection| {
        let finish = FinishEmailSignIn {
            challenge_id: sent.challenge_id.clone(),
            code: code.into(),
            client: Client::Web,
        };
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(&finish).unwrap()),
            idempotency_key: Some("press-number-of-this"),
        };
        desk.with(None, |ask| {
            let ask = Ask { connection, ..*ask };
            execute::<FinishEmailSignIn>(&desk.studio.store, &ask, sent)
        })
    };
    let sent = desk.start("bo@example.com").unwrap();
    // A client comes in.
    finish(desk.code(), &sent, Connection::Older).unwrap();
    desk.studio.script(
        "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         SELECT 'rol_00000000090000000000000000', person_id, 'admin', 0 FROM contact_points
         WHERE value = 'bo@example.com';",
    );
    let sent = desk.start("bo@example.com").unwrap();
    let typed = desk.code();
    assert_eq!(code(finish(typed.clone(), &sent, Connection::Older)), OLD);
    // A wrong code says nothing about who works here.
    assert_eq!(
        code(finish("0000-0000".to_owned(), &sent, Connection::Older)),
        Some(ProblemCode::WrongCode)
    );
    finish(typed, &sent, Connection::PostQuantum).unwrap();
}

#[test]
fn browsers_are_counted_by_day_and_kind_and_forgotten_after_a_year() {
    let mut office = Office::open();
    let note = |office: &Office, actor: &Actor, connection| {
        let sent = Sent {
            input: Input::Json("{}"),
            idempotency_key: Some(&format!(
                "press-number-{:05}-{connection:?}",
                office
                    .studio
                    .count("SELECT coalesce(sum(times), 0) AS n FROM browser_days",)
            )),
        };
        let ask = Ask {
            connection,
            now: office.now,
            ..office.studio.ask(actor)
        };
        execute::<NoteBrowser>(&office.studio.store, &ask, sent).unwrap();
    };
    note(&office, &office.person(ANA), Connection::Older);
    note(&office, &office.person(BO), Connection::PostQuantum);
    note(&office, &office.person(CY), Connection::PostQuantum);
    note(&office, &office.person(CY), Connection::Older);
    note(&office, &Actor::Visitor, Connection::Unknown);
    let day = |of, [post_quantum, older, unknown]: [u32; 3]| BrowserDay {
        on: "2027-01-05".to_owned(),
        of,
        post_quantum,
        older,
        unknown,
    };
    let seen = use_of(&office, 30);
    assert_eq!(seen.clients, OlderClients::Warn);
    assert_eq!(
        seen.items,
        [
            day(BrowserOf::Client, [2, 1, 0]),
            day(BrowserOf::Staff, [0, 1, 0]),
            day(BrowserOf::Visitor, [0, 0, 1]),
        ]
    );
    // It is not kept either that one of them was here.
    let sent = "SELECT count(*) AS n FROM command_receipts WHERE command = 'note_browser'";
    assert_eq!(office.studio.count(sent), 0);
    office.now = "2028-02-05T14:00:00Z".parse().unwrap();
    assert_eq!(use_of(&office, 366).items, []);
    note(&office, &Actor::Visitor, Connection::PostQuantum);
    let kept = "SELECT count(*) AS n FROM browser_days";
    assert_eq!(office.studio.count(kept), 1);
}

#[test]
fn a_page_learns_what_connection_its_browser_has() {
    let studio = Studio::set_up();
    let ask = Ask {
        connection: Connection::Older,
        ..studio.ask(&Actor::Visitor)
    };
    let text = answer::<GetInstance>(&studio.store, &ask, NOTHING).unwrap();
    let instance: Instance = serde_json::from_str(&text.body).unwrap();
    assert_eq!(instance.connection, Connection::Older);
}
