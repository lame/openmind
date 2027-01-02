//! Every change goes to another company, whole and in order, whatever fails on the way.

use std::cell::Cell;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_core::access::OwnWork;
use openmind_core::id::{Backup, Generation};
use openmind_core::ledger::{LOCKED_FOR, Opened, Said, file_name, open};
use openmind_core::sign_in::after;
use openmind_ports::ambient::Clock as _;
use openmind_ports::ledger::{LedgerBook, Sending};
use openmind_ports::repos::Store as _;
use openmind_ports::repos::watch::LedgerLook;
use openmind_store::ledger::lines;
use openmind_testkit::ambient::{CountedBytes, SetClock};
use openmind_testkit::archive::Shelf;
use openmind_testkit::ledger::Vault;

use super::backups::{NoBreath, Room};
use super::*;
use crate::backups;
use crate::ledger::{CopyTools, Tools, copy, send};

pub(super) type Kept = SqlStore<Sqlite>;

/// A studio whose changes go to a vault.
pub(super) struct Line {
    pub(super) studio: Studio,
    pub(super) vault: Vault,
    pub(super) shelf: Shelf,
    pub(super) clock: SetClock,
    pub(super) ids: CountedIds,
    pub(super) entropy: CountedBytes,
    is_compared: Cell<bool>,
    /// Nothing can be proven.
    pub(super) room_is_shut: Cell<bool>,
    /// A person begins anew while the next proof runs.
    pub(super) begins_meanwhile: Cell<bool>,
    names: Cell<u32>,
}

pub(super) const MINUTE: SignedDuration = SignedDuration::from_mins(1);
pub(super) const HOUR: SignedDuration = SignedDuration::from_hours(1);
pub(super) const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);

impl Line {
    pub(super) fn begins() -> Self {
        let line = Self {
            studio: Studio::set_up(),
            vault: Vault::default(),
            shelf: Shelf::default(),
            clock: SetClock::at("2027-01-05T14:00:00Z".parse().unwrap()),
            ids: CountedIds::default(),
            entropy: CountedBytes::default(),
            is_compared: Cell::new(false),
            room_is_shut: Cell::new(false),
            begins_meanwhile: Cell::new(false),
            names: Cell::new(0),
        };
        line.sends();
        line
    }

    pub(super) fn tools<'a>(&'a self, store: &'a Kept, root: &'a RootKey) -> Tools<'a> {
        Tools {
            book: store,
            ledger: &self.vault,
            root,
            clock: &self.clock,
            ids: &self.ids,
            entropy: &self.entropy,
            is_compared: &self.is_compared,
        }
    }

    pub(super) fn sends(&self) -> Timestamp {
        self.sends_from(&self.studio.store)
    }

    pub(super) fn sends_from(&self, store: &Kept) -> Timestamp {
        let root = secrets().root;
        let sent = send(self.tools(store, &root)).now_or_never();
        sent.unwrap().unwrap()
    }

    pub(super) fn changes(&self) {
        self.changes_in(&self.studio.store);
    }

    pub(super) fn changes_in(&self, store: &Kept) {
        self.names.set(self.names.get().saturating_add(1));
        let values = [i64::from(self.names.get()).into()];
        let sql = "UPDATE people SET updated_at = ?";
        let changed: Result<_, DbFault> =
            openmind_store::ledger::change(&store.0, |tx| tx.run(sql, &values));
        assert!(changed.unwrap() > 0);
    }

    pub(super) fn sending(&self) -> Sending {
        self.studio.store.sending().unwrap().unwrap()
    }

    pub(super) fn look(&self) -> LedgerLook {
        let mut found = None;
        let store = &self.studio.store;
        let look = store.look(&mut |repos| {
            found = repos.watch().ledger()?;
            Ok(())
        });
        look.unwrap();
        found.unwrap()
    }

    /// All files of a generation, each of which holds the hash of the one before.
    pub(super) fn files(&self, generation: &Id<Generation>) -> Vec<Opened> {
        let root = secrets().root;
        let mut before = None;
        let mut all = Vec::new();
        for place in 0.. {
            let name = file_name(generation, place);
            let kept = self.vault.kept.borrow();
            let Some((bytes, _)) = kept.get(&name) else {
                break;
            };
            let opened = open(&root, &name, bytes).unwrap();
            assert_eq!(opened.head.before, before);
            before = Some(opened.sha256.clone());
            all.push(opened);
        }
        all
    }

    /// The files of this generation hold exactly what the database wrote down.
    pub(super) fn all_arrived(&self) {
        let sending = self.sending();
        let files = self.files(&sending.generation).into_iter();
        let sent: Vec<_> = files.flat_map(|file| file.lines).collect();
        let store = &self.studio.store.0;
        let wrote = store.look(|tx| lines(tx, sending.begins_after, u16::MAX));
        let wrote: Result<_, DbFault> = wrote;
        let wrote = wrote.unwrap().into_iter();
        let wrote: Vec<_> = wrote.map(|(_, said)| said).collect();
        let sent: Vec<_> = sent.into_iter().map(|(_, said)| said).collect();
        assert_eq!(sent, wrote);
        assert!(matches!(wrote.last(), None | Some(Said::End(_))));
        assert_eq!(self.look().waits, 0);
    }

    pub(super) fn run(&self, sql: &'static str) {
        let run = self.studio.store.0.transact(|tx| tx.run(sql, &[]));
        run.unwrap();
    }

    /// From now on ids say the time, as real ones do.
    pub(super) fn tells_time(&self, later: SignedDuration) {
        let now = after(self.clock.now(), later);
        let now = u64::try_from(now.as_millisecond()).unwrap();
        self.ids.from.set(now);
        self.studio.ids.from.set(now);
    }

    pub(super) fn night(&self) {
        let studio = &self.studio;
        let ask = Ask {
            now: self.clock.now(),
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        let own = Room {
            shelf: &self.shelf,
            forgets: false,
        };
        let tools = backups::Tools {
            store: &studio.store,
            copier: &studio.store,
            archive: &self.shelf,
            trial: &own,
            breath: &NoBreath,
        };
        let run = backups::run_due(tools, &ask).now_or_never();
        run.unwrap().unwrap();
    }

    pub(super) fn copies(&self) -> Result<Timestamp, backups::Stuck> {
        let root = secrets().root;
        let store = &self.studio.store;
        let with = CopyTools {
            store,
            archive: &self.shelf,
            breath: &NoBreath,
        };
        copy(self.tools(store, &root), with).now_or_never().unwrap()
    }

    pub(super) fn full(&self) -> Vec<String> {
        let names = self.vault.names().into_iter();
        names.filter(|name| name.contains("/full/")).collect()
    }
}

