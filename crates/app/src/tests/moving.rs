//! Moving a studio away: the ticket, the old side's requests, and what it keeps.

use async_trait::async_trait;
use futures_util::{FutureExt, StreamExt};
use jiff::Timestamp;
use openmind_contract::moving::{
    EndMove, GetMove, MakeMoveTicket, MoveAsksOther, MoveGiveOver, MoveState, MoveStop, MoveTake,
    MoveTicketMade, OldOrNew,
};
use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_core::access::{Actor, ApiScope, HeldRole, Role, RoleAt, Scope, Strength};
use openmind_core::backup::Manifest;
use openmind_core::id::{Backup, Id, Merchant, Person};
use openmind_core::keys::{Purpose, token_hash};
use openmind_core::moving::{
    MoveTicket, NewSide, OldSide, OldState, Question, TICKET_LASTS, check_other,
};
use openmind_core::sign_in::after;
use openmind_ports::backups::{BucketEntry, BucketObject, BucketObjects, BucketPage};
use openmind_ports::ledger::LedgerBook as _;
use openmind_ports::repos::moves::NoKind;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::ServiceFault;
use openmind_testkit::messages::Mailbox;

use super::office::{ANA, BO, CY, Office};
use super::second_factor::read;
use super::telling::post;
use super::*;
use crate::moving::noes::{self, TextNo};
use crate::moving::old::{self, Looked, Standing, World};

const CLAIM: &str = "the-claim-of-the-new-side";
const NEW: &str = "https://new.example.com";
const OLD: &str = "https://studio.example";

fn with_factor(office: &Office) {
    office.studio.script(
        "INSERT OR IGNORE INTO authenticators (person_id, secret_sealed, last_step, confirmed_at)
         VALUES ('per_00000000010000000000000000', 'sealed', 1, 0);
         INSERT OR IGNORE INTO contact_points (contact_point_id, person_id, kind, value, is_primary, sign_in)
         VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email',
           'ana@example.com', 1, 1);
         INSERT OR IGNORE INTO role_grants (role_grant_id, person_id, role, granted_at)
         VALUES ('rol_00000000020000000000000000', 'per_00000000020000000000000000', 'owner', 0);
         INSERT OR IGNORE INTO contact_points (contact_point_id, person_id, kind, value, is_primary, sign_in)
         VALUES ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email',
           'bo@example.com', 1, 1);",
    );
}

fn make(office: &Office) -> MoveTicketMade {
    read(office.act(ANA, &MakeMoveTicket {}))
}

fn world(office: &Office) -> World {
    World {
        release: Some("2026.12.26".to_owned()),
        email_from: Some("studio@example.com".to_owned()),
        given: Values::default(),
        root_key_name: Some(office.studio.secrets.root.name()),
    }
}

fn visitor(office: &Office) -> Ask<'_> {
    Ask {
        now: office.now,
        ..office.studio.ask(&Actor::Visitor)
    }
}

fn take_body(ticket: &MoveTicket, claim: &str) -> MoveTake {
    let take = ticket.take();
    MoveTake {
        take: Token(Secret::new(take.reveal().to_owned())),
        origin: NEW.to_owned(),
        claim_hash: token_hash(claim),
    }
}

fn taken(office: &Office) -> (MoveTicket, String) {
    with_factor(office);
    let made = make(office);
    let text = made.ticket.0.reveal().to_owned();
    let ticket = MoveTicket::read(&text).unwrap();
    let ask = visitor(office);
    assert!(old::take(&office.studio.store, &take_body(&ticket, CLAIM), &ask).is_ok());
    (ticket, CLAIM.to_owned())
}

fn checked_backup(office: &Office, number: u8, at: Timestamp) -> Id<Backup> {
    let backup = id::<Backup>(number);
    let manifest = Manifest {
        form: openmind_core::backup::FORM,
        backup_id: backup.clone(),
        schema_version: 1,
        parts: 0,
        tables: Vec::new(),
        until: None,
        is_rebuilt: false,
        company: None,
    };
    let store = &office.studio.store;
    store
        .change(&mut |repos| {
            repos.backups().start(&backup, 1, at)?;
            repos.backups().checked(&manifest, 0)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    backup
}

fn reason_of<T>(outcome: Result<T, crate::action::Stop>) -> Option<String> {
    let stop = outcome.err()?;
    let refusal = match stop {
        crate::action::Stop::Refused(refusal) | crate::action::Stop::RefusedAndNoted(refusal) => {
            refusal
        }
        crate::action::Stop::Db(_) => return None,
    };
    refusal.params.get("reason").and_then(Param::as_text)
}

trait ParamText {
    fn as_text(&self) -> Option<String>;
}

impl ParamText for Param {
    fn as_text(&self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text.clone()),
            Self::Number(number) => Some(number.to_string()),
        }
    }
}

