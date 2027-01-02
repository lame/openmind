//! What is done for the files at the other company that are there already.

use std::slice;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::upkeep::RebuildAnswer;
use openmind_core::id::Backup;
use openmind_core::ledger::{LOCKED_FOR, changes_folder};
use openmind_core::sign_in::after;
use openmind_ports::ambient::Clock as _;
use openmind_ports::ledger::{Care, FailedProof, LedgerBook as _};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_testkit::ledger::Vault;

use super::ledger::{HOUR, Line, MINUTE, WEEK};
use super::rebuild::{full, with};
use super::*;
use crate::backups::Stuck;
use crate::ledger::{CareTools, begin_anew, tend};
use crate::rebuild::{Pair, Proof, RebuildRoom, Rebuilt, prove, rebuild};

fn plain(stuck: &Stuck) -> ServiceFault {
    let Stuck::Service(fault) = stuck else {
        return ServiceFault {
            service: Service::TrialRestore,
            step: Step("test"),
            kind: FaultKind::Down,
            status: None,
            code: None,
            retry_after: None,
        };
    };
    fault.clone()
}

#[async_trait::async_trait(?Send)]
impl RebuildRoom for Line {
    async fn rebuild(&self, moment: Timestamp) -> Result<Rebuilt, ServiceFault> {
        let went = with(self, |tools| rebuild(tools, moment).now_or_never()).unwrap();
        went.map_err(|stuck| plain(&stuck))
    }

    async fn prove(&self, pair: &Pair) -> Result<Proof, ServiceFault> {
        if self.room_is_shut.get() {
            return Err(plain(&Stuck::Broken));
        }
        if self.begins_meanwhile.take() {
            let root = secrets().root;
            let store = &self.studio.store;
            begin_anew(self.tools(store, &root), store).unwrap();
        }
        let went = with(self, |tools| prove(tools, pair).now_or_never()).unwrap();
        went.map_err(|stuck| plain(&stuck))
    }
}

impl Line {
    /// As the timed task does it: again and again while there is more to do.
    pub(super) fn tends(&self) -> Care {
        let root = secrets().root;
        let store = &self.studio.store;
        let care = CareTools {
            store,
            archive: &self.shelf,
            room: self,
        };
        for _ in 0..20 {
            self.vault.now.set(self.clock.now());
            self.clock.pass(HOUR);
            let next = tend(self.tools(store, &root), care).now_or_never();
            let next = next.unwrap().unwrap();
            assert!(next.faults.is_empty(), "{:?}", next.faults);
            if next.next_at >= after(self.clock.now(), HOUR) {
                return store.care().unwrap().unwrap();
            }
        }
        panic!("it never ends");
    }

    /// Once, and it may fail.
    pub(super) fn tries_to_tend(&self) -> Care {
        let root = secrets().root;
        let store = &self.studio.store;
        let care = CareTools {
            store,
            archive: &self.shelf,
            room: self,
        };
        self.clock.pass(HOUR);
        let went = tend(self.tools(store, &root), care).now_or_never().unwrap();
        assert!(went.is_ok_and(|went| !went.faults.is_empty()));
        store.care().unwrap().unwrap()
    }

    fn lives_for_weeks(&self, many: u32) {
        for _ in 0..many {
            self.lives_on();
            self.tends();
        }
    }

    fn names_of(&self, generation: &Id<openmind_core::id::Generation>) -> usize {
        let names = self.vault.names().into_iter();
        names
            .filter(|name| name.starts_with(generation.as_str()))
            .count()
    }

    pub(super) fn lives_on(&self) -> Id<Backup> {
        self.vault.now.set(self.clock.now());
        self.changes();
        self.sends();
        // A full copy comes a week later.
        let week = WEEK;
        self.tells_time(week);
        self.vault.now.set(after(self.clock.now(), week));
        full(self).1
    }

    fn add_note(&self, own: &str, at: u32, bytes: &[u8]) {
        let name = format!("{own}/{at:015}");
        let file = (bytes.to_vec(), Timestamp::MAX);
        self.vault.kept.borrow_mut().insert(name, file);
    }

    pub(super) fn marked(&self) -> Vec<String> {
        let marked = self.vault.marked.borrow();
        marked.iter().map(|(name, _)| name.clone()).collect()
    }
}