#[test]
fn every_change_arrives_at_once_and_in_order_and_is_locked() {
    let line = Line::begins();
    assert_eq!(
        line.vault.names().len(),
        1,
        "it says at once that it is there"
    );
    for _ in 0..3 {
        line.changes();
        line.changes();
        assert!(line.look().waits > 0);
        assert!(line.look().waits_since.is_some());
        line.sends();
        line.all_arrived();
    }
    let files = line.files(&line.sending().generation);
    assert_eq!(files.len(), 4, "what waits together goes together");
    let until = after(line.clock.now(), LOCKED_FOR);
    let kept = line.vault.kept.borrow();
    assert!(kept.values().all(|(_, locked)| *locked == until));
}

#[test]
fn many_changes_go_in_several_files() {
    let line = Line::begins();
    line.changes();
    line.run(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
         INSERT INTO tags (tag_id, name, color, kind)
         SELECT 'tag_' || printf('%026d', i), 'Tag ' || i, '#336699', 'person' FROM n",
    );
    line.changes();
    line.sends();
    line.all_arrived();
    assert_eq!(line.files(&line.sending().generation).len(), 1 + 3);
}

#[test]
fn without_a_change_it_says_each_hour_that_it_is_there() {
    let line = Line::begins();
    let store = &line.studio.store;
    store.copied(line.clock.now(), Timestamp::MAX).unwrap();
    let next = after(line.clock.now(), HOUR);
    line.clock.pass(HOUR - MINUTE);
    assert_eq!(line.sends(), next);
    assert_eq!(line.vault.names().len(), 1);
    line.clock.pass(MINUTE);
    assert_eq!(line.sends(), after(next, HOUR));
    let files = line.files(&line.sending().generation);
    assert_eq!(files.len(), 2);
    assert_eq!(files[1].lines, []);
}

#[test]
fn while_nobody_answers_changes_wait_and_all_arrive_later() {
    let line = Line::begins();
    line.vault.is_down.set(true);
    let mut waits = Vec::new();
    for _ in 0..8 {
        line.changes();
        let next = line.sends();
        waits.push(next.duration_since(line.clock.now()).as_secs());
        assert_eq!(line.sends(), next, "it does not ask before");
        line.clock.pass(next.duration_since(line.clock.now()));
    }
    assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60]);
    assert_eq!(line.sending().tries, 8);
    line.vault.is_down.set(false);
    line.sends();
    line.all_arrived();
    assert_eq!(line.sending().tries, 0);
}