fn stop_code<T>(outcome: Result<T, crate::action::Stop>) -> Option<ProblemCode> {
    match outcome.err()? {
        crate::action::Stop::Refused(refusal) | crate::action::Stop::RefusedAndNoted(refusal) => {
            Some(refusal.code)
        }
        crate::action::Stop::Db(_) => None,
    }
}

fn stop_number(
    office: &Office,
    claim: &str,
    number: &str,
) -> Result<MoveStop, crate::action::Stop> {
    let stop = MoveStop {
        number: number.to_owned(),
    };
    let stopped = old::stop_work(&office.studio.store, claim, &stop, office.now)?;
    Ok(MoveStop {
        number: stopped.number,
    })
}

fn old_side(office: &Office) -> Option<OldSide> {
    let mut found = None;
    office
        .studio
        .store
        .look(&mut |repos| {
            found = repos.moves().old()?;
            Ok(())
        })
        .unwrap();
    found
}

#[test]
fn a_ticket_needs_an_owner_a_strong_sign_in_and_a_second_factor() {
    let office = Office::open();
    assert_eq!(
        code(office.act(ANA, &MakeMoveTicket {})),
        Some(ProblemCode::NeedsStrongSignIn)
    );
    let usual = Actor::Person {
        id: id(ANA),
        roles: vec![RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }],
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    assert_eq!(
        code(execute::<MakeMoveTicket>(
            &office.studio.store,
            &Ask {
                now: office.now,
                ..office.studio.ask(&usual)
            },
            Sent {
                input: Input::Json("{}"),
                idempotency_key: Some("one-key-of-the-owner"),
            },
        )),
        Some(ProblemCode::NeedsStrongSignIn)
    );
    assert_eq!(
        code(office.act(BO, &MakeMoveTicket {})),
        Some(ProblemCode::NotAllowed)
    );
    let agent = Actor::Agent {
        person: id(ANA),
        roles: vec![RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }],
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::ReadStudio],
    };
    assert_eq!(
        code(execute::<MakeMoveTicket>(
            &office.studio.store,
            &Ask {
                now: office.now,
                ..office.studio.ask(&agent)
            },
            Sent {
                input: Input::Json("{}"),
                idempotency_key: Some("a-key-of-the-agent"),
            },
        )),
        Some(ProblemCode::NeedsPerson)
    );
}

