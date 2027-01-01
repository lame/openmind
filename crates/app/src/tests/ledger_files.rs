//! Uploaded files at the other company.

use std::slice;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_core::ledger::{LOCKED_FOR, files_folder, open_part};
use openmind_core::sign_in::after;
use openmind_ports::ambient::Clock as _;
use openmind_ports::backups::Archive;
use openmind_ports::ledger::{FailedProof, Ledger as _, LedgerBook as _};
use openmind_ports::service::ServiceFault;

use super::ledger::{HOUR, Line};
use super::*;
use crate::backups::{Stuck, company_of};
use crate::ledger::{CareTools, tend};

const DAY: SignedDuration = SignedDuration::from_hours(24);
const PICTURE: &str = "fil_00000000010000000000000000/0";
const SMALL: &str = "fil_00000000020000000000000000/0";
const CLIP: [&str; 3] = [
    "fil_00000000030000000000000000/0",
    "fil_00000000030000000000000000/1",
    "fil_00000000030000000000000000/2",
];
const IMPORT: [&str; 2] = [
    "fil_00000000040000000000000000/0",
    "fil_00000000040000000000000000/1",
];
/// A part that came before the rest of its file did.
const HALF: &str = "fil_00000000050000000000000000/0";

fn all() -> Vec<&'static str> {
    [&[PICTURE, SMALL], &CLIP[..], &IMPORT].concat()
}

impl Line {
    fn uploads(&self) {
        for sql in [
            "INSERT INTO files (file_id, r2_key, purpose, media_type, bytes, sha256, visibility,
               created_at)
             VALUES ('fil_00000000010000000000000000', '1', 'image', 'image/png', 9, 'a', 'staff', 1),
               ('fil_00000000020000000000000000', '2', 'image', 'image/png', 9, 'b', 'staff', 1),
               ('fil_00000000030000000000000000', '3', 'video_master', 'video/mp4', 21, 'c', 'staff',
                 1)",
            "INSERT INTO clips (file_id, seconds, part_bytes)
             VALUES ('fil_00000000030000000000000000', 4, 10)",
            "INSERT INTO media_items (media_item_id, file_id, title, alt_text, people, credit, width,
               height, created_at, version)
             VALUES ('med_1', 'fil_00000000010000000000000000', 'Mats', '', 'nobody', '', 2, 2, 1, 1),
               ('med_3', 'fil_00000000030000000000000000', 'Clip', '', 'nobody', '', 2, 2, 1, 1)",
            "INSERT INTO small_pictures (media_item_id, small_file_id)
             VALUES ('med_1', 'fil_00000000020000000000000000')",
            "INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state,
               round, started_by, started_at)
             SELECT 'imp_1', merchant_id, studio_id, 'csv', 'not_yet', 'open', 1, person_id, 1
             FROM studios, people LIMIT 1",
            "INSERT INTO import_files (file_id, import_id, name, bytes, part_bytes, parts_here,
               added_at)
             VALUES ('fil_00000000040000000000000000', 'imp_1', 'clients.csv', 30, 10, 2, 1)",
        ] {
            self.run(sql);
        }
        for part in all().into_iter().chain([HALF]) {
            self.keeps(part);
        }
    }

    fn keeps(&self, part: &str) {
        let bytes = format!("what is in {part}").into_bytes();
        let mut bucket = self.shelf.kept.borrow_mut();
        bucket.insert(part.to_owned(), bytes);
    }

    fn holds(&self) -> Vec<String> {
        let bucket = self.shelf.kept.borrow();
        let names = bucket.keys().filter(|name| name.starts_with("fil_"));
        names.cloned().collect()
    }

    fn loses_its_bucket(&self) {
        self.shelf.kept.borrow_mut().clear();
    }

    fn folder(&self) -> String {
        files_folder(&company_of(&self.studio.store).unwrap().unwrap())
    }

    /// The parts that are there and not marked.
    fn sent(&self) -> Vec<String> {
        let (names, folder) = (self.vault.names(), self.folder());
        let parts = names.iter().filter_map(|name| name.strip_prefix(&folder));
        parts.map(str::to_owned).collect()
    }
}