#[test]
fn after_any_stop_the_same_file_goes_again() {
    let line = Line::begins();
    line.changes();
    line.vault.loses_answer.set(true);
    line.sends();
    assert_eq!(line.vault.names().len(), 2, "it had arrived");
    // The object ends, and another one goes on.
    line.changes();
    line.is_compared.set(false);
    line.clock.pass(MINUTE);
    line.sends();
    line.all_arrived();
    assert_eq!(line.files(&line.sending().generation).len(), 3);
}

/// One who goes back, and how far the line had come by then.
fn goes_back(in_between: impl Fn(&Line)) {
    let line = Line::begins();
    line.changes();
    in_between(&line);
    let old = SqlStore(line.studio.store.0.copy().unwrap());
    line.clock.pass(MINUTE);
    line.sends();
    line.changes();
    line.sends();
    let first = line.sending().generation;
    let before = line.vault.kept.borrow().clone();

    line.is_compared.set(false);
    line.changes_in(&old);
    line.sends_from(&old);
    let second = old.sending().unwrap().unwrap().generation;
    assert_ne!(first, second);
    // All of what was there is there, and nothing was added to it.
    let now = line.vault.kept.borrow().clone();
    let added = now.iter().filter(|(name, _)| !before.contains_key(*name));
    assert!(added.clone().count() > 0);
    assert!(
        added
            .into_iter()
            .all(|(name, _)| name.starts_with(second.as_str()))
    );
    assert!(
        before
            .iter()
            .all(|(name, file)| now.get(name) == Some(file))
    );
}

#[test]
fn a_database_that_went_back_in_time_begins_anew() {
    goes_back(|line| {
        line.sends();
    });
    // With a file on its way, which arrived later.
    goes_back(|line| {
        line.vault.loses_answer.set(true);
        line.sends();
    });
    // With one that waits, and another future put another file in its place.
    goes_back(|line| {
        line.vault.is_down.set(true);
        line.sends();
        line.vault.is_down.set(false);
    });
}

#[test]
fn a_restore_and_changes_that_went_by_unseen_begin_anew() {
    for what in [
        "DELETE FROM _ledger_readers WHERE reader = 'sender'",
        "DROP TRIGGER _ledger_DELETE_tags",
        "CREATE TABLE added_by_hand (a TEXT) STRICT",
    ] {
        let line = Line::begins();
        let first = line.sending().generation;
        line.run(what);
        line.clock.pass(HOUR);
        line.sends();
        let second = line.sending().generation;
        assert_ne!(second, first, "{what}");
        line.changes();
        line.sends();
        assert_eq!(line.look().waits, 0);
        let files = line.files(&second);
        let sent: Vec<_> = files.iter().map(|file| file.lines.len()).collect();
        assert_eq!(sent, [0, 2], "{what}");
    }
}

#[test]
fn what_was_changed_by_hand_is_sent_within_the_hour() {
    let line = Line::begins();
    line.run("UPDATE people SET updated_at = 77");
    line.sends();
    assert_eq!(line.vault.names().len(), 1);
    line.clock.pass(HOUR);
    line.sends();
    line.all_arrived();
    let files = line.files(&line.sending().generation);
    let last = files.iter().flat_map(|file| &file.lines).last().unwrap();
    assert!(matches!(&last.1, Said::End(mark) if mark.is_by_hand));
}

#[test]
fn turned_off_it_keeps_nothing_and_remembers_that_it_was_on() {
    let line = Line::begins();
    line.vault.is_down.set(true);
    line.changes();
    line.sends();
    line.studio.store.turn_off(line.clock.now()).unwrap();
    assert_eq!(line.studio.store.sending(), Ok(None));
    assert_eq!(line.studio.store.packed(), Ok(None));
    let look = line.look();
    assert_eq!((look.off_at, look.waits), (Some(line.clock.now()), 0));
    line.clock.pass(HOUR);
    line.studio.store.turn_off(line.clock.now()).unwrap();
    assert_eq!(line.look().off_at, look.off_at);
}

#[test]
fn a_full_copy_goes_there_at_the_beginning_and_each_week() {
    let line = Line::begins();
    line.changes();
    // There is none to copy, so one is asked for, and only once.
    line.copies().unwrap();
    assert_eq!(line.full(), Vec::<String>::new());
    line.night();
    line.copies().unwrap();
    assert!(line.full().is_empty(), "it is not looked for each time");
    line.clock.pass(MINUTE);
    let next = line.copies().unwrap();
    let full = line.full();
    assert_eq!(full.len(), 2);
    assert!(full[1].ends_with("/manifest"));
    let shows = line.look().copied_at.unwrap();
    assert!(next.duration_since(shows) > 6 * 24 * HOUR);

    line.clock.pass(next.duration_since(line.clock.now()));
    line.night();
    line.copies().unwrap();
    assert_eq!(line.full().len(), 4);
    assert!(line.look().copied_at.unwrap() > shows);
    // It is the same that lies in our own bucket.
    let (kept, own) = (line.vault.kept.borrow(), line.shelf.kept.borrow());
    for name in line.full() {
        let (_, file) = name.split_once("/full/").unwrap();
        assert_eq!(own.get(&format!("backups/{file}")), Some(&kept[&name].0));
    }
}