#[test]
fn a_ticket_is_refused_in_a_try_out() {
    let studio = Studio::empty();
    let now = Timestamp::UNIX_EPOCH;
    crate::try_out::settle(&studio.store, true, now).unwrap();
    let actor = Actor::Person {
        id: id(ANA),
        roles: vec![RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }],
        held_back: Vec::new(),
        strength: Strength::Strong,
    };
    let ask = Ask {
        now,
        ..studio.ask(&actor)
    };
    assert_eq!(
        code(execute::<MakeMoveTicket>(
            &studio.store,
            &ask,
            Sent {
                input: Input::Json("{}"),
                idempotency_key: Some("a-key-of-a-try-out"),
            },
        )),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn the_owner_makes_a_ticket_and_every_owner_hears_of_it() {
    let office = Office::open();
    with_factor(&office);
    let mail = Mailbox::default();
    let made = make(&office);
    let text = made.ticket.0.reveal();
    assert!(text.starts_with("openmind-move-1."));
    assert!(text.ends_with(OLD));
    assert_eq!(made.ends_at, after(office.now, TICKET_LASTS));
    let stored = old_side(&office).unwrap();
    assert_eq!(stored.state, OldState::Open);
    assert_eq!(stored.address, OLD);
    assert!(stored.sealed_root.is_some());
    assert_eq!(
        office
            .studio
            .count("SELECT count(*) AS n FROM events WHERE kind = 'MoveChanged'"),
        1
    );
    post(&office, office.now, &mail);
    let sent = mail.sent.borrow().clone();
    assert_eq!(sent.len(), 2);
    assert!(
        sent.iter()
            .all(|one| one.subject.contains("ticket to move"))
    );
}

#[test]
fn a_new_ticket_ends_the_one_before_and_the_owner_hears_when_it_is_taken() {
    let office = Office::open();
    with_factor(&office);
    let first = MoveTicket::read(make(&office).ticket.0.reveal()).unwrap();
    let second = MoveTicket::read(make(&office).ticket.0.reveal()).unwrap();
    let ask = visitor(&office);
    let store = &office.studio.store;
    assert_eq!(
        stop_code(old::take(store, &take_body(&first, CLAIM), &ask)),
        Some(ProblemCode::NotFound)
    );
    assert_eq!(old_side(&office).unwrap().state, OldState::Open);
    let taken = old::take(store, &take_body(&second, CLAIM), &ask).unwrap();
    assert_ne!(taken.sealed_root, "");
    let mail = Mailbox::default();
    post(&office, office.now, &mail);
    let sent = mail.sent.borrow().clone();
    let taken_mail: Vec<_> = sent
        .iter()
        .filter(|one| one.subject.contains("was taken"))
        .collect();
    assert_eq!(taken_mail.len(), 2);
    assert!(taken_mail.iter().all(|one| one.text.contains(NEW)));
    assert!(taken_mail.iter().all(|one| one.text.contains("root key")));
}

#[test]
fn only_an_owner_ends_the_ticket_and_only_until_it_stops() {
    let office = Office::open();
    with_factor(&office);
    let _ = make(&office);
    assert!(office.act(ANA, &EndMove {}).is_ok());
    assert!(old_side(&office).is_none());
    assert_eq!(
        code(office.look::<GetMove>(ANA)),
        Some(ProblemCode::NotFound)
    );
    let _ = taken(&office);
    assert_eq!(
        code(office.act(CY, &EndMove {})),
        Some(ProblemCode::NotAllowed)
    );
    assert!(stop_number(&office, CLAIM, "stop-1").is_ok());
    assert_eq!(
        code(office.act(ANA, &EndMove {})),
        Some(ProblemCode::WrongMoment)
    );
}

fn passkey_staff(office: &Office) {
    office.studio.script(
        "INSERT INTO passkeys VALUES
           ('cred-1', 'per_00000000020000000000000000', 'pub', 0, 'Phone', 0, NULL);
         INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         VALUES ('rol_00000000030000000000000000', 'per_00000000030000000000000000', 'instructor', 0);
         INSERT INTO passkeys VALUES
           ('cred-2', 'per_00000000030000000000000000', 'pub', 0, 'Laptop', 0, NULL);
         INSERT INTO authenticators (person_id, secret_sealed, last_step, confirmed_at)
         VALUES ('per_00000000030000000000000000', 'sealed', 1, 0);",
    );
}

fn taken_state(office: &Office) -> MoveState {
    let taken: MoveState = read(office.look::<GetMove>(ANA));
    assert_eq!(taken.state, OldState::Taken);
    assert_eq!(taken.taken_by.as_deref(), Some(NEW));
    assert!(taken.taken_at.is_some());
    assert!(taken.ends_at.is_some());
    taken
}

#[test]
fn get_move_shows_who_made_it_who_took_it_and_who_needs_a_passkey() {
    let office = Office::open();
    with_factor(&office);
    passkey_staff(&office);
    let made = make(&office);
    let open: MoveState = read(office.look::<GetMove>(ANA));
    assert_eq!(open.state, OldState::Open);
    assert_eq!(open.made_by, Some(id(ANA)));
    assert_eq!(open.passkey_only_people, vec!["Bo Eng".to_owned()]);
    assert_eq!(open.taken_by, None);
    assert_eq!(open.ends_at, Some(after(office.now, TICKET_LASTS)));
    let ticket = MoveTicket::read(made.ticket.0.reveal()).unwrap();
    let ask = visitor(&office);
    assert!(old::take(&office.studio.store, &take_body(&ticket, CLAIM), &ask).is_ok());
    let taken = taken_state(&office);
    assert_eq!(taken.passkey_only_people, vec!["Bo Eng".to_owned()]);
    assert_eq!(
        code(office.look::<GetMove>(CY)),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn the_settings_of_the_ledger_are_named_while_it_is_on() {
    let office = Office::open();
    with_factor(&office);
    make(&office);
    let named = || {
        let state: MoveState = read(office.look::<GetMove>(ANA));
        let names = state.settings_at_cloudflare.into_iter();
        names.filter(|name| name.starts_with("LEDGER_")).count()
    };
    assert_eq!(named(), 0);
    let store = &office.studio.store;
    let generation = "gen_00000000010000000000000000".parse().unwrap();
    store.begin(&generation, "here", office.now).unwrap();
    assert_eq!(named(), 5);
    store.turn_off(office.now).unwrap();
    assert_eq!(named(), 0);
}

#[test]
fn a_ticket_is_taken_once_and_opens_the_root_key() {
    let office = Office::open();
    with_factor(&office);
    let made = make(&office);
    let ticket = MoveTicket::read(made.ticket.0.reveal()).unwrap();
    let ask = visitor(&office);
    let store = &office.studio.store;
    let wrong = MoveTake {
        take: Token(Secret::new("not-the-take".to_owned())),
        ..take_body(&ticket, CLAIM)
    };
    assert_eq!(
        stop_code(old::take(store, &wrong, &ask)),
        Some(ProblemCode::NotFound)
    );
    let taken = old::take(store, &take_body(&ticket, CLAIM), &ask).unwrap();
    let root = ticket.open_root(&taken.sealed_root).unwrap();
    assert_eq!(
        root.text().reveal(),
        office.studio.secrets.root.text().reveal()
    );
    let other = MoveTake {
        origin: "https://other.example.com".to_owned(),
        ..take_body(&ticket, CLAIM)
    };
    assert_eq!(
        reason_of(old::take(store, &other, &ask)).as_deref(),
        Some("wrong_place")
    );
    assert!(old::take(store, &take_body(&ticket, "claim-2"), &ask).is_ok());
    assert!(old::state(store, "claim-2", &world(&office), 0, office.now).is_ok());
    assert_eq!(old_side(&office).unwrap().sealed_root, None);
    assert_eq!(
        reason_of(old::take(store, &take_body(&ticket, "claim-3"), &ask)).as_deref(),
        Some("taken")
    );
}

#[test]
fn a_take_with_a_bad_or_own_address_is_refused_and_leaves_nothing() {
    let office = Office::open();
    with_factor(&office);
    let made = make(&office);
    let ticket = MoveTicket::read(made.ticket.0.reveal()).unwrap();
    let ask = visitor(&office);
    let store = &office.studio.store;
    let bad = MoveTake {
        origin: "not an address".to_owned(),
        ..take_body(&ticket, CLAIM)
    };
    let own = MoveTake {
        origin: ask.origin.to_owned(),
        ..take_body(&ticket, CLAIM)
    };
    for body in [bad, own] {
        assert_eq!(
            stop_code(old::take(store, &body, &ask)),
            Some(ProblemCode::UnreadableRequest)
        );
        let side = old_side(&office).unwrap();
        assert_eq!(side.state, OldState::Open);
        assert!(side.taken_by.is_none());
    }
    let mail = Mailbox::default();
    post(&office, office.now, &mail);
    assert!(
        !mail
            .sent
            .borrow()
            .iter()
            .any(|one| one.subject.contains("was taken"))
    );
}

#[test]
fn a_stop_number_repeats_and_an_ended_one_is_refused() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let first = stop_number(&office, &claim, "stop-1").unwrap();
    let again = stop_number(&office, &claim, "stop-1").unwrap();
    assert_eq!(again, first);
    assert_eq!(
        reason_of(stop_number(&office, &claim, "stop-2")).as_deref(),
        Some("taken")
    );
    old::let_go(&office.studio.store, &claim, "stop-1", office.now).unwrap();
    assert_eq!(
        reason_of(stop_number(&office, &claim, "stop-1")).as_deref(),
        Some("stop_ended")
    );
    assert!(stop_number(&office, &claim, "stop-2").is_ok());
}

#[test]
fn a_backup_is_asked_and_work_stops_until_nothing_runs() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    let now = office.now;
    assert!(old::backup(store, &claim, now).is_ok());
    let stop = MoveStop {
        number: "stop-1".to_owned(),
    };
    old::stop_work(store, &claim, &stop, now).unwrap();
    let stopping = old::state(store, &claim, &world(&office), 1, now).unwrap();
    assert_eq!(stopping.state, OldState::Stopping);
    let stopped = old::state(store, &claim, &world(&office), 0, now).unwrap();
    assert_eq!(stopped.state, OldState::Stopped);
    old::let_go(store, &claim, "stop-1", now).unwrap();
    assert_eq!(old_side(&office).unwrap().state, OldState::Taken);
}

#[test]
fn give_over_refuses_an_old_or_unchecked_backup_and_answers_kept_noes() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    let now = office.now;
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        now,
    )
    .unwrap();
    old::state(store, &claim, &world(&office), 0, now).unwrap();
    let old_backup = checked_backup(
        &office,
        1,
        now.checked_sub(jiff::SignedDuration::from_hours(1))
            .unwrap(),
    );
    let asked = MoveGiveOver {
        number: "stop-1".to_owned(),
        backup_id: old_backup,
    };
    assert_eq!(
        reason_of(old::give_over(store, &claim, &asked, now)).as_deref(),
        Some("backup_too_old")
    );
    let unchecked = id::<Backup>(2);
    store
        .change(&mut |repos| {
            repos.backups().start(&unchecked, 1, now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    let asked = MoveGiveOver {
        number: "stop-1".to_owned(),
        backup_id: unchecked,
    };
    assert_eq!(
        reason_of(old::give_over(store, &claim, &asked, now)).as_deref(),
        Some("backup_not_checked")
    );
    let checked = checked_backup(&office, 3, now);
    let no = email_no(&office, now);
    assert!(noes::keep(store, &no).unwrap());
    let asked = MoveGiveOver {
        number: "stop-1".to_owned(),
        backup_id: checked,
    };
    let given = old::give_over(store, &claim, &asked, now).unwrap();
    assert_eq!(given.noes.len(), 1);
    assert_eq!(kept_count(&office), 1);
    assert_eq!(old_side(&office).unwrap().state, OldState::Moved);
    let again = old::give_over(store, &claim, &asked, now).unwrap();
    assert_eq!(again.noes.len(), 1);
    assert!(old::live(store, &claim, now).is_ok());
    assert!(old_side(&office).unwrap().heard_live);
}

#[test]
fn live_forgets_the_noes_given_over_and_keeps_the_later_ones() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    let now = office.now;
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        now,
    )
    .unwrap();
    old::state(store, &claim, &world(&office), 0, now).unwrap();
    let backup = checked_backup(&office, 3, now);
    let given = email_no(&office, now);
    assert!(noes::keep(store, &given).unwrap());
    let asked = MoveGiveOver {
        number: "stop-1".to_owned(),
        backup_id: backup,
    };
    old::give_over(store, &claim, &asked, now).unwrap();
    let late_at = after(now, jiff::SignedDuration::from_secs(1));
    let late = stop_text(&office, late_at);
    assert!(noes::keep(store, &late).unwrap());
    assert_eq!(kept_count(&office), 2);
    assert!(old::live(store, &claim, now).is_ok());
    assert_eq!(kept_count(&office), 1);
    let mut kept = Vec::new();
    store
        .look(&mut |repos| {
            kept = repos.moves().kept_noes()?;
            Ok(())
        })
        .unwrap();
    assert_eq!(kept[0].at, late_at);
}

