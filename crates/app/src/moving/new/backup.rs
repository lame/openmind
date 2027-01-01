//! The backup of the old side: ask for it, wait for it, copy it here, try it, and make it ours.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::MoveState;
use openmind_contract::upkeep::KeptState;
use openmind_core::backup::{Line, MANIFEST, Manifest, Seal, Stopped, Unpacker, part_name};
use openmind_core::keys::Purpose;
use openmind_core::moving::{MoveFault, MoveReport, NewSide};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::backups::{How, MovedHere, ReplaceFault, Replacement};
use openmind_ports::database::DbFault;
use openmind_ports::moving::{OldFault, OldInstance, OldObject};

use super::{Stuck, World};
use crate::backups::{MOST_SEALED, Tools, fetch, place, restores};
use crate::restore::read_manifest;

const POLL: SignedDuration = SignedDuration::from_secs(2);
const ASK_AGAIN: SignedDuration = SignedDuration::from_secs(30);

/// Whether the backup must have begun after the moment it was asked for, or after another moment.
pub(crate) enum Since {
    Asked,
    At(Timestamp),
}

pub(crate) enum WaitOutcome {
    Found(NewSide),
    Wait(NewSide, Timestamp),
}

pub(crate) struct Copied {
    pub manifest: Manifest,
    pub size: u64,
}

fn seconds_between(from: Timestamp, to: Timestamp) -> u64 {
    to.duration_since(from).unsigned_abs().as_secs()
}

fn as_fault(state: KeptState) -> MoveFault {
    match state {
        KeptState::NeedsNewerRelease => MoveFault::NeedsNewerRelease,
        KeptState::NotOpen | KeptState::NotFinished | KeptState::Restore => {
            MoveFault::ManifestNotReadable
        }
    }
}

async fn read_object(old: &dyn OldInstance, name: &str) -> Result<OldObject, Stuck> {
    match old.object(name).await {
        Ok(found) => Ok(found),
        Err(OldFault::Service(fault)) => Err(Stuck::Service(fault)),
        Err(OldFault::Refused(_)) => Err(Stuck::Fault(MoveFault::ManifestNotReadable)),
    }
}

pub(crate) async fn wait(
    _world: &World<'_>,
    old: &dyn OldInstance,
    side: NewSide,
    since: Since,
    now: Timestamp,
) -> Result<WaitOutcome, Stuck> {
    let Some(asked_at) = side.backup_asked_at else {
        let asked = old.ask_backup().await.map_err(Stuck::from)?;
        let mut next = side.touched(now);
        next.backup_asked_at = Some(asked.asked_at);
        return Ok(WaitOutcome::Wait(next, after(now, POLL)));
    };
    let state = old.state().await.map_err(Stuck::from)?;
    let threshold = match since {
        Since::Asked => asked_at,
        Since::At(at) => at,
    };
    let is_backing_up = state.is_backing_up;
    if let Some(backup) = state.newest_backup
        && backup.began_at >= threshold
    {
        let mut next = side.touched(now);
        next.backup = Some(backup.id);
        next.backup_seconds = Some(seconds_between(asked_at, now));
        return Ok(WaitOutcome::Found(next));
    }
    if !is_backing_up && now >= after(asked_at, ASK_AGAIN) {
        let asked = old.ask_backup().await.map_err(Stuck::from)?;
        let mut next = side.touched(now);
        next.backup_asked_at = Some(asked.asked_at);
        return Ok(WaitOutcome::Wait(next, after(now, POLL)));
    }
    let next = side.touched(now);
    Ok(WaitOutcome::Wait(next, after(now, POLL)))
}

pub(crate) async fn copy(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: &NewSide,
) -> Result<Copied, Stuck> {
    let id = side
        .backup
        .clone()
        .ok_or(DbFault::Corrupt { column: "backup" })?;
    let seal = Seal {
        root: world.root,
        backup: &id,
    };
    let manifest_name = place(&id) + MANIFEST;
    let manifest_old = read_object(old, &manifest_name).await?;
    let knows = world.copier.knows_steps();
    let manifest = read_manifest(Some(&manifest_old.bytes), seal, knows)
        .map_err(|state| Stuck::Fault(as_fault(state)))?;
    world
        .archive
        .put(&manifest_name, manifest_old.bytes)
        .await
        .map_err(Stuck::Service)?;
    let limit = u64::try_from(MOST_SEALED).unwrap_or(u64::MAX);
    let mut total = 0_u64;
    for number in 0..manifest.parts {
        let name = place(&id) + &part_name(number);
        let part = read_object(old, &name).await?;
        let length = u64::try_from(part.bytes.len()).unwrap_or(u64::MAX);
        total = total.saturating_add(length);
        if total > limit {
            return Err(Stuck::Fault(MoveFault::TooLarge));
        }
        world
            .archive
            .put(&name, part.bytes)
            .await
            .map_err(Stuck::Service)?;
    }
    Ok(Copied {
        manifest,
        size: total,
    })
}

