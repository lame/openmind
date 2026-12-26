//! The nightly backup and its weekly trial.

use async_trait::async_trait;
use futures_util::FutureExt;
use openmind_contract::upkeep::{
    BackupComparison, BackupInfo, BackupState, Backups, MakeBackup, TrialState, TryBackup,
};
use openmind_core::access::OwnWork;
use openmind_core::backup::{Manifest, Seal, TableSum, Tally, Unpacker};
use openmind_ports::backups::{Copier, TrialRestore};
use openmind_ports::service::ServiceFault;
use openmind_store::backup::restore;
use openmind_testkit::archive::Shelf;

use super::office::{ANA, Office};
use super::second_factor::read;
use super::*;
use crate::backups::{CompareBackup, ListBackups, Tools, fetch, run_due};

/// Really restores, in a database of its own.
struct Room<'a> {
    shelf: &'a Shelf,
    /// Then something is lost on the way.
    forgets: bool,
}

#[async_trait(?Send)]
impl TrialRestore for Room<'_> {
    async fn run(&self, manifest: &Manifest) -> Result<Vec<TableSum>, ServiceFault> {
        let root = secrets().root;
        let seal = Seal {
            root: &root,
            backup: &manifest.backup_id,
        };
        let parts = fetch(self.shelf, seal, manifest.parts).await?;
        let database = Sqlite::new().unwrap();
        let when = (manifest.schema_version, Timestamp::UNIX_EPOCH);
        let restored = restore(&database, when, |each| {
            let mut unpacker = Unpacker::default();
            for part in &parts {
                unpacker.add(part, each).unwrap();
            }
            unpacker.finish(each).unwrap();
            Ok(())
        });
        restored.unwrap();
        if self.forgets {
            let lost = database.transact(|tx| tx.script("DELETE FROM role_grants"));
            lost.unwrap();
        }
        let mut tally = Tally::default();
        let copied = SqlStore(database).copy_out(&mut |line| {
            tally.add(line);
            Ok(())
        });
        copied.unwrap();
        Ok(tally.finish())
    }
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
    // The probe, the part, the reading back, the manifest.
    for fails_after in 0..4 {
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