#[test]
fn after_the_hour_it_moves_only_when_the_other_side_proves_that_it_works() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    let later = after(office.now, jiff::SignedDuration::from_hours(1));
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        office.now,
    )
    .unwrap();
    let looked = old::look(store, later, true).unwrap();
    assert!(matches!(looked, Looked::HourOver(_)));
    let moved = old::after_hour(store, later, true).unwrap();
    assert!(matches!(moved, Standing::Moved(_)));
    assert_eq!(old_side(&office).unwrap().state, OldState::Moved);
}

#[test]
fn the_hour_goes_on_when_the_other_side_does_not_work_or_someone_came_in() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    let later = after(office.now, jiff::SignedDuration::from_hours(1));
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        office.now,
    )
    .unwrap();
    let went_on = old::after_hour(store, later, false).unwrap();
    assert!(matches!(went_on, Standing::Run));
    let side = old_side(&office).unwrap();
    assert_eq!(side.state, OldState::Taken);
    assert_eq!(side.ended_stops, ["stop-1"]);

    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        office.now,
    )
    .unwrap();
    old::let_go(store, &claim, "stop-1", office.now).unwrap();
    let went_on = old::after_hour(store, later, true).unwrap();
    assert!(matches!(went_on, Standing::Run));
    assert_eq!(old_side(&office).unwrap().state, OldState::Taken);
}

