//! Puts a backup in the place of today's data. It is tried in an empty database first, and what
//! may have been done since it was made is held until a person has looked.

use std::collections::BTreeSet;
use std::fmt;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::upkeep::{
    BackupState, KeptBackup, KeptState, RestoreAnswer, RestorePreview, RestoreRefusal, TableThen,
};
use openmind_core::backup::{FORM, MANIFEST, Manifest, Seal};
use openmind_core::id::{Backup, Id};
use openmind_core::keys::RootKey;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{Archive, How, ReplaceFault, Replacer};
use openmind_ports::database::DbFault;
use openmind_ports::repos::moves::MoveStood;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::{FaultKind, Service, ServiceFault};

use crate::backups::{Stuck, Tools, all, clear, look, place, replace, restores};
use crate::moving::old as moving_old;
use crate::moving::old::{RestoreMoment, RestorePlace};

const FOLDER: &str = "backups/";
/// Today's data has to be in a backup no older than this.
const FRESH: SignedDuration = SignedDuration::from_mins(15);

/// Why nobody could tell, or why it did not go through. Nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreFault {
    Db(DbFault),
    Service(ServiceFault),
}

impl From<DbFault> for RestoreFault {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<Stuck> for RestoreFault {
    fn from(stuck: Stuck) -> Self {
        match stuck {
            Stuck::Db(fault) => Self::Db(fault),
            Stuck::Service(fault) => Self::Service(fault),
            Stuck::Broken => Self::Db(DbFault::Corrupt { column: "backup" }),
        }
    }
}

impl From<ServiceFault> for RestoreFault {
    fn from(fault: ServiceFault) -> Self {
        Self::Service(fault)
    }
}

impl openmind_core::telemetry::Plain for RestoreFault {
    fn words(&self) -> String {
        match self {
            Self::Db(fault) => fault.words(),
            Self::Service(fault) => fault.words(),
        }
    }
}

impl fmt::Display for RestoreFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(fault) => fault.fmt(f),
            Self::Service(fault) => fault.fmt(f),
        }
    }
}

/// What is known of a backup from the bucket alone.
pub(crate) fn read_manifest(
    sealed: Option<&[u8]>,
    seal: Seal<'_>,
    knows: u32,
) -> Result<Manifest, KeptState> {
    let sealed = sealed.ok_or(KeptState::NotFinished)?;
    let text = seal.open(MANIFEST, sealed);
    let text = text.map_err(|_| KeptState::NotOpen)?;
    // One of a newer release may say more, so only its number is read first.
    let number = serde_json::from_slice::<serde_json::Value>(&text)
        .ok()
        .and_then(|manifest| manifest.get("schema_version")?.as_u64());
    if number.is_some_and(|number| number > u64::from(knows)) {
        return Err(KeptState::NeedsNewerRelease);
    }
    let manifest = serde_json::from_slice(&text).ok();
    let manifest = manifest.filter(|manifest: &Manifest| manifest.form == FORM);
    manifest.ok_or(KeptState::NotOpen)
}

async fn manifest_of(
    archive: &dyn Archive,
    root: &RootKey,
    id: &Id<Backup>,
    knows: u32,
) -> Result<Result<Manifest, KeptState>, ServiceFault> {
    let sealed = archive.get(&(place(id) + MANIFEST)).await?;
    let seal = Seal { root, backup: id };
    Ok(read_manifest(sealed.as_deref(), seal, knows))
}

/// Every backup in the bucket, the newest first. An empty instance finds those of the one before,
/// and without a root key it only sees that they are there.
pub async fn kept(
    archive: &dyn Archive,
    root: Option<&RootKey>,
    knows: u32,
) -> Result<Vec<KeptBackup>, ServiceFault> {
    let names = archive.names(FOLDER).await?;
    let ids = names.iter().filter_map(|name| {
        let (id, _) = name.strip_prefix(FOLDER)?.split_once('/')?;
        id.parse::<Id<Backup>>().ok()
    });
    let mut ids: Vec<_> = ids.collect();
    ids.sort_by(|one, other| other.as_str().cmp(one.as_str()));
    ids.dedup();
    let mut kept = Vec::new();
    for id in ids {
        let cannot = match root {
            Some(root) => manifest_of(archive, root, &id, knows).await?.err(),
            None => Some(KeptState::NotOpen),
        };
        kept.push(shown(id, cannot));
    }
    Ok(kept)
}

fn shown(id: Id<Backup>, cannot: Option<KeptState>) -> KeptBackup {
    let made_at = i64::try_from(id.made_at_ms()).unwrap_or_default();
    KeptBackup {
        made_at: Timestamp::from_millisecond(made_at).unwrap_or_default(),
        can: cannot.unwrap_or(KeptState::Restore),
        backup_id: id,
    }
}

/// What a backup would bring back, beside today. `store` is `None` if the database was refused.
pub async fn preview(
    (archive, store): (&dyn Archive, Option<&dyn Store>),
    root: &RootKey,
    id: &Id<Backup>,
    knows: u32,
) -> Result<RestorePreview, RestoreFault> {
    let found = manifest_of(archive, root, id, knows).await?;
    let now = store.map(|store| look(store, |repos| repos.backups().rows_now()));
    let now = now.transpose()?;
    let rows_now = |table: &str| {
        let rows = now.as_ref()?.iter().find(|(name, _)| name == table);
        Some(rows.map_or(0, |(_, rows)| *rows))
    };
    let then = found.as_ref().map_or(&[][..], |manifest| &manifest.tables);
    let tables = then.iter().map(|sum| TableThen {
        rows_now: rows_now(&sum.table),
        rows_then: sum.rows,
        table: sum.table.clone(),
    });
    Ok(RestorePreview {
        tables: tables.collect(),
        backup: shown(id.clone(), found.err()),
    })
}

