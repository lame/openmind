//! The nightly backup and its weekly trial.

use async_trait::async_trait;
use futures_util::FutureExt;
use openmind_contract::upkeep::{
    BackupComparison, BackupInfo, BackupState, Backups, MakeBackup, TrialState, TryBackup,
};
use openmind_core::access::OwnWork;
use openmind_core::backup::{Line, Manifest, Seal};
use openmind_core::id::Backup;
use openmind_ports::backups::{Archive, Breath, Copier, Each, Feed, Found, Replacer, TrialRestore};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::ServiceFault;
use openmind_store::exchange::settle;
use openmind_store::migrations::ALL;
use openmind_testkit::archive::Shelf;

use super::office::{ANA, Office};
use super::second_factor::read;
use super::*;
use crate::backups::{CompareBackup, ListBackups, OwnBackups, Stuck, Tools, bring, run_due};

/// Really restores, in a database of its own.
pub(super) struct Room<'a> {
    pub(super) shelf: &'a Shelf,
    /// Then something is lost on the way.
    pub(super) forgets: bool,
}

#[async_trait(?Send)]
impl TrialRestore for Room<'_> {
    async fn run(&self, manifest: &Manifest) -> Result<Option<Found>, ServiceFault> {
        let root = secrets().root;
        let seal = Seal {
            root: &root,
            backup: &manifest.backup_id,
        };
        restored((self.shelf, &NoBreath), seal, manifest, self.forgets).await
    }
}

/// Restores in a new database. `None` if that cannot be. If it `forgets`, a row is lost on the way.
pub(super) async fn restored(
    (archive, breath): (&dyn Archive, &dyn Breath),
    seal: Seal<'_>,
    manifest: &Manifest,
    mut forgets: bool,
) -> Result<Option<Found>, ServiceFault> {
    let store = SqlStore(Sqlite::new().unwrap());
    let brought = {
        let mut staging = store.begin_staging().unwrap();
        let mut take = |feed: Feed<'_>| {
            staging.take(&mut |each| feed(&mut |line| pass_on(line, &mut forgets, each)))
        };
        bring(
            (&OwnBackups(archive), breath),
            seal,
            manifest.parts,
            &mut take,
        )
        .await
    };
    let brought = match brought {
        Ok(brought) => brought,
        Err(Stuck::Service(fault)) => return Err(fault),
        Err(Stuck::Db(_) | Stuck::Broken) => return Ok(None),
    };
    let now = || Timestamp::UNIX_EPOCH;
    let settled = settle(&store.0, (manifest.schema_version, ALL), (&now, &NoBreath));
    let Ok(shape) = settled.await else {
        return Ok(None);
    };
    let tables = brought.tally.finish().ok();
    Ok(tables.map(|tables| Found { tables, shape }))
}

/// But for the first row, if it is to be lost.
fn pass_on(line: Line<'_>, forgets: &mut bool, each: Each<'_>) -> Result<(), DbFault> {
    let is_lost = matches!(line, Line::Row(_)) && std::mem::take(forgets);
    if is_lost { Ok(()) } else { each(line) }
}

/// Nobody else waits in a test.
pub(super) struct NoBreath;

#[async_trait(?Send)]
impl Breath for NoBreath {
    async fn take(&self) {}
}

struct Night {
    office: Office,
    shelf: Shelf,
    forgets: bool,
}

impl Night {
    fn falls() -> Self {
        Self {
            office: Office::open(),
            shelf: Shelf::default(),
            forgets: false,
        }
    }