#[test]
fn other_answers_the_proof_and_where_this_side_stands() {
    let office = Office::open();
    let root = &office.studio.secrets.root;
    let store = &office.studio.store;
    let now = office.now;
    let question = Question::new([7; 32], OLD.to_owned(), NEW.to_owned());
    let asked = MoveAsksOther {
        question: question.text(),
        from: NEW.to_owned(),
    };
    let works = old::other(store, (root, OLD), &asked, now).unwrap();
    assert_eq!(works.stands, OldOrNew::Works);
    assert!(check_other(
        root,
        &question,
        OLD,
        works.stands.as_str(),
        &works.proof
    ));

    let (_ticket, claim) = taken(&office);
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        now,
    )
    .unwrap();
    let shut = old::other(store, (root, OLD), &asked, now).unwrap();
    assert_eq!(shut.stands, OldOrNew::Shut);

    let bad = MoveAsksOther {
        question: "openmind-move-other-1.bad".to_owned(),
        from: NEW.to_owned(),
    };
    assert_eq!(
        stop_code(old::other(store, (root, OLD), &bad, now)),
        Some(ProblemCode::NotFound)
    );
    let wrong_from = MoveAsksOther {
        from: "https://elsewhere.example".to_owned(),
        ..asked.clone()
    };
    assert_eq!(
        stop_code(old::other(store, (root, OLD), &wrong_from, now)),
        Some(ProblemCode::NotFound)
    );
}