#[test]
fn each_part_of_each_file_goes_there_sealed_and_locked() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    assert_eq!(line.sent(), all());
    let root = secrets().root;
    for part in all() {
        let name = line.folder() + part;
        let kept = line.vault.kept.borrow();
        let (sealed, locked) = kept.get(&name).unwrap();
        let bytes = open_part(&root, &name, sealed).unwrap();
        assert_eq!(bytes, format!("what is in {part}").into_bytes());
        let other = line.folder() + "fil_00000000090000000000000000/0";
        assert!(open_part(&root, &other, sealed).is_err());
        assert!(*locked > after(line.clock.now(), LOCKED_FOR - HOUR));
    }
    let before = line.vault.names();
    line.tends();
    assert_eq!(line.vault.names(), before, "and nothing goes twice");
}

#[test]
fn what_was_removed_is_marked_and_what_another_company_has_is_not() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    let other = files_folder("mer_other") + PICTURE;
    let file = (b"theirs".to_vec(), Timestamp::MAX);
    line.vault.kept.borrow_mut().insert(other.clone(), file);

    line.run("UPDATE media_items SET archived_at = 5 WHERE media_item_id = 'med_1'");
    line.run("DELETE FROM import_files");
    // Nothing is marked before a person has looked at a fault.
    let mut care = line.studio.store.care().unwrap().unwrap();
    care.failed = Some(FailedProof {
        generation: care.generation.clone(),
        at: line.clock.now(),
        what: "people".into(),
    });
    line.studio.store.keep_care(&care).unwrap();
    line.tends();
    assert_eq!(line.sent(), all());

    care.failed = None;
    line.studio.store.keep_care(&care).unwrap();
    line.tends();
    assert_eq!(line.sent(), CLIP);
    assert_eq!(line.marked().len(), 4);
    assert!(line.vault.names().contains(&other));
}

#[test]
fn what_our_bucket_lacks_comes_back_also_from_what_was_marked() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    line.run("UPDATE media_items SET archived_at = 5 WHERE media_item_id = 'med_1'");
    line.tends();
    line.loses_its_bucket();
    line.tends();
    assert_eq!(line.holds(), [&CLIP[..], &IMPORT].concat());

    // As after a rebuild to the moment before it was removed.
    line.run("UPDATE media_items SET archived_at = NULL WHERE media_item_id = 'med_1'");
    let care = line.tends();
    assert_eq!(line.holds(), all());
    let shelf = line.shelf.kept.borrow();
    let bytes = shelf.get(PICTURE).unwrap();
    assert_eq!(*bytes, format!("what is in {PICTURE}").into_bytes());
    assert_eq!((line.sent().len(), care.files_since), (5, None));
    drop(shelf);
    line.tends();
    assert_eq!(line.sent(), all(), "and the marked one is there again");
}

#[test]
fn one_that_is_nowhere_is_reported_and_holds_up_no_other() {
    let line = Line::begins();
    line.uploads();
    line.shelf.kept.borrow_mut().remove(PICTURE);
    // Somebody else wrote this one.
    let forged = (b"no seal of ours".to_vec(), Timestamp::MIN);
    line.vault
        .kept
        .borrow_mut()
        .insert(line.folder() + PICTURE, forged);
    let care = line.tries_to_tend();
    assert!(care.files_since.is_some());
    assert_eq!(line.look().stuck_since, care.files_since);
    assert_eq!(line.sent(), all());
    assert_eq!(line.tries_to_tend().files_since, care.files_since);
    line.keeps(PICTURE);
    assert_eq!(line.tends().files_since, None);
}