    fn work(&self) -> Timestamp {
        let studio = &self.office.studio;
        let ask = Ask {
            now: self.office.now,
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        let room = Room {
            shelf: &self.shelf,
            forgets: self.forgets,
        };
        let tools = Tools {
            store: &studio.store,
            copier: &studio.store,
            archive: &self.shelf,
            trial: &room,
            breath: &NoBreath,
        };
        run_due(tools, &ask).now_or_never().unwrap().unwrap()
    }

    fn go_to(&mut self, now: &str) {
        self.office.now = now.parse().unwrap();
    }

    fn list(&self) -> Backups {
        read(self.office.look::<ListBackups>(ANA))
    }

    fn only(&self) -> BackupInfo {
        let [backup] = self.list().items.try_into().unwrap();
        backup
    }
}

#[test]
fn a_backup_is_made_each_night_and_tried_in_an_empty_database() {
    let mut night = Night::falls();
    night.work();
    let first = night.only();
    assert_eq!(first.state, BackupState::Checked);
    assert_eq!(first.trial, Some(TrialState::Equal));
    assert_eq!(first.tried_at, Some(night.office.now));
    assert!(first.size_bytes > 0);
    let kept = night.shelf.kept.borrow().clone();
    let place = format!("backups/{}/", first.backup_id);
    let names: Vec<_> = kept.keys().map(|name| &name[place.len()..]).collect();
    assert_eq!(names, ["0000", "manifest"]);

    // Three at night in New York. A minute before, nothing is due.
    night.go_to("2027-01-06T07:59:00Z");
    assert_eq!(night.work(), "2027-01-06T08:00:00Z".parse().unwrap());
    night.go_to("2027-01-06T08:00:00Z");
    night.work();
    let list = night.list();
    assert_eq!(list.items.len(), 2);
    assert_eq!(list.items[0].trial, None, "a trial comes once a week");
    assert!(!list.is_failing);
}

#[test]
fn before_there_is_a_company_there_is_nothing_to_keep() {
    let night = Night::falls();
    night.office.studio.script("DELETE FROM company");
    night.work();
    assert!(night.shelf.kept.borrow().is_empty());
}

#[test]
fn a_try_that_fails_anywhere_is_made_again_and_leaves_nothing_behind() {
    // The probe, the part, the reading back, the manifest, and reading that back.
    for fails_after in 0..5 {
        let mut night = Night::falls();
        night.shelf.fails_after.set(Some(fails_after));
        night.work();
        let list = night.list();
        assert!(list.is_failing, "{fails_after}");
        let states: Vec<_> = list.items.iter().map(|it| it.state).collect();
        assert!(!states.contains(&BackupState::Checked), "{fails_after}");

        night.go_to("2027-01-05T14:01:00Z");
        night.work();
        assert_eq!(night.only().state, BackupState::Checked);
        assert!(!night.list().is_failing);
        assert_eq!(night.shelf.kept.borrow().len(), 2);
    }
}

#[test]
fn what_does_not_read_back_is_no_backup() {
    let night = Night::falls();
    night.shelf.spoils.set(true);
    night.work();
    assert_eq!(night.only().state, BackupState::Failed);
}

#[test]
fn a_trial_says_when_something_is_missing() {
    let mut night = Night::falls();
    night.forgets = true;
    night.work();
    assert_eq!(night.only().trial, Some(TrialState::Different));
}

#[test]
fn a_backup_that_does_not_restore_is_reported_and_holds_up_no_other() {
    for what in ["0000", "manifest"] {
        let mut night = Night::falls();
        night.work();
        let first = night.only().backup_id;
        let name = format!("backups/{first}/{what}");
        *night
            .shelf
            .kept
            .borrow_mut()
            .get_mut(&name)
            .unwrap()
            .last_mut()
            .unwrap() ^= 1;
        let again = TryBackup { backup_id: first };
        night.office.act(ANA, &again).unwrap();
        night.work();
        assert_eq!(night.only().trial, Some(TrialState::Different), "{what}");

        night.go_to("2027-01-13T08:00:00Z");
        night.work();
        assert_eq!(night.list().items[0].trial, Some(TrialState::Equal));
    }
}

#[test]
fn a_trial_that_nobody_could_make_is_reported_and_made_with_the_newest() {
    let mut night = Night::falls();
    night.work();
    let again = TryBackup {
        backup_id: night.only().backup_id,
    };
    night.office.act(ANA, &again).unwrap();
    night.shelf.fails_after.set(Some(0));
    night.work();
    assert!(night.list().is_failing);
    assert_eq!(night.only().trial, None);
    night.go_to("2027-01-05T14:01:00Z");
    night.work();
    assert!(!night.list().is_failing);
    assert_eq!(night.only().trial, Some(TrialState::Equal));
}

#[test]
fn what_is_asked_for_twice_is_done_twice() {
    let mut night = Night::falls();
    night.work();
    night.go_to("2027-01-06T08:00:00Z");
    night.work();
    for backup in night.list().items {
        let backup_id = backup.backup_id;
        night.office.act(ANA, &TryBackup { backup_id }).unwrap();
    }
    assert_eq!(night.work(), night.office.now, "one at a time");
    night.work();
    let trials: Vec<_> = night.list().items.iter().map(|it| it.trial).collect();
    assert_eq!(trials, [Some(TrialState::Equal); 2]);
}

#[test]
fn what_is_asked_for_while_it_runs_is_done_again() {
    let night = Night::falls();
    let (now, later) = (night.office.now, "2027-01-05T14:01:00Z".parse().unwrap());
    let store = &night.office.studio.store;
    let mut next = None;
    let ran = store.change(&mut |repos| {
        let jobs = repos.jobs();
        jobs.begin(JobName::BackUp, later)?;
        jobs.hurry(JobName::BackUp, now)?;
        jobs.went_well(
            JobName::BackUp,
            now,
            "2027-01-06T08:00:00Z".parse().unwrap(),
        )?;
        next = jobs.next(&[JobName::BackUp])?;
        Ok(Ending::Keep)
    });
    ran.unwrap();
    assert_eq!(next, Some(now));
}

/// The platform stops what takes too much memory without a word.
#[test]
fn a_backup_that_is_cut_short_waits_longer_and_is_reported() {
    let night = Night::falls();
    let store = &night.office.studio.store;
    let begin = |next: &str| {
        let next = next.parse().unwrap();
        let begun = store.change(&mut |repos| {
            repos.jobs().begin(JobName::BackUp, next)?;
            Ok(Ending::Keep)
        });
        begun.unwrap();
    };
    begin("2027-01-05T14:01:00Z");
    assert!(!night.list().is_failing, "it runs");
    assert_eq!(night.work(), "2027-01-05T14:01:00Z".parse().unwrap());
    begin("2027-01-05T14:03:00Z");
    assert!(night.list().is_failing, "the one before did not end");
}

#[test]
fn what_is_too_old_leaves_the_archive() {
    let mut night = Night::falls();
    night.work();
    let first = night.only().backup_id;
    night.go_to("2027-01-06T08:00:00Z");
    night.work();
    night.go_to("2027-02-20T08:00:00Z");
    night.work();
    assert_eq!(night.list().items.len(), 3, "the newest stays until then");
    night.go_to("2027-02-21T08:00:00Z");
    night.work();
    let left = night.list().items;
    assert_eq!(left.len(), 3);
    assert_eq!(left[2].backup_id, first, "the first of a month stays");
    assert_eq!(night.shelf.kept.borrow().len(), 6);
}

#[test]
fn a_person_can_ask_for_one_now_and_look_before_a_restore() {
    let mut night = Night::falls();
    night.work();
    let first = night.only();
    night.go_to("2027-01-05T15:00:00Z");
    night.work();
    assert_eq!(night.list().items.len(), 1);
    night.office.act(ANA, &MakeBackup {}).unwrap();
    night.work();
    assert_eq!(night.list().items.len(), 2);

    let again = TryBackup {
        backup_id: first.backup_id.clone(),
    };
    night.office.act(ANA, &again).unwrap();
    assert_eq!(night.list().items[1].trial, Some(TrialState::Asked));
    night.work();
    assert_eq!(night.list().items[1].tried_at, Some(night.office.now));

    night.office.studio.script("DELETE FROM role_grants");
    night.office.studio.script(
        "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         VALUES ('rol_1', 'per_00000000010000000000000000', 'owner', 0);
         INSERT INTO tags VALUES ('tag_1', 'Regulars', '#336699', 'person', NULL, NULL);",
    );
    let input = format!("backup_id={}", first.backup_id);
    let sent = Sent {
        input: Input::Pairs(&input),
        idempotency_key: None,
    };
    let compared: BackupComparison = read(night.office.ask::<CompareBackup>(ANA, sent));
    let of = |name: &str| {
        let table = compared.tables.iter().find(|table| table.table == name);
        table.map(|table| (table.rows_then, table.rows_now))
    };
    assert_eq!(of("tags"), Some((0, 1)));
    assert_eq!(of("people"), Some((4, 4)));
}

/// Gives a backup the shape of a later release, so this one may not open it.
fn newer_manifest(studio: &Studio, backup_id: &Id<Backup>) {
    let version = i64::from(studio.store.knows_steps()).saturating_add(1);
    let sql = "UPDATE backups
               SET manifest_json = json_set(manifest_json, '$.schema_version', ?)
               WHERE backup_id = ?";
    let values = [version.into(), backup_id.as_str().into()];
    let changed: Result<u64, DbFault> = studio.store.0.transact(|tx| tx.run(sql, &values));
    changed.unwrap();
}

#[test]
fn a_backup_from_a_newer_release_is_not_tried_and_stays_asked() {
    let night = Night::falls();
    night.work();
    let first = night.only();
    newer_manifest(&night.office.studio, &first.backup_id);
    night
        .office
        .act(
            ANA,
            &TryBackup {
                backup_id: first.backup_id,
            },
        )
        .unwrap();
    assert_eq!(night.only().trial, Some(TrialState::Asked));
    // As if there were no backup at all, and the one asked for stays as it is.
    assert_eq!(night.work(), "2027-01-05T15:00:00Z".parse().unwrap());
    assert_eq!(night.only().trial, Some(TrialState::Asked));
}

#[test]
fn a_newer_asked_backup_does_not_hold_up_another_nor_spin_the_job() {
    let mut night = Night::falls();
    night.work();
    night.go_to("2027-01-06T08:00:00Z");
    night.work();
    let list = night.list().items;
    assert_eq!(list.len(), 2);
    let newer = list[0].backup_id.clone();
    let older = list[1].backup_id.clone();
    newer_manifest(&night.office.studio, &newer);
    for backup_id in [newer, older] {
        night.office.act(ANA, &TryBackup { backup_id }).unwrap();
    }
    let items = night.list().items;
    assert_eq!(items[0].trial, Some(TrialState::Asked));
    assert_eq!(items[1].trial, Some(TrialState::Asked));
    assert_eq!(night.work(), "2027-01-06T09:00:00Z".parse().unwrap());
    let items = night.list().items;
    assert_eq!(items[0].trial, Some(TrialState::Asked));
    assert_eq!(items[1].trial, Some(TrialState::Equal));
}