#[test]
fn each_week_the_new_copy_is_proven_and_only_then_what_it_replaced_is_marked() {
    let line = Line::begins();
    let first = line.lives_on();
    let care = line.tends();
    assert_eq!(care.base.as_ref(), Some(&first));
    assert_eq!(line.marked(), Vec::<String>::new());
    let second = line.lives_on();
    line.changes();
    line.sends();
    let before = line.vault.names();
    let care = line.tends();
    assert_eq!(care.base.as_ref(), Some(&second));
    assert_eq!(care.failed, None);
    let marked = line.marked();
    for (part, is_marked) in [
        (first.as_str(), true),
        ("/changes/", true),
        (second.as_str(), false),
    ] {
        assert_eq!(
            marked.iter().any(|name| name.contains(part)),
            is_marked,
            "{part}"
        );
    }
    let left = line.vault.names();
    assert_eq!(left.len().checked_add(marked.len()), Some(before.len()));
    let changes = changes_folder(&care.generation);
    let firsts = left.iter().find(|name| name.starts_with(&changes));
    let needed = openmind_core::ledger::file_name(&care.generation, care.needed_from);
    assert_eq!(firsts, Some(&needed));
}

#[test]
fn what_is_left_is_enough_and_a_week_later_too() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    line.lives_on();
    line.tends();
    assert_ne!(line.marked(), Vec::<String>::new());
    let back = line.rebuild(Timestamp::MAX).now_or_never().unwrap();
    assert!(back.unwrap().manifest.is_some());
    let third = line.lives_on();
    let care = line.tends();
    assert_eq!((care.base, care.failed), (Some(third), None));
}

#[test]
fn while_a_proof_fails_nothing_is_marked_and_a_person_begins_anew() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    line.changes();
    line.sends();
    let generation = line.sending().generation;
    let missing = openmind_core::ledger::file_name(&generation, 2);
    line.vault.kept.borrow_mut().remove(&missing);
    line.lives_on();
    let care = line.tends();
    let failed: FailedProof = care.failed.unwrap();
    assert_eq!(failed.generation, generation);
    assert!(failed.what.contains("/changes/"), "{}", failed.what);
    assert_eq!(line.marked(), Vec::<String>::new());
    let look = line.look();
    assert!(look.is_unfit);

    let root = secrets().root;
    let store = &line.studio.store;
    line.tells_time(SignedDuration::ZERO);
    begin_anew(line.tools(store, &root), store).unwrap();
    line.sends();
    line.lives_on();
    let care = line.tends();
    assert_ne!(care.generation, generation);
    assert_eq!(care.failed, None);
    assert_eq!(
        line.marked(),
        Vec::<String>::new(),
        "the new one is not proven"
    );
    line.lives_on();
    line.tends();
    let old = line.names_of(&generation);
    assert!(old > 0, "it was silent for two weeks only");
    line.lives_for_weeks(4);
    assert_eq!(line.names_of(&generation), 0);
}

/// A thief with our key can't remove anything, but what is marked goes after 90 days.
#[test]
fn the_proof_finds_what_somebody_marked_that_is_still_needed() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    let newest = line.lives_on();
    line.changes();
    line.sends();
    let generation = line.sending().generation;
    let names = line.vault.names();
    let of_copy = names
        .iter()
        .find(|name| name.contains(newest.as_str()) && !name.ends_with("manifest"));
    let changes = changes_folder(&generation);
    let last = names.iter().rfind(|name| name.starts_with(&changes));
    for name in [of_copy.unwrap(), last.unwrap()] {
        let before = (
            line.vault.kept.borrow().clone(),
            line.vault.marked.borrow().len(),
        );
        let marks = openmind_ports::ledger::Ledger::replaced(&line.vault, slice::from_ref(name));
        marks.now_or_never().unwrap().unwrap();
        let care = line.tends();
        assert_eq!(care.failed.map(|failed| failed.what).as_ref(), Some(name));
        assert!(line.look().is_unfit);
        assert_eq!(line.marked().len(), before.1 + 1, "nothing else went");
        *line.vault.kept.borrow_mut() = before.0;
        line.vault.marked.borrow_mut().truncate(before.1);
        line.clock.pass(HOUR * 24);
    }
}