fn refused(why: RestoreRefusal) -> RestoreAnswer {
    RestoreAnswer::Refused { why }
}

/// Whether a backup holds what is there now, but for the last minutes.
fn is_backed_up(tools: Tools<'_>, now: Timestamp) -> Result<bool, DbFault> {
    let since = now.saturating_sub(FRESH).unwrap_or(now);
    let rows = all(tools)?;
    Ok(rows
        .iter()
        .any(|row| row.state == BackupState::Checked && row.started_at >= since))
}

/// Whether the other side answered, and what that means for a restore after a move.
pub fn other_side_gone(
    place: &RestorePlace,
    other_side_is_gone: bool,
    other_answers: bool,
    stood: MoveStood,
) -> Result<Option<MoveStood>, RestoreRefusal> {
    if other_side_is_gone && matches!(place, RestorePlace::OtherSide { .. }) {
        if other_answers {
            return Err(RestoreRefusal::OtherSideAnswers);
        }
        return Ok(Some(stood));
    }
    Ok(None)
}

/// What a restore is allowed to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restoring {
    /// Today's data must be in a backup too.
    pub needs_fresh: bool,
    /// The move as it stood when the caller verified that the other side is gone.
    pub after_move: Option<MoveStood>,
    /// Where it is restored, such as `https://studio.example`. The copy may be of another address.
    pub origin: String,
}

fn place_fits(restoring: &Restoring, moment: &RestoreMoment) -> bool {
    let is_after_move = match &restoring.after_move {
        Some(expected) if *expected == moment.stood => true,
        Some(_) => return false,
        None => false,
    };
    match &moment.place {
        RestorePlace::Allowed => true,
        RestorePlace::OtherSide { .. } => is_after_move,
        RestorePlace::Moving => false,
    }
}

/// The weekly trial has the only empty database.
fn is_busy(fault: &ServiceFault) -> bool {
    fault.service == Service::TrialRestore && fault.kind == FaultKind::RateLimited
}

/// Restores one. With `needs_fresh`, today's data must be in a backup too.
pub async fn restore(
    (tools, replacer): (Tools<'_>, &dyn Replacer),
    (root, clock): (&RootKey, &dyn Clock),
    id: &Id<Backup>,
    restoring: Restoring,
) -> Result<RestoreAnswer, RestoreFault> {
    let knows = tools.copier.knows_steps();
    let moment = moving_old::restore_moment(tools.store)?;
    if !place_fits(&restoring, &moment) {
        return Ok(refused(RestoreRefusal::Moving));
    }
    let needs_fresh = restoring.needs_fresh;
    let names = tools.archive.names(&place(id)).await?;
    if names.is_empty() {
        return Ok(refused(RestoreRefusal::NotThere));
    }
    let manifest = match manifest_of(tools.archive, root, id, knows).await? {
        Ok(manifest) => manifest,
        Err(state) => return Ok(refused(as_refusal(state))),
    };
    if needs_fresh && !is_backed_up(tools, clock.now())? {
        return Ok(refused(RestoreRefusal::NoFreshBackup));
    }
    if needs_fresh && look(tools.store, |repos| repos.backups().is_too_early(id))? {
        return Ok(refused(RestoreRefusal::NewestFirst));
    }
    // An upgrade cannot go on while something is left of an earlier one.
    clear(replacer, tools.breath).await?;
    let shape = match restores(tools, root, &manifest).await {
        Ok(Some(shape)) => shape,
        Ok(None) => return Ok(refused(RestoreRefusal::Different)),
        Err(fault) if is_busy(&fault) => return Ok(refused(RestoreRefusal::Running)),
        Err(fault) => return Err(fault.into()),
    };
    let erased =
        crate::erasing::notes::read((tools.archive, root), &BTreeSet::new(), clock.now()).await?;
    let how = How::AfterAccident(moment.stood);
    let went = replace(
        (tools.archive, tools.breath),
        replacer,
        (root, &manifest, &shape),
        (&|| clock.now(), how, &erased),
    )
    .await?;
    let done = match went {
        Ok(done) => done,
        Err(ReplaceFault::Moving) => return Ok(refused(RestoreRefusal::Moving)),
        Err(ReplaceFault::Db(fault)) => return Err(RestoreFault::Db(fault)),
    };
    tools.store.change(&mut |repos| {
        crate::imports::erased::forget_staged(repos, root)?;
        repos.company().set_address(&restoring.origin)?;
        Ok(Ending::Keep)
    })?;
    Ok(RestoreAnswer::Restored {
        memberships_held: done.memberships_held,
        knows_today: done.knows_today,
    })
}

fn as_refusal(state: KeptState) -> RestoreRefusal {
    match state {
        KeptState::NotFinished => RestoreRefusal::NotFinished,
        KeptState::NeedsNewerRelease => RestoreRefusal::NeedsNewerRelease,
        KeptState::NotOpen | KeptState::Restore => RestoreRefusal::NotOpen,
    }
}
