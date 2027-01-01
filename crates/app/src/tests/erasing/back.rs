//! A backup, a restore, and the bucket, over the big scene.

use std::collections::BTreeSet;

use futures_util::FutureExt;
use jiff::Timestamp;
use openmind_contract::upkeep::{KeptBackup, MakeBackup, RestoreAnswer};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::backup::{Line, Manifest, Seal, Stopped, Unpacker};
use openmind_core::id::{Backup, Id};
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{Copier as _, HeldGoes, How, Replacement, Replacer};
use openmind_ports::database::DbFault;
use openmind_ports::moving::NoOldInstances;
use openmind_ports::repos::moves::MoveStood;
use openmind_ports::repos::{Ending, Store};
use openmind_testkit::archive::Shelf;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::videos::VideoShelf;
use openmind_testkit::websites::SomeWebsites;

use super::super::backups::Room;
use super::*;
use crate::action::Ask;
use crate::backups::{Tools, run_due};
use crate::effects::Outside;
use crate::restore::{RestoreFault, Restoring, kept, restore};

struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

pub(super) struct Back {
    pub scene: Scene,
    pub shelf: Shelf,
    pub forgets: bool,
}

fn plain(stopped: Stopped<DbFault>) -> DbFault {
    match stopped {
        Stopped::Broken => DbFault::Corrupt { column: "backup" },
        Stopped::By(fault) => fault,
    }
}

impl Back {
    pub fn open() -> Self {
        Self {
            scene: Scene::ready(),
            shelf: Shelf::default(),
            forgets: false,
        }
    }

    pub fn office(&self) -> &Office {
        &self.scene.desk.classes.office
    }

    pub fn studio(&self) -> &Studio {
        &self.office().studio
    }

