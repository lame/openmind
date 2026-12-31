//! Sealed copies of the companies' root keys.

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_core::keys::RootKey;

use super::*;
use crate::book::rows::text;
use crate::fake::offline_key;
use crate::health::{Trouble, watch};
use crate::run::SealedKey;

fn the_copy_opens(book: &Book<Sqlite>, platform: &Platform) -> crate::book::SealedKeyRow {
    let root_text = platform.secrets.borrow()["harbour-yoga"]["ROOT_SECRET"].clone();
    let rows = book.sealed_keys(OPERATOR, NOW).unwrap();
    assert_eq!(rows.len(), 1);
    let row = rows.into_iter().next().unwrap();
    assert_eq!(row.root_key, RootKey::read(&root_text).unwrap().name());
    assert_eq!(row.offline_key, offline_key().sealing_key().name());
    assert!(row.seen_at.is_some());
    let opened = offline_key().open("harbour-yoga", &row.sealed).unwrap();
    assert_eq!(opened.text().reveal(), root_text);
    assert_eq!(opened.name(), row.root_key);
    assert!(!format!("{row:?}").contains(&root_text));
    row
}

#[test]
fn a_company_copy_opens_to_its_root_key() {
    let (book, id, platform, _clock) = running();
    let row = the_copy_opens(&book, &platform);
    assert_eq!(row.instance_id, id);
    assert_eq!(row.company, "harbour-yoga");
}

#[test]
fn reading_the_copies_writes_an_audit_line() {
    let (book, _id, _platform, _clock) = running();
    let rows = book.sealed_keys(OPERATOR, NOW).unwrap();
    assert_eq!(rows.len(), 1);
    let audit = book.audit(20).unwrap();
    let found = audit.iter().any(|line| {
        line.action == "sealed_keys.read" && line.subject.is_none() && line.operator == OPERATOR
    });
    assert!(found);
}

#[test]
fn a_delete_removes_its_sealed_copies() {
    let (book, id, platform, clock) = running();
    assert_eq!(book.sealed_keys(OPERATOR, clock.now()).unwrap().len(), 1);
    begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    begin(&book, &id, Kind::Delete, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(book.sealed_keys(OPERATOR, clock.now()).unwrap(), Vec::new());
}

#[test]
fn a_health_look_without_a_copy_names_no_sealed_key() {
    let (book, id, platform, clock) = running();
    book.database()
        .transact(|tx| {
            tx.run(
                "DELETE FROM sealed_keys WHERE instance_id = ?",
                &[text(&id)],
            )
        })
        .unwrap();
    watch(&book, &platform, &clock)
        .now_or_never()
        .unwrap()
        .unwrap();
    let row = book
        .health()
        .unwrap()
        .into_iter()
        .find(|row| row.instance_id == id)
        .unwrap();
    assert_eq!(row.trouble, Some(Trouble::NoSealedKey));
}

#[test]
fn a_health_look_marks_a_seen_copy_as_seen_again() {
    let (book, id, platform, clock) = running();
    let before = book.sealed_keys(OPERATOR, clock.now()).unwrap()[0]
        .seen_at
        .unwrap();
    clock.pass(SignedDuration::from_mins(16));
    watch(&book, &platform, &clock)
        .now_or_never()
        .unwrap()
        .unwrap();
    let rows = book.sealed_keys(OPERATOR, clock.now()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].instance_id, id);
    assert!(rows[0].seen_at.unwrap() > before);
}

#[test]
fn a_copy_is_written_only_at_the_revision_it_was_read_with() {
    let (book, id, _platform, clock) = running();
    let operation_id = begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    let job = book
        .due(clock.now(), 6)
        .unwrap()
        .into_iter()
        .find(|job| job.instance_id == id)
        .unwrap();
    let copy = SealedKey {
        root_key: "root-key-made-up".to_owned(),
        offline_key: "offline-key-made-up".to_owned(),
        sealed: "1.AAAA".to_owned(),
    };
    let kept = book.kept(&operation_id, job.revision, &clock);
    kept.keep_sealed(&copy).now_or_never().unwrap().unwrap();
    assert_eq!(revision(&book, &operation_id), job.revision);
    book.wait_until(&operation_id, job.revision, clock.now())
        .unwrap();
    let stale = book.kept(&operation_id, job.revision, &clock);
    assert_eq!(
        stale.keep_sealed(&copy).now_or_never().unwrap(),
        Err(NotSaved)
    );
}