#[test]
fn another_installation_is_left_alone_while_it_lives_and_also_when_its_database_is_lost() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    // It has a root key of its own, and has been silent for months.
    let other: Id<openmind_core::id::Generation> =
        "gen_00000000000000000000000001".parse().unwrap();
    let lost = openmind_core::ledger::file_name(&other, 0);
    let bytes = b"sealed with another key";
    line.vault.now.set(line.clock.now());
    let added = openmind_ports::ledger::Ledger::add(&line.vault, &lost, bytes, Timestamp::MAX);
    added.now_or_never().unwrap().unwrap();
    line.lives_on();
    line.tends();
    line.lives_for_weeks(6);
    assert!(line.vault.names().contains(&lost));
    // Nothing of it is taken for ours.
    let back = line
        .rebuild(Timestamp::MAX)
        .now_or_never()
        .unwrap()
        .unwrap();
    let RebuildAnswer::Rebuilt {
        is_passed_over,
        begins_anew_at,
        ..
    } = back.answer
    else {
        panic!("{:?}", back.answer);
    };
    assert_eq!((begins_anew_at, is_passed_over), (None, false));
}

/// Someone lost the database, set up a new one with the same root key, and leaves getting the old data
/// back for later. What is there is the only good copy.
#[test]
fn what_another_database_wrote_with_our_root_key_goes_only_if_it_is_of_the_same_company() {
    for is_same in [false, true] {
        let line = Line::begins();
        line.lives_on();
        let old = line.sending().generation;
        line.tells_time(SignedDuration::ZERO);
        let root = secrets().root;
        let store = &line.studio.store;
        begin_anew(line.tools(store, &root), store).unwrap();
        line.sends();
        if !is_same {
            line.run("UPDATE company SET company_id = 'com_00000000000000000000000099'");
        }
        let forgets = || {
            let care = store.care().unwrap().map(|care| Care {
                before: Vec::new(),
                ..care
            });
            care.is_some_and(|care| store.keep_care(&care).unwrap())
        };
        for _ in 0..7 {
            line.lives_on();
            line.tends();
            assert!(forgets());
        }
        assert_eq!(line.names_of(&old) == 0, is_same);
    }
}

#[test]
fn a_proof_that_is_cut_short_each_time_comes_back_less_and_less_often() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    line.lives_on();
    line.room_is_shut.set(true);
    let mut waits = Vec::new();
    for _ in 0..7 {
        let next = line.tries_to_tend().prove_next_at.unwrap();
        waits.push(next.duration_since(line.clock.now()).as_hours());
        // It passes an hour itself.
        line.clock
            .pass(next.duration_since(line.clock.now()).saturating_sub(HOUR));
    }
    assert_eq!(waits, [1, 2, 4, 8, 16, 24, 24]);
    line.room_is_shut.set(false);
    assert_eq!(line.tends().proof_tries, 0);
}

#[test]
fn a_mark_that_fails_keeps_the_proof_and_a_proof_that_fails_keeps_the_locks() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    let second = line.lives_on();
    line.vault.refuses_marks.set(true);
    let care = line.tries_to_tend();
    assert_eq!(care.base, Some(second));
    assert!(care.marks_since.is_some());
    assert_eq!(care.failed, None);
    line.vault.refuses_marks.set(false);
    assert_eq!(line.tends().marks_since, None);
    assert_ne!(line.marked(), Vec::<String>::new());

    line.lives_on();
    line.room_is_shut.set(true);
    line.clock.pass(SignedDuration::from_hours(50 * 24));
    let before = line.tries_to_tend().locked_at;
    assert!(before.is_some_and(|at| at > after(line.clock.now(), HOUR.saturating_mul(-3))));
}

#[test]
fn what_is_needed_longer_gets_a_longer_lock() {
    let line = Line::begins();
    let base = line.lives_on();
    line.tends();
    line.changes();
    line.sends();
    let soonest = || {
        let kept = line.vault.kept.borrow();
        let needed = kept
            .iter()
            .filter(|(name, _)| !name.contains("/full/") || name.contains(base.as_str()));
        needed.map(|(_, (_, until))| *until).min().unwrap()
    };
    let first = soonest();
    line.clock.pass(SignedDuration::from_hours(44 * 24));
    line.tends();
    assert_eq!(soonest(), first);
    line.clock.pass(SignedDuration::from_hours(2 * 24));
    let care = line.tends();
    assert!(soonest() > after(first, LOCKED_FOR / 3));
    assert_eq!(care.locked_after, None);
    let again = soonest();
    line.tends();
    assert_eq!(soonest(), again, "once is enough for a while");
}