    fn with_store<T>(
        &self,
        studio: &Studio,
        now: Timestamp,
        work: impl FnOnce(Tools<'_>, &Ask<'_>) -> T,
    ) -> T {
        let actor = Actor::Job(OwnWork::TimedJobs);
        let ask = Ask {
            now,
            ..studio.ask(&actor)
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
        work(tools, &ask)
    }

    pub fn with<T>(&self, work: impl FnOnce(Tools<'_>, &Ask<'_>) -> T) -> T {
        self.with_store(self.studio(), self.office().now, work)
    }

    pub fn back_up(&self) -> Id<Backup> {
        assert!(self.office().act(ANA, &MakeBackup {}).is_ok());
        let done = self.with(|tools, ask| run_due(tools, ask).now_or_never());
        done.unwrap().unwrap();
        self.kept_of(self.studio())[0].backup_id.clone()
    }

    pub fn kept_of(&self, studio: &Studio) -> Vec<KeptBackup> {
        let knows = studio.store.knows_steps();
        let found = kept(&self.shelf, Some(&studio.secrets.root), knows).now_or_never();
        found.unwrap().unwrap()
    }

    pub fn try_to(
        &self,
        id: &Id<Backup>,
        needs_fresh: bool,
    ) -> Result<RestoreAnswer, RestoreFault> {
        self.restore_on(self.studio(), id, needs_fresh)
    }

    pub fn restore_on(
        &self,
        studio: &Studio,
        id: &Id<Backup>,
        needs_fresh: bool,
    ) -> Result<RestoreAnswer, RestoreFault> {
        let now = self.office().now;
        let found = self.with_store(studio, now, |tools, ask| {
            let clock: &dyn Clock = &At(ask.now);
            restore(
                (tools, &studio.store),
                (&ask.secrets.root, clock),
                id,
                Restoring {
                    needs_fresh,
                    after_move: None,
                },
            )
            .now_or_never()
        });
        found.unwrap()
    }

    pub fn run_due(&self) {
        let done = self.with(|tools, ask| run_due(tools, ask).now_or_never());
        done.unwrap().unwrap();
    }

    pub fn run_due_on(&self, studio: &Studio, now: Timestamp) {
        let done = self.with_store(studio, now, |tools, ask| run_due(tools, ask).now_or_never());
        done.unwrap().unwrap();
    }

    pub fn let_go(studio: &Studio, now: Timestamp) {
        studio.store.let_go(HeldGoes::Out, now).unwrap();
    }

    pub fn does_effects_on(&self, studio: &Studio) {
        self.does_effects_at(studio, self.office().now);
    }

    fn does_effects_at(&self, studio: &Studio, now: Timestamp) {
        let messages = Mailbox::default();
        let videos = VideoShelf::default();
        let rooms = LiveHouse::default();
        let websites = SomeWebsites::default();
        let old_sides = NoOldInstances;
        let clock = At(now);
        let clock: &dyn Clock = &clock;
        let outside = Outside {
            store: &studio.store,
            clock,
            pause: &SetClock::at(clock.now()),
            secrets: &studio.secrets,
            ids: &studio.ids,
            messages: &messages,
            files: &self.scene.files,
            accounts: &self.scene.accounts,
            apps: &self.scene.apps,
            texting: &self.scene.phones,
            videos: &videos,
            rooms: &rooms,
            entropy: &studio.bytes,
            websites: &websites,
            old_sides: &old_sides,
        };
        crate::effects::run_due(outside)
            .now_or_never()
            .unwrap()
            .unwrap();
    }

    pub fn run_errands_on(&self, studio: &Studio, now: Timestamp) {
        Self::let_go(studio, now);
        let actor = Actor::Job(OwnWork::TimedJobs);
        let ask = Ask {
            now,
            ..studio.ask(&actor)
        };
        studio
            .store
            .change(&mut |repos| {
                crate::erasing::plan_errands(repos, &ask)?;
                Ok(Ending::Keep)
            })
            .unwrap();
        self.does_effects_at(studio, now);
    }

    fn manifest_in(studio: &Studio, id: &Id<Backup>) -> Manifest {
        let rows = crate::backups::look(&studio.store, |repos| repos.backups().backups()).unwrap();
        let row = rows.into_iter().find(|row| row.id == *id).unwrap();
        row.manifest.unwrap()
    }

    pub fn parts_in(studio: &Studio, id: &Id<Backup>) -> u32 {
        Self::manifest_in(studio, id).parts
    }

    pub fn restore_direct(&self, source: &Studio, target: &Studio, id: &Id<Backup>) {
        let manifest = Self::manifest_in(source, id);
        let root = source.secrets.root.clone();
        let seal = Seal {
            root: &root,
            backup: id,
        };
        let parts = crate::backups::fetch(&self.shelf, seal, manifest.parts)
            .now_or_never()
            .unwrap()
            .unwrap();
        let size = u64::try_from(parts.iter().map(Vec::len).sum::<usize>()).unwrap();
        let mut feed = |each: &mut dyn FnMut(Line<'_>) -> Result<(), DbFault>| {
            let mut unpacker = Unpacker::default();
            for part in &parts {
                unpacker.add(part, each).map_err(plain)?;
            }
            unpacker.finish(each).map_err(plain)
        };
        let now = self.office().now;
        let done = target.store.replace(
            &manifest,
            size,
            now,
            Replacement {
                how: How::AfterAccident(MoveStood::Works),
                erased: &[],
                feed: &mut feed,
            },
        );
        done.unwrap();
    }

    pub fn backup_ids(&self) -> BTreeSet<String> {
        let kept = self.shelf.kept.borrow();
        kept.keys()
            .filter_map(|name| {
                let rest = name.strip_prefix("backups/")?;
                let (id, _) = rest.split_once('/')?;
                Some(id.to_owned())
            })
            .collect()
    }
}

pub(super) fn trial_balance(studio: &Studio) -> Vec<(String, i64)> {
    studio
        .store
        .0
        .look(|tx| {
            tx.rows(
                "SELECT account, coalesce(sum(amount_cents), 0) AS n FROM journal_lines
                 GROUP BY account ORDER BY account",
                &[],
                |row| Ok((row.text("account")?, row.int("n")?)),
            )
        })
        .unwrap()
}
