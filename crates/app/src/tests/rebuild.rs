//! What lies with the other company brings a database back as it was, and nothing else does.

use futures_util::FutureExt;
use openmind_contract::upkeep::{RebuildAnswer, RebuildRefusal};
use openmind_core::backup::{Contents, Seal};
use openmind_core::id::{Backup, Generation};
use openmind_core::ledger::{close, copy_folder, file_name, open};
use openmind_ports::backups::{Bench, Replacer, StepName, Workshop};
use openmind_ports::ledger::LedgerBook as _;
use openmind_ports::service::ServiceFault;
use openmind_store::bench::{EmptyOne, is_next, knows};
use openmind_store::migrations;
use openmind_testkit::ambient::CountedBytes;
use openmind_testkit::archive::Shelf;

use super::backups::NoBreath;
use super::ledger::{Kept, Line, WEEK};
use super::*;
use crate::backups::{Folder, bring, write_copy};
use crate::rebuild::{Pair, Proof, Rebuilt, Tools, prove, rebuild};

/// A new database each time.
struct Benches;

#[async_trait::async_trait(?Send)]
impl Workshop for Benches {
    async fn empty(&self) -> Result<Box<dyn Bench>, ServiceFault> {
        Ok(Box::new(EmptyOne {
            store: SqlStore(Sqlite::new().unwrap()),
            now: || Timestamp::UNIX_EPOCH,
            breath: NoBreath,
        }))
    }

    fn knows(&self) -> u32 {
        knows()
    }

    fn is_next(&self, seen: u32, step: StepName<'_>) -> bool {
        is_next(seen, step)
    }
}