pub(crate) async fn trial(
    world: &World<'_>,
    side: &NewSide,
    manifest: &Manifest,
    now: Timestamp,
) -> Result<NewSide, Stuck> {
    let tools = Tools {
        store: world.store,
        copier: world.copier,
        archive: world.archive,
        trial: world.trial,
    };
    let started = world.clock.now();
    let is_equal = restores(tools, world.root, manifest)
        .await
        .map_err(Stuck::Service)?;
    if !is_equal {
        return Err(Stuck::Fault(MoveFault::TablesDiffer));
    }
    let took = seconds_between(started, world.clock.now());
    let mut next = side.clone();
    next.trial_seconds = Some(took);
    next.last_seen_at = now;
    Ok(next)
}

pub(crate) fn report_of(side: &NewSide, manifest: &Manifest, old: &MoveState) -> MoveReport {
    let passkey_only_people = u64::try_from(old.passkey_only_people.len()).unwrap_or(u64::MAX);
    report_of_parts(
        side,
        manifest,
        old.settings_at_cloudflare.clone(),
        passkey_only_people,
    )
}

pub(crate) fn report_of_parts(
    side: &NewSide,
    manifest: &Manifest,
    settings_not_travelling: Vec<String>,
    passkey_only_people: u64,
) -> MoveReport {
    MoveReport {
        tables: manifest.tables.clone(),
        files: side.files,
        bytes: side.bytes,
        backup_seconds: side.backup_seconds.unwrap_or(0),
        trial_seconds: side.trial_seconds.unwrap_or(0),
        settings_not_travelling,
        passkey_only_people,
        is_equal: true,
    }
}

pub(crate) fn with_tables(
    mut report: MoveReport,
    side: &NewSide,
    manifest: &Manifest,
) -> MoveReport {
    report.tables.clone_from(&manifest.tables);
    report.files = side.files;
    report.bytes = side.bytes;
    report.backup_seconds = side.backup_seconds.unwrap_or(0);
    report.trial_seconds = side.trial_seconds.unwrap_or(0);
    report.is_equal = true;
    report
}

pub(crate) async fn remove_one(
    world: &World<'_>,
    id: &openmind_core::id::Id<openmind_core::id::Backup>,
) -> Result<(), Stuck> {
    world
        .archive
        .remove_all(&place(id))
        .await
        .map_err(Stuck::Service)
}

fn backup_id_of(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("backups/")?;
    let (id, _) = rest.split_once('/')?;
    (!id.is_empty()).then_some(id)
}

pub(crate) async fn remove_other_backups(
    world: &World<'_>,
    keep: &openmind_core::id::Id<openmind_core::id::Backup>,
) -> Result<(), Stuck> {
    let names = world
        .archive
        .names("backups/")
        .await
        .map_err(Stuck::Service)?;
    let others: BTreeSet<String> = names
        .iter()
        .filter_map(|name| backup_id_of(name))
        .filter(|id| *id != keep.as_str())
        .map(str::to_owned)
        .collect();
    for id in others {
        world
            .archive
            .remove_all(&format!("backups/{id}/"))
            .await
            .map_err(Stuck::Service)?;
    }
    Ok(())
}

fn stopped(stopped: Stopped<DbFault>) -> DbFault {
    match stopped {
        Stopped::Broken => DbFault::Corrupt { column: "backup" },
        Stopped::By(fault) => fault,
    }
}

fn seal_email_from(
    world: &World<'_>,
    email_from: Option<&String>,
) -> Result<Option<String>, Stuck> {
    let Some(address) = email_from else {
        return Ok(None);
    };
    let mut nonce = [0_u8; openmind_core::keys::NONCE_BYTES];
    world.entropy.fill(&mut nonce);
    let value = Secret::new(address.clone());
    let sealed = world
        .root
        .seal(Purpose::Variable, "EMAIL_FROM live", &value, nonce)
        .map_err(|_| Stuck::Db(DbFault::TooLarge))?;
    Ok(Some(sealed))
}

pub(crate) async fn replace_move(
    world: &World<'_>,
    side: &NewSide,
    manifest: &Manifest,
    bytes: u64,
    now: Timestamp,
) -> Result<(), Stuck> {
    let seal = Seal {
        root: world.root,
        backup: &manifest.backup_id,
    };
    let parts = fetch(world.archive, seal, manifest.parts)
        .await
        .map_err(Stuck::Service)?;
    let email_from = seal_email_from(world, side.email_from.as_ref())?;
    let how = How::Move(Box::new(MovedHere {
        old_address: side.from.clone(),
        email_from,
        new_side: side.clone(),
    }));
    let mut feed = |each: &mut dyn FnMut(Line<'_>) -> Result<(), DbFault>| {
        let mut unpacker = Unpacker::default();
        for part in &parts {
            unpacker.add(part, each).map_err(stopped)?;
        }
        unpacker.finish(each).map_err(stopped)
    };
    world
        .replacer
        .replace(
            manifest,
            bytes,
            now,
            Replacement {
                how,
                erased: &[],
                feed: &mut feed,
            },
        )
        .map_err(|fault| match fault {
            ReplaceFault::Db(fault) => Stuck::Db(fault),
            ReplaceFault::Moving => Stuck::Fault(MoveFault::Refused),
        })?;
    Ok(())
}
