//! One pass over the old bucket: copy what is missing or differs, and in the last pass remove
//! what the old side no longer has.

use std::collections::{BTreeMap, BTreeSet};

use futures_util::future::join_all;
use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::MoveObject;
use openmind_core::moving::{MoveFault, NewSide};
use openmind_ports::moving::OldInstance;

use super::{Stuck, World};

const NAMES_PER_PAGE: u32 = 500;
const AT_ONCE: usize = 4;
const TIME_WORKING: SignedDuration = SignedDuration::from_mins(5);

pub(crate) enum FilesStep {
    Complete(NewSide),
    TimeUp(NewSide),
}

fn is_time_up(world: &World<'_>, started: Timestamp) -> bool {
    world.clock.now().duration_since(started) >= TIME_WORKING
}

async fn old_entries(old: &dyn OldInstance) -> Result<Vec<MoveObject>, Stuck> {
    let mut all = Vec::new();
    let mut cursor = None;
    loop {
        let page = old.names(cursor.as_deref()).await.map_err(Stuck::from)?;
        all.extend(page.items);
        let Some(next) = page.cursor else {
            return Ok(all);
        };
        cursor = Some(next);
    }
}

async fn ours_entries(world: &World<'_>) -> Result<BTreeMap<String, (u64, String)>, Stuck> {
    let mut all = BTreeMap::new();
    let mut cursor = None;
    loop {
        let page = world
            .ours
            .page(cursor.as_deref(), NAMES_PER_PAGE)
            .await
            .map_err(Stuck::Service)?;
        for entry in page.items {
            let is_ours = !entry.name.starts_with("upkeep/") && !entry.name.starts_with("backups/");
            if is_ours {
                all.insert(entry.name, (entry.size_bytes, entry.etag));
            }
        }
        let Some(next) = page.cursor else {
            return Ok(all);
        };
        cursor = Some(next);
    }
}

async fn copy_one(
    world: &World<'_>,
    old: &dyn OldInstance,
    entry: &MoveObject,
) -> Result<(), Stuck> {
    let found = old.object(&entry.name).await.map_err(Stuck::from)?;
    let length = u64::try_from(found.bytes.len()).unwrap_or(u64::MAX);
    if found.etag != entry.etag || length != entry.size_bytes {
        return Err(Stuck::Fault(MoveFault::FilesDiffer));
    }
    world
        .archive
        .put(&entry.name, found.bytes)
        .await
        .map_err(Stuck::Service)?;
    let stored = world
        .ours
        .object(&entry.name)
        .await
        .map_err(Stuck::Service)?
        .ok_or(Stuck::Fault(MoveFault::FilesDiffer))?;
    if stored.size_bytes != entry.size_bytes || stored.etag != entry.etag {
        return Err(Stuck::Fault(MoveFault::FilesDiffer));
    }
    Ok(())
}

async fn copy_needed(
    world: &World<'_>,
    old: &dyn OldInstance,
    needed: &[&MoveObject],
    started: Timestamp,
) -> Result<bool, Stuck> {
    for chunk in needed.chunks(AT_ONCE) {
        if is_time_up(world, started) {
            return Ok(false);
        }
        let runs = chunk.iter().map(|entry| copy_one(world, old, entry));
        for outcome in join_all(runs).await {
            outcome?;
        }
    }
    Ok(true)
}

async fn remove_extras(
    world: &World<'_>,
    ours: &BTreeMap<String, (u64, String)>,
    old: &[MoveObject],
    started: Timestamp,
) -> Result<bool, Stuck> {
    let names: BTreeSet<&str> = old.iter().map(|entry| entry.name.as_str()).collect();
    for name in ours.keys() {
        if names.contains(name.as_str()) {
            continue;
        }
        if is_time_up(world, started) {
            return Ok(false);
        }
        world.archive.remove(name).await.map_err(Stuck::Service)?;
    }
    Ok(true)
}

pub(crate) async fn sync(
    world: &World<'_>,
    side: &NewSide,
    old: &dyn OldInstance,
    is_last: bool,
    now: Timestamp,
) -> Result<FilesStep, Stuck> {
    let started = world.clock.now();
    let listed = old_entries(old).await?;
    let ours = ours_entries(world).await?;
    let needed: Vec<&MoveObject> = listed
        .iter()
        .filter(|entry| ours.get(&entry.name) != Some(&(entry.size_bytes, entry.etag.clone())))
        .collect();
    let mut next = side.clone();
    next.files = u64::try_from(listed.len()).unwrap_or(u64::MAX);
    next.bytes = listed
        .iter()
        .fold(0_u64, |all, entry| all.saturating_add(entry.size_bytes));
    next.last_seen_at = now;
    if !copy_needed(world, old, &needed, started).await? {
        return Ok(FilesStep::TimeUp(next));
    }
    if is_last && !remove_extras(world, &ours, &listed, started).await? {
        return Ok(FilesStep::TimeUp(next));
    }
    next.is_files_complete = true;
    Ok(FilesStep::Complete(next))
}