#[test]
fn other_says_arrived_on_a_new_side_and_moved_after_giving_over() {
    let office = Office::open();
    let root = &office.studio.secrets.root;
    let store = &office.studio.store;
    let now = office.now;
    let question = Question::new([8; 32], OLD.to_owned(), NEW.to_owned());
    let asked = MoveAsksOther {
        question: question.text(),
        from: NEW.to_owned(),
    };
    let new_side = NewSide::begin(OLD.to_owned(), NEW.to_owned(), "sealed".to_owned(), now);
    store
        .change(&mut |repos| {
            repos.moves().set_old(None, now)?;
            repos.moves().set_new(&new_side, now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    let arrived = old::other(store, (root, OLD), &asked, now).unwrap();
    assert_eq!(arrived.stands, OldOrNew::Arrived);

    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let store = &office.studio.store;
    let root = &office.studio.secrets.root;
    old::stop_work(
        store,
        &claim,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        now,
    )
    .unwrap();
    old::state(store, &claim, &world(&office), 0, now).unwrap();
    let backup = checked_backup(&office, 1, now);
    old::give_over(
        store,
        &claim,
        &MoveGiveOver {
            number: "stop-1".to_owned(),
            backup_id: backup,
        },
        now,
    )
    .unwrap();
    let moved = old::other(store, (root, OLD), &asked, now).unwrap();
    assert_eq!(moved.stands, OldOrNew::Moved);
}

struct FakeBucket(Vec<(String, Vec<u8>)>);

#[async_trait(?Send)]
impl BucketObjects for FakeBucket {
    async fn page(&self, cursor: Option<&str>, at_most: u32) -> Result<BucketPage, ServiceFault> {
        let all: Vec<_> = self
            .0
            .iter()
            .filter(|(name, _)| cursor.is_none_or(|last| name.as_str() > last))
            .collect();
        let limit = usize::try_from(at_most).unwrap_or(usize::MAX);
        let visible: Vec<_> = all.iter().take(limit).collect();
        let items: Vec<_> = visible
            .iter()
            .map(|(name, bytes)| BucketEntry {
                name: name.clone(),
                size_bytes: u64::try_from(bytes.len()).unwrap_or(0),
                etag: format!("e-{}", bytes.len()),
            })
            .collect();
        let cursor = (all.len() > visible.len())
            .then(|| items.last().map(|entry| entry.name.clone()))
            .flatten();
        Ok(BucketPage { items, cursor })
    }

    async fn object(&self, name: &str) -> Result<Option<BucketObject>, ServiceFault> {
        let found = self.0.iter().find(|(key, _)| key == name);
        Ok(found.map(|(_, bytes)| {
            let send = bytes.clone();
            BucketObject {
                etag: format!("e-{}", bytes.len()),
                size_bytes: u64::try_from(bytes.len()).unwrap_or(0),
                bytes: Box::pin(futures_util::stream::once(async move {
                    Ok::<_, ServiceFault>(send)
                })),
            }
        }))
    }
}

fn bucket_of(backup: &Id<Backup>) -> FakeBucket {
    FakeBucket(vec![
        ("media/a.jpg".to_owned(), b"picture".to_vec()),
        ("upkeep/door/x".to_owned(), b"door".to_vec()),
        ("upgrades/00001-00002.json".to_owned(), b"way".to_vec()),
        ("rebuilt/between".to_owned(), b"1".to_vec()),
        ("rebuilding/0000".to_owned(), b"copy".to_vec()),
        (format!("backups/{backup}/0000"), b"part".to_vec()),
        ("backups/bak_other/0000".to_owned(), b"old".to_vec()),
    ])
}

#[test]
fn names_leave_out_what_belongs_to_upkeep_and_backups() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let bucket = bucket_of(&id::<Backup>(1));
    let names = old::names(&bucket, &office.studio.store, &claim, None, office.now)
        .now_or_never()
        .unwrap()
        .unwrap();
    let found: Vec<_> = names
        .items
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(found, ["media/a.jpg"]);
}

#[test]
fn object_reads_only_plain_files_and_the_newest_checked_backup() {
    let office = Office::open();
    let (_ticket, claim) = taken(&office);
    let backup = checked_backup(&office, 1, office.now);
    let bucket = bucket_of(&backup);
    let store = &office.studio.store;
    let now = office.now;
    let found = old::object(&bucket, store, &claim, "media/a.jpg", now)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(found.etag, "e-7");
    let chunks = found.bytes.collect::<Vec<_>>().now_or_never().unwrap();
    let bytes: Vec<u8> = chunks
        .into_iter()
        .flat_map(Result::unwrap_or_default)
        .collect();
    assert_eq!(bytes, b"picture");
    let backup_name = format!("backups/{backup}/0000");
    assert!(
        old::object(&bucket, store, &claim, &backup_name, now)
            .now_or_never()
            .unwrap()
            .is_ok()
    );
    for refused in [
        "upkeep/door/x",
        "upgrades/00001-00002.json",
        "backups/bak_other/0000",
        "missing",
    ] {
        assert_eq!(
            stop_code(
                old::object(&bucket, store, &claim, refused, now)
                    .now_or_never()
                    .unwrap()
            ),
            Some(ProblemCode::NotFound),
            "{refused}"
        );
    }
}

fn email_no(office: &Office, at: Timestamp) -> openmind_ports::repos::moves::KeptNo {
    let root = &office.studio.secrets.root;
    let person = id::<Person>(ANA);
    let token = format!(
        "{}.{}",
        person.as_str(),
        root.mark_text(Purpose::StopMarketing, person.as_str())
    );
    noes::email_no(
        root,
        &token,
        "List-Unsubscribe=One-Click",
        (at, "203.0.113.7", 1),
    )
    .unwrap()
}

fn stop_text(office: &Office, at: Timestamp) -> openmind_ports::repos::moves::KeptNo {
    let root = &office.studio.secrets.root;
    let merchant = id::<Merchant>(1);
    let name = openmind_core::texting::answers_at(root, &merchant);
    let body = "From=%2B13055550123&Body=STOP";
    match noes::text_no(root, (&name, body), (at, "198.51.100.2", 1)) {
        TextNo::No(no) => *no,
        TextNo::NotOurs | TextNo::Other => panic!("not a no"),
    }
}

fn kept_count(office: &Office) -> i64 {
    office.studio.count("SELECT count(*) AS n FROM kept_noes")
}

#[test]
fn a_no_is_kept_answered_and_carried_out_twice_without_duplicate_events() {
    let office = Office::open();
    let now = office.now;
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary, sign_in)
         VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email',
           'ana@example.com', 1, 1),
           ('cnt_00000000030000000000000000', 'per_00000000010000000000000000', 'phone',
           '+13055550123', 1, 0);
         INSERT INTO consents (person_id, channel, purpose, state, evidence, at)
         VALUES ('per_00000000010000000000000000', 'email', 'marketing', 'granted', 'settings', 0),
           ('per_00000000010000000000000000', 'sms', 'service', 'granted', 'settings', 0),
           ('per_00000000010000000000000000', 'sms', 'marketing', 'granted', 'settings', 0);",
    );
    let email = email_no(&office, now);
    let phone = stop_text(&office, now);
    assert_eq!(email.kind, NoKind::Email);
    assert_eq!(phone.about, "+13055550123");
    let store = &office.studio.store;
    assert!(noes::keep(store, &email).unwrap());
    assert!(noes::keep(store, &phone).unwrap());
    let mut all = Vec::new();
    store
        .look(&mut |repos| {
            all = repos.moves().kept_noes()?;
            Ok(())
        })
        .unwrap();
    let given = noes::given_over(&all).unwrap();
    assert_eq!(given.noes.len(), 2);
    assert_ne!(given.noes[0].request, serde_json::Value::Null);

    let carry = |office: &Office| {
        office
            .studio
            .store
            .change(&mut |repos| {
                let noes = repos.moves().kept_noes()?;
                noes::carry_out(repos, &noes, (&Actor::Visitor, now))?;
                Ok(Ending::Keep)
            })
            .unwrap();
    };
    carry(&office);
    let events = office.studio.count("SELECT count(*) AS n FROM events");
    carry(&office);
    assert_eq!(
        office.studio.count("SELECT count(*) AS n FROM events"),
        events
    );
    let refused = "SELECT count(*) AS n FROM consents
                   WHERE state = 'refused' AND evidence = 'unsubscribe_link'";
    assert_eq!(office.studio.count(refused), 3);
    assert_eq!(kept_count(&office), 2);
}