#[test]
fn one_that_cannot_be_sent_keeps_no_other_from_being_sent_marked_or_locked() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    line.run("DELETE FROM import_files");
    line.run("UPDATE media_items SET archived_at = 5 WHERE media_item_id = 'med_1'");
    line.tends();
    line.run("UPDATE media_items SET archived_at = NULL WHERE media_item_id = 'med_1'");
    line.run("DELETE FROM media_items WHERE media_item_id = 'med_3'");
    line.run("DELETE FROM clips");
    line.run("DELETE FROM files WHERE file_id = 'fil_00000000030000000000000000'");
    *line.vault.refuses_names.borrow_mut() = Some(line.folder() + PICTURE);
    line.clock.pass(DAY * 46);
    let care = line.tries_to_tend();
    assert!(care.files_since.is_some());
    assert_eq!(line.sent(), [SMALL]);
    assert!(care.files_locked_at > Some(after(line.clock.now(), SignedDuration::from_hours(-2))));
}

#[test]
fn while_nothing_can_be_marked_the_locks_still_get_longer() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    line.run("DELETE FROM import_files");
    line.vault.refuses_marks.set(true);
    line.clock.pass(DAY * 46);
    let care = line.tries_to_tend();
    assert!(care.files_since.is_some());
    let kept = line.vault.kept.borrow();
    let (_, locked) = kept.get(&(line.folder() + PICTURE)).unwrap();
    assert!(*locked > after(line.clock.now(), DAY * 89));
    drop(kept);
    assert_eq!(line.tries_to_tend().files_since, care.files_since);
    line.vault.refuses_marks.set(false);
    assert_eq!(line.tends().files_since, None);
    assert_eq!(line.sent(), [&[PICTURE, SMALL], &CLIP[..]].concat());
}

#[test]
fn while_another_database_writes_there_nothing_it_may_need_is_marked() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    line.run("DELETE FROM import_files");
    line.vault.now.set(line.clock.now());
    let other = openmind_core::ledger::file_name(&Id::example(77), 0);
    let wrote = line
        .vault
        .add(&other, b"of another", Timestamp::MAX)
        .now_or_never();
    wrote.unwrap().unwrap();
    line.tends();
    assert_eq!(line.sent(), all());
    line.clock.pass(DAY * 32);
    line.tends();
    assert_eq!(line.sent(), [&[PICTURE, SMALL], &CLIP[..]].concat());
}

#[test]
fn rubbish_in_the_place_of_a_good_one_is_noticed_while_the_good_one_is_there() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    let name = line.folder() + PICTURE;
    let marks = line.vault.replaced(slice::from_ref(&name)).now_or_never();
    marks.unwrap().unwrap();
    let rubbish = (b"rubbish".to_vec(), Timestamp::MIN);
    line.vault.kept.borrow_mut().insert(name.clone(), rubbish);
    line.shelf.kept.borrow_mut().remove(PICTURE);
    line.clock.pass(DAY * 46);
    assert!(line.tries_to_tend().files_since.is_some());
    assert_eq!(line.tends().files_since, None);
    line.tends();
    assert!(line.holds().contains(&PICTURE.to_owned()));
    let kept = line.vault.kept.borrow();
    let (sealed, _) = kept.get(&name).unwrap();
    assert!(open_part(&secrets().root, &name, sealed).is_ok());
}

/// Time goes by with each file, so a run ends before all is done.
struct Slow<'a>(&'a Line);

#[async_trait::async_trait(?Send)]
impl Archive for Slow<'_> {
    async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), ServiceFault> {
        self.0.shelf.put(name, bytes).await
    }
    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.0.clock.pass(SignedDuration::from_secs(40));
        self.0.shelf.get(name).await
    }
    async fn names(&self, start: &str) -> Result<Vec<String>, ServiceFault> {
        self.0.shelf.names(start).await
    }
    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault> {
        self.0.shelf.remove_all(start).await
    }
    async fn remove(&self, name: &str) -> Result<(), ServiceFault> {
        self.0.shelf.remove(name).await
    }
}