pub(super) fn with<T>(line: &Line, work: impl FnOnce(Tools<'_>) -> T) -> T {
    let root = secrets().root;
    work(Tools {
        ledger: &line.vault,
        archive: &line.shelf,
        root: &root,
        workshop: &Benches,
        now: openmind_ports::ambient::Clock::now(&line.clock),
        breath: &NoBreath,
        entropy: &line.entropy,
    })
}

fn rebuilt(line: &Line, moment: Timestamp) -> Rebuilt {
    with(line, |tools| rebuild(tools, moment).now_or_never())
        .unwrap()
        .unwrap()
}

/// What a whole copy in a bucket holds.
fn held(shelf: &Shelf, folder: &str, (id, parts): (&Id<Backup>, u32)) -> Contents {
    let root = secrets().root;
    let seal = Seal {
        root: &root,
        backup: id,
    };
    let store = SqlStore(Sqlite::new().unwrap());
    let mut staging = store.begin_staging().unwrap();
    let from = Folder {
        archive: shelf,
        name: folder,
    };
    bring((&from, &NoBreath), seal, parts, &mut |feed| {
        staging.take(feed)
    })
    .now_or_never()
    .unwrap()
    .unwrap();
    let mut sums = Contents::default();
    while staging.sum_up(&mut sums).unwrap() {}
    sums
}

/// Copies a database whole into a folder of this shelf.
fn copied(store: &Kept, shelf: &Shelf, folder: &str) -> (Id<Backup>, u32) {
    let root = secrets().root;
    let id = Id::example(9);
    let seal = Seal {
        root: &root,
        backup: &id,
    };
    let to = Folder {
        archive: shelf,
        name: folder,
    };
    let entropy = CountedBytes::default();
    let nonce = || {
        let mut nonce = [0; _];
        openmind_ports::ambient::Entropy::fill(&entropy, &mut nonce);
        nonce
    };
    let written = write_copy((store, &NoBreath), to, seal, &nonce, |_| {});
    let (manifest, _) = written.now_or_never().unwrap().unwrap();
    (id, manifest.parts)
}

/// What a database holds now.
fn now_in(store: &Kept) -> Contents {
    let copy = SqlStore(store.0.copy().unwrap());
    let shelf = Shelf::default();
    let (id, parts) = copied(&copy, &shelf, "now/");
    held(&shelf, "now/", (&id, parts))
}

fn shows(line: &Line, rebuilt: &Rebuilt, wanted: Contents) {
    let manifest = rebuilt.manifest.clone().unwrap();
    assert!(manifest.is_rebuilt && manifest.until.is_none());
    let id = &manifest.backup_id;
    let has = held(&line.shelf, &format!("backups/{id}/"), (id, manifest.parts));
    assert_eq!(has.differ(wanted), Vec::<String>::new());
    let left = line.shelf.kept.borrow();
    assert!(left.keys().all(|name| !name.starts_with("rebuilding/")));
}

/// A line with its first full copy.
fn begun() -> Line {
    let line = Line::begins();
    line.changes();
    full(&line);
    line
}

pub(super) fn full(line: &Line) -> (Id<Generation>, Id<Backup>) {
    line.clock.pass(WEEK);
    line.sends();
    line.night();
    line.sends();
    line.copies().unwrap();
    let last = line.full().pop().unwrap();
    let mut parts = last.split('/');
    let generation = parts.next().unwrap().parse().unwrap();
    (generation, parts.nth(1).unwrap().parse().unwrap())
}

/// The end of the last change that is there.
fn newest_end(line: &Line) -> Timestamp {
    let files = line.files(&line.sending().generation);
    let mut lines = files.iter().rev().flat_map(|file| file.lines.iter().rev());
    let last = lines.find_map(|(_, said)| {
        let openmind_core::ledger::Said::End(mark) = said else {
            return None;
        };
        Some(mark.at_ms)
    });
    Timestamp::from_millisecond(last.unwrap()).unwrap()
}

fn add_tags(line: &Line, from: i64) {
    let sql = "WITH RECURSIVE n(i) AS (SELECT ?1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1 + 1200)
         INSERT INTO tags (tag_id, name, color, kind)
         SELECT 'tag_' || printf('%026d', i), 'Tag ' || i, '#336699', 'person' FROM n";
    let store = &line.studio.store.0;
    let done: Result<_, DbFault> =
        openmind_store::ledger::change(store, |tx| tx.run(sql, &[from.into()]));
    done.unwrap();
}

#[test]
fn the_newest_state_and_an_earlier_one_come_back_row_by_row() {
    let line = begun();
    line.changes();
    add_tags(&line, 1);
    line.sends();
    let (then, moment) = (now_in(&line.studio.store), newest_end(&line));
    // The line has the time of the real clock in it, to the millisecond.
    std::thread::sleep(std::time::Duration::from_millis(3));
    line.run("DELETE FROM tags WHERE name LIKE '%7'");
    line.changes();
    line.sends();

    let earlier = rebuilt(&line, moment);
    shows(&line, &earlier, then);
    let RebuildAnswer::Rebuilt {
        shows_at,
        begins_anew_at,
        has_doubles,
        is_passed_over,
        erased_since,
        backup_id,
    } = earlier.answer
    else {
        panic!("{earlier:?}");
    };
    assert_eq!((shows_at, begins_anew_at), (moment, None));
    assert_eq!(
        (has_doubles, is_passed_over, erased_since),
        (false, false, 0)
    );
    assert_eq!(
        i64::try_from(backup_id.made_at_ms()),
        Ok(moment.as_millisecond())
    );

    let last = rebuilt(&line, Timestamp::MAX);
    shows(&line, &last, now_in(&line.studio.store));
}

#[test]
fn what_was_marked_as_replaced_is_still_read_and_the_first_of_two_files_counts() {
    let line = begun();
    line.changes();
    line.sends();
    line.changes();
    line.sends();
    let wanted = || now_in(&line.studio.store);
    let names = line.vault.names();
    openmind_ports::ledger::Ledger::replaced(&line.vault, &names)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(line.vault.names(), Vec::<String>::new());
    shows(&line, &rebuilt(&line, Timestamp::MAX), wanted());

    // Someone with our keys writes another end of the story under a name that is free now.
    let generation = line.sending().generation;
    let last = names
        .iter()
        .rfind(|name| name.contains("/changes/"))
        .unwrap();
    let root = secrets().root;
    let first = {
        let marked = line.vault.marked.borrow();
        let (_, (bytes, _)) = marked.iter().find(|(name, _)| name == last).unwrap();
        open(&root, last, bytes).unwrap()
    };
    let forged = close(&root, &first.head, &[], [9; _]).unwrap();
    assert!(last.starts_with(generation.as_str()));
    openmind_ports::ledger::Ledger::add(&line.vault, last, &forged, Timestamp::MAX)
        .now_or_never()
        .unwrap()
        .unwrap();
    let back = rebuilt(&line, Timestamp::MAX);
    shows(&line, &back, wanted());
    assert!(matches!(
        back.answer,
        RebuildAnswer::Rebuilt {
            has_doubles: true,
            ..
        }
    ));
}

#[test]
fn a_missing_or_damaged_file_stops_it_and_says_until_when_it_is_good() {
    for is_missing in [true, false] {
        let line = begun();
        line.changes();
        line.sends();
        let good = newest_end(&line);
        line.changes();
        line.sends();
        line.changes();
        line.sends();
        let sending = line.sending();
        let name = file_name(&sending.generation, sending.next_place - 2);
        {
            let mut kept = line.vault.kept.borrow_mut();
            if is_missing {
                kept.remove(&name);
            } else {
                kept.get_mut(&name).unwrap().0[60] ^= 1;
            }
        }
        let back = rebuilt(&line, Timestamp::MAX);
        let RebuildAnswer::Refused {
            why,
            file,
            good_until,
        } = back.answer
        else {
            panic!("{back:?}");
        };
        assert_eq!((why, good_until), (RebuildRefusal::Torn, Some(good)));
        let next = file_name(&sending.generation, sending.next_place - 1);
        assert_eq!(file.unwrap(), if is_missing { next } else { name });
        let back = rebuilt(&line, good);
        assert!(matches!(back.answer, RebuildAnswer::Rebuilt { .. }));
    }
}

#[test]
fn a_full_copy_that_is_damaged_gives_way_to_the_one_before() {
    let line = begun();
    line.changes();
    let (generation, backup) = full(&line);
    line.changes();
    line.sends();
    let part = copy_folder(&generation, &backup) + "0000";
    line.vault.kept.borrow_mut().get_mut(&part).unwrap().0[60] ^= 1;
    shows(
        &line,
        &rebuilt(&line, Timestamp::MAX),
        now_in(&line.studio.store),
    );
    line.vault
        .kept
        .borrow_mut()
        .retain(|name, _| !name.contains("/full/"));
    let none = rebuilt(&line, Timestamp::MAX).answer;
    assert!(matches!(
        none,
        RebuildAnswer::Refused {
            why: RebuildRefusal::NoCopy,
            ..
        }
    ));
}

#[test]
fn a_ledger_that_began_anew_without_a_full_copy_is_named() {
    let line = begun();
    line.sends();
    line.run("DELETE FROM _ledger_readers WHERE reader = 'sender'");
    line.changes();
    line.sends();
    let back = rebuilt(&line, Timestamp::MAX);
    assert!(matches!(
        back.answer,
        RebuildAnswer::Rebuilt {
            begins_anew_at: Some(_),
            ..
        }
    ));
}

/// The older database has not seen the last steps yet.
fn upgraded() -> (Line, Kept, Id<Generation>) {
    let line = Line::begins();
    let store = SqlStore(Sqlite::new().unwrap());
    let all = migrations::ALL;
    let then = all.split_last_chunk::<3>().unwrap().0;
    migrations::migrate(&store.0, then, Timestamp::UNIX_EPOCH).unwrap();
    line.vault.kept.borrow_mut().clear();
    line.sends_from(&store);
    let generation = store.sending().unwrap().unwrap().generation;
    let shelf = Shelf::default();
    let (id, _) = copied(&store, &shelf, "");
    let folder = copy_folder(&generation, &id);
    for (name, bytes) in shelf.kept.borrow().iter() {
        let file = (bytes.clone(), Timestamp::MAX);
        line.vault
            .kept
            .borrow_mut()
            .insert(format!("{folder}{name}"), file);
    }
    write_tag(&store, "before");
    line.sends_from(&store);
    migrations::migrate(&store.0, all, Timestamp::UNIX_EPOCH).unwrap();
    write_tag(&store, "after");
    line.sends_from(&store);
    (line, store, generation)
}

fn write_tag(store: &Kept, name: &str) {
    let sql = "INSERT INTO tags (tag_id, name, color, kind) VALUES (?1, ?1, '#336699', 'person')";
    let done: Result<_, DbFault> =
        openmind_store::ledger::change(&store.0, |tx| tx.run(sql, &[name.into()]));
    done.unwrap();
}

#[test]
fn an_upgrade_in_the_middle_runs_again_at_its_place() {
    let (line, store, _) = upgraded();
    let back = rebuilt(&line, Timestamp::MAX);
    shows(&line, &back, now_in(&store));
    let steps = u32::try_from(migrations::ALL.len()).unwrap();
    assert_eq!(back.manifest.unwrap().schema_version, steps);
}

fn proof(line: &Line, pair: &Pair) -> Proof {
    with(line, |tools| prove(tools, pair).now_or_never())
        .unwrap()
        .unwrap()
}

/// Two full copies with changes between them.
fn week() -> (Line, Pair) {
    let line = Line::begins();
    line.changes();
    let (generation, older) = full(&line);
    line.changes();
    add_tags(&line, 1);
    line.sends();
    line.changes();
    line.run("DELETE FROM tags WHERE name LIKE '%3'");
    let (_, newer) = full(&line);
    line.changes();
    line.sends();
    let pair = Pair {
        generation,
        older,
        newer,
    };
    (line, pair)
}

#[test]
fn each_week_the_old_copy_and_the_changes_make_the_new_one() {
    let (line, pair) = week();
    let Proof::Same { place } = proof(&line, &pair) else {
        panic!("{:?}", proof(&line, &pair));
    };
    // From there on everything is there that the newer copy needs.
    let needed = file_name(&pair.generation, place);
    let newer = copy_folder(&pair.generation, &pair.newer);
    let mut kept = line.vault.kept.borrow_mut();
    kept.retain(|name, _| {
        *name >= needed && name.contains("/changes/") || name.starts_with(&newer)
    });
    drop(kept);
    shows(
        &line,
        &rebuilt(&line, Timestamp::MAX),
        now_in(&line.studio.store),
    );
}

#[test]
fn a_change_that_nobody_saw_shows_in_the_proof() {
    let line = Line::begins();
    line.changes();
    let (generation, older) = full(&line);
    line.run("DELETE FROM _ledger_readers WHERE reader = 'test'");
    line.run("DROP TRIGGER _ledger_INSERT_tags");
    add_tags(&line, 1);
    line.run("CREATE TRIGGER _ledger_INSERT_tags AFTER INSERT ON tags WHEN 0 BEGIN SELECT 1; END");
    line.changes();
    let (_, newer) = full(&line);
    let pair = Pair {
        generation,
        older,
        newer,
    };
    let wanted = Proof::Different {
        tables: vec!["tags".to_owned()],
    };
    assert_eq!(proof(&line, &pair), wanted);
}

#[test]
fn a_proof_names_what_is_missing() {
    let (line, pair) = week();
    let missing = file_name(&pair.generation, 2);
    line.vault.kept.borrow_mut().remove(&missing);
    assert!(matches!(proof(&line, &pair), Proof::Torn { file } if file.contains("/changes/")));
    let (line, pair) = week();
    let part = copy_folder(&pair.generation, &pair.newer) + "0000";
    line.vault.kept.borrow_mut().remove(&part);
    let wanted = Proof::Torn {
        file: pair.newer.to_string(),
    };
    assert_eq!(proof(&line, &pair), wanted);
}