#[test]
fn what_a_proof_says_of_a_generation_that_ended_meanwhile_is_dropped() {
    let line = Line::begins();
    line.lives_on();
    line.tends();
    let old = line.sending().generation;
    let missing = openmind_core::ledger::file_name(&old, 2);
    line.vault.kept.borrow_mut().remove(&missing);
    line.changes();
    line.lives_on();
    line.begins_meanwhile.set(true);
    let care = line.tends();
    assert_ne!(care.generation, old);
    assert_eq!(care.failed, None);
}

const ADA: &str = "erasures/per_00000000020000000000000000";
const EVE: &str = "erasures/per_00000000030000000000000000";

fn sealed_note(name: &str) -> Vec<u8> {
    let note = br#"{"called":"Erased client","at":"2027-01-05T14:00:00Z","marks":[]}"#;
    let root = secrets().root;
    let purpose = openmind_core::keys::Purpose::Erased;
    root.seal_bytes(purpose, name, note, [7; _]).unwrap()
}

#[test]
fn who_was_deleted_is_noted_there_and_stays_deleted_when_our_bucket_is_gone() {
    let line = Line::begins();
    line.lives_on();
    line.run(
        "INSERT INTO erasures (person_id, called, erased_at, kept_at)
         VALUES ('per_00000000020000000000000000', 'Erased client', 1, 5),
           ('per_00000000030000000000000000', 'Erased client', 1, 5)",
    );
    let note = sealed_note(ADA);
    line.shelf
        .kept
        .borrow_mut()
        .insert(ADA.to_owned(), note.clone());
    line.tends();
    let sent = format!("{ADA}/000000000000005");
    assert_eq!(line.vault.kept.borrow().get(&sent).unwrap().0, note);
    // A note that is missing in our bucket is written there again, and then goes too.
    let waits = "SELECT count(*) AS n FROM erasures WHERE kept_at IS NULL";
    assert_eq!(line.studio.count(waits), 1);
    line.shelf.kept.borrow_mut().remove(ADA);
    line.add_note(EVE, 1, b"junk, or from another studio");
    line.add_note(ADA, 9, b"a newer one that is not ours");
    let back = line.rebuild(Timestamp::MAX).now_or_never().unwrap();
    assert!(back.unwrap().manifest.is_some());
    assert_eq!(line.shelf.kept.borrow().get(ADA).unwrap(), &note);
    assert_eq!(line.shelf.kept.borrow().get(EVE), None);
}

#[test]
fn a_deleted_client_is_not_done_while_older_changes_wait_here() {
    let line = Line::begins();
    line.lives_on();
    let open = || {
        use openmind_ports::repos::Store as _;
        let mut all = Vec::new();
        line.studio.store.change(&mut |repos| {
            all = repos.erasing().list(9)?;
            Ok(openmind_ports::repos::Ending::Keep)
        })?;
        Ok::<_, openmind_ports::database::DbFault>(all.pop().unwrap().open_at)
    };
    line.changes();
    line.run(
        "INSERT INTO erasures (person_id, called, erased_at)
         VALUES ('per_00000000020000000000000000', 'Erased client', 9000000000000)",
    );
    assert_eq!(open().unwrap(), ["ledger"]);
    line.sends();
    assert_eq!(open().unwrap(), Vec::<String>::new());
    // The time of a deletion is that of its beginning, and it may search for minutes.
    line.changes();
    line.run(
        "UPDATE erasures SET erased_at = (SELECT min(at) FROM _ledger
         WHERE n > (SELECT read_until FROM _ledger_readers WHERE reader = 'sender')) - 300000",
    );
    assert_eq!(open().unwrap(), ["ledger"]);
    line.run("UPDATE erasures SET erased_at = erased_at - 400000");
    assert_eq!(open().unwrap(), Vec::<String>::new());
}