#[test]
fn a_copy_that_stops_half_way_goes_on_there() {
    let line = Line::begins();
    line.copies().unwrap();
    line.night();
    line.vault.stops_after.set(Some(2));
    line.clock.pass(10 * MINUTE);
    assert!(line.copies().is_err());
    assert_eq!(line.full().len(), 1);
    assert_eq!(line.look().copied_at, None);
    line.vault.stops_after.set(None);
    line.clock.pass(10 * MINUTE);
    line.copies().unwrap();
    assert_eq!(line.full().len(), 2);
    assert!(line.look().copied_at.is_some());
}

/// Whoever rebuilds reads the full copy, and then the lines after the one that it names.
fn copy_fits(line: &Line) {
    let root = secrets().root;
    let sending = line.sending();
    let name = line.full().pop().unwrap();
    let backup: Id<Backup> = name.split('/').nth(2).unwrap().parse().unwrap();
    let seal = openmind_core::backup::Seal {
        root: &root,
        backup: &backup,
    };
    let kept = line.vault.kept.borrow();
    let text = seal.open("manifest", &kept[&name].0).unwrap();
    let manifest: openmind_core::backup::Manifest = serde_json::from_slice(&text).unwrap();
    let until = manifest.until.unwrap();
    let files = line.files(&sending.generation);
    let mut lines = files.iter().flat_map(|file| &file.lines);
    let is_there = lines.any(|(number, said)| {
        *number == Some(until.number) && matches!(said, Said::End(mark) if mark.mark == until.mark)
    });
    assert!(is_there || until.number == sending.begins_after);
}

#[test]
fn a_backup_from_before_does_not_belong_to_it() {
    let line = Line::begins();
    line.changes();
    line.night();
    line.clock.pass(MINUTE);
    line.run("DELETE FROM _ledger_readers WHERE reader = 'sender'");
    line.changes();
    line.sends();
    // One that was moved here counted its lines in another database.
    let old = "UPDATE backups SET started_at = started_at - 1";
    line.run(old);
    line.copies().unwrap();
    assert_eq!(line.full(), Vec::<String>::new());

    line.clock.pass(MINUTE);
    line.night();
    line.changes();
    line.sends();
    line.copies().unwrap();
    assert_eq!(line.full().len(), 2);
    copy_fits(&line);
}

#[test]
fn a_backup_that_is_gone_from_our_bucket_is_made_again() {
    let line = Line::begins();
    line.night();
    line.shelf.kept.borrow_mut().clear();
    line.copies().unwrap();
    line.clock.pass(MINUTE);
    line.night();
    line.copies().unwrap();
    assert_eq!(line.full().len(), 2);
}

#[test]
fn a_backup_is_asked_for_again_after_an_hour_and_not_while_one_runs() {
    let line = Line::begins();
    let hurried = || {
        let sql = "SELECT count(*) AS n FROM jobs WHERE job = 'back_up'
           AND next_at <= unixepoch('2027-01-05T18:00:00Z') * 1000";
        line.studio.count(sql)
    };
    line.copies().unwrap();
    assert_eq!(hurried(), 1);
    line.run("UPDATE jobs SET next_at = 1900000000000 WHERE job = 'back_up'");
    line.clock.pass(10 * MINUTE);
    line.copies().unwrap();
    assert_eq!(hurried(), 0);
    line.run(
        "INSERT INTO backups (backup_id, schema_version, state, started_at)
         VALUES ('bak_00000000090000000000000000', 1, 'copying', 1)",
    );
    line.clock.pass(HOUR);
    line.copies().unwrap();
    assert_eq!(hurried(), 0);
    line.run("DELETE FROM backups");
    line.clock.pass(HOUR);
    line.copies().unwrap();
    assert_eq!(hurried(), 1);
}

#[test]
fn a_missing_trigger_is_found_within_the_hour_in_a_busy_studio() {
    let line = Line::begins();
    let first = line.sending().generation;
    line.run("DROP TRIGGER _ledger_DELETE_tags");
    for _ in 0..7 {
        line.changes();
        line.sends();
        line.clock.pass(10 * MINUTE);
    }
    assert_ne!(line.sending().generation, first);
}