/// What makes that Ana is no longer an owner who comes here.
const GONE: [&str; 3] = [
    "INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at)
     VALUES ('per_00000000010000000000000000', 'They fell out', 'per_00000000020000000000000000', 0)",
    "UPDATE role_grants SET revoked_at = 1
     WHERE person_id = 'per_00000000010000000000000000' AND role = 'owner'",
    "UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000010000000000000000'",
];

#[test]
fn a_ticket_ends_with_the_owner_who_made_it() {
    for gone in GONE {
        let office = Office::open();
        with_factor(&office);
        let ticket = MoveTicket::read(make(&office).ticket.0.reveal()).unwrap();
        office.studio.script(gone);
        let ask = visitor(&office);
        let late = old::take(&office.studio.store, &take_body(&ticket, CLAIM), &ask);
        assert_eq!(stop_code(late), Some(ProblemCode::NotFound), "{gone}");
        assert_eq!(old_side(&office), None);

        let office = Office::open();
        let (_, claim) = taken(&office);
        office.studio.script(gone);
        let stopped = stop_number(&office, &claim, "one");
        assert_eq!(stop_code(stopped), Some(ProblemCode::NotFound), "{gone}");
        assert_eq!(old_side(&office), None);
    }
}

#[test]
fn nothing_is_given_over_for_an_owner_who_is_kept_out_since_it_stopped() {
    let office = Office::open();
    let (_, claim) = taken(&office);
    let store = &office.studio.store;
    assert!(stop_number(&office, &claim, "one").is_ok());
    old::state(store, &claim, &world(&office), 0, office.now).unwrap();
    let backup_id = checked_backup(&office, 1, office.now);
    office.studio.script(GONE[0]);
    let asked = MoveGiveOver {
        number: "one".to_owned(),
        backup_id,
    };
    assert_eq!(
        stop_code(old::give_over(store, &claim, &asked, office.now)),
        Some(ProblemCode::NotFound)
    );
    // It can still go on as before, and then the ticket is worth nothing.
    old::let_go(store, &claim, "one", office.now).unwrap();
    assert!(old::state(store, &claim, &world(&office), 0, office.now).is_err());
    assert_eq!(old_side(&office), None);
}