#[test]
fn a_run_goes_on_where_the_last_one_ended_also_after_a_lost_one() {
    let line = Line::begins();
    line.uploads();
    line.shelf.kept.borrow_mut().remove(PICTURE);
    let (store, root) = (&line.studio.store, secrets().root);
    let care = CareTools {
        store,
        archive: &Slow(&line),
        room: &line,
    };
    line.clock.pass(HOUR);
    let mut sent = Vec::new();
    for _ in 0..4 {
        let went = tend(line.tools(store, &root), care).now_or_never().unwrap();
        sent.push(line.sent().len());
        assert!(store.care().unwrap().unwrap().files_since.is_some());
        let wait = went.unwrap().next_at.duration_since(line.clock.now());
        line.clock.pass(wait);
    }
    assert_eq!(sent, [1, 3, 5, 6], "two in each run");
}

#[test]
fn the_locks_of_files_never_run_out() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    for _ in 0..8 {
        line.clock.pass(DAY * 30);
        line.tends();
        let kept = line.vault.kept.borrow();
        for part in all() {
            let (_, locked) = kept.get(&(line.folder() + part)).unwrap();
            assert!(*locked > line.clock.now(), "{part}");
        }
    }
}

/// Somebody removes the clip while it comes back.
struct Meddled<'a>(&'a Line);

#[async_trait::async_trait(?Send)]
impl Archive for Meddled<'_> {
    async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), ServiceFault> {
        let line = self.0;
        line.run("UPDATE media_items SET archived_at = 5 WHERE media_item_id = 'med_3'");
        line.shelf.put(name, bytes).await
    }
    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.0.shelf.get(name).await
    }
    async fn names(&self, start: &str) -> Result<Vec<String>, ServiceFault> {
        self.0.shelf.names(start).await
    }
    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault> {
        self.0.shelf.remove_all(start).await
    }
    async fn remove(&self, name: &str) -> Result<(), ServiceFault> {
        self.0.shelf.remove(name).await
    }
}

#[test]
fn one_that_is_removed_while_it_comes_back_stays_away() {
    let line = Line::begins();
    line.uploads();
    line.tends();
    let mut shelf = line.shelf.kept.borrow_mut();
    shelf.retain(|name, _| !CLIP.contains(&name.as_str()));
    drop(shelf);
    line.clock.pass(HOUR);
    let root = secrets().root;
    let store = &line.studio.store;
    let care = CareTools {
        store,
        archive: &Meddled(&line),
        room: &line,
    };
    let went = tend(line.tools(store, &root), care).now_or_never().unwrap();
    assert!(went.is_ok_and(|went| went.faults.is_empty()));
    assert!(
        line.holds()
            .iter()
            .all(|name| !CLIP.contains(&name.as_str()))
    );
}

#[test]
fn a_lost_file_says_so_in_the_log() {
    let line = Line::begins();
    line.uploads();
    line.loses_its_bucket();
    line.clock.pass(HOUR);
    let root = secrets().root;
    let store = &line.studio.store;
    let care = CareTools {
        store,
        archive: &line.shelf,
        room: &line,
    };
    let went = tend(line.tools(store, &root), care).now_or_never().unwrap();
    let faults = went.unwrap().faults;
    let said: Vec<_> = faults.iter().map(Stuck::to_string).collect();
    let lost = |part: &str| {
        let code = part.replace('/', ":");
        format!("Files files.lost: NotFound {code}")
    };
    let all = all().into_iter().map(lost);
    assert_eq!(said, all.collect::<Vec<_>>());
    // What was in it is in the database, so nobody has to do anything.
    line.run("UPDATE import_files SET read_in = 1");
    line.clock.pass(HOUR);
    let went = tend(line.tools(store, &root), care).now_or_never().unwrap();
    assert_eq!(went.unwrap().faults.len(), 5);
}