#[test]
fn a_note_that_cannot_be_sent_holds_up_no_other_and_is_reported_after_days() {
    let line = Line::begins();
    line.lives_on();
    line.run(
        "INSERT INTO erasures (person_id, called, erased_at, kept_at)
         VALUES ('per_00000000020000000000000000', 'Erased client', 1, 5),
           ('per_00000000030000000000000000', 'Erased client', 1, 5)",
    );
    for name in [ADA, EVE] {
        let mut shelf = line.shelf.kept.borrow_mut();
        shelf.insert(name.to_owned(), sealed_note(name));
    }
    *line.vault.refuses_names.borrow_mut() = Some(ADA.to_owned());
    let care = line.tries_to_tend();
    assert!(care.notes_since.is_some());
    assert_eq!(line.look().stuck_since, care.notes_since);
    let arrived = |name: &str| {
        line.vault
            .names()
            .contains(&format!("{name}/000000000000005"))
    };
    assert_eq!((arrived(ADA), arrived(EVE)), (false, true));
    line.vault.refuses_names.take();
    assert_eq!(line.tends().notes_since, None);
    assert!(arrived(ADA));
}

#[test]
fn what_was_rebuilt_goes_after_a_day_and_no_longer_counts() {
    let line = Line::begins();
    line.lives_on();
    let back = line
        .rebuild(Timestamp::MAX)
        .now_or_never()
        .unwrap()
        .unwrap();
    crate::rebuild::adopt(&line.studio.store, &back).unwrap();
    // A restore looks for it so, and does not count it as one of its day.
    let rebuilt =
        "SELECT count(*) AS n FROM backups WHERE manifest_json LIKE '%\"is_rebuilt\":true%'";
    assert_eq!(line.studio.count(rebuilt), 1);
    let id = back.manifest.unwrap().backup_id;
    let there = || {
        let kept = line.shelf.kept.borrow();
        kept.keys()
            .filter(|name| name.contains(id.as_str()))
            .count()
    };
    assert!(there() > 2);
    line.clock.pass(SignedDuration::from_hours(23));
    line.night();
    assert!(there() > 2);
    line.clock.pass(SignedDuration::from_hours(24));
    line.night();
    assert_eq!(there(), 0);
}

fn with_another_bucket() -> Line {
    let mut line = Line::begins();
    line.lives_on();
    line.tends();
    assert!(line.sending().copied_at.is_some());
    line.vault = Vault {
        place: "another bucket".into(),
        ..Vault::default()
    };
    line
}

#[test]
fn nothing_is_copied_to_another_bucket_or_cared_for_there_before_the_sender_knows() {
    let line = with_another_bucket();
    let store = &line.studio.store;
    store.copy_later(line.clock.now(), None).unwrap();
    line.copies().unwrap();
    let care = store.care().unwrap();
    line.clock.pass(HOUR);
    let root = secrets().root;
    let with = CareTools {
        store,
        archive: &line.shelf,
        room: &line,
    };
    let went = tend(line.tools(store, &root), with).now_or_never().unwrap();
    assert!(went.is_ok_and(|went| went.faults.is_empty()));
    assert_eq!(store.care().unwrap(), care);
    assert_eq!(line.vault.names(), Vec::<String>::new());
}

#[test]
fn another_bucket_gets_a_full_copy_of_its_own_at_once() {
    let line = with_another_bucket();
    let before = line.sending().generation;
    let next = line.sends();
    assert!(next <= after(line.clock.now(), MINUTE), "for the full copy");
    let now = line.sending();
    assert_ne!(now.generation, before);
    assert_eq!((now.copied_at, line.look().copied_at), (None, None));
    assert_eq!(line.studio.store.care().unwrap(), None);
    line.lives_on();
    assert!(line.sending().copied_at.is_some());
    assert_ne!(line.full(), Vec::<String>::new());
    line.sends();
    assert_eq!(line.sending().generation, now.generation);
}

#[test]
fn a_bucket_that_an_older_release_did_not_write_down_gets_one_more_full_copy() {
    let line = Line::begins();
    let first = line.sending().generation;
    line.run("DELETE FROM _ledger_place");
    line.sends();
    let second = line.sending().generation;
    assert_ne!(second, first);
    line.sends();
    assert_eq!(line.sending().generation, second);
}
