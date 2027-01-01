//! Backups: one each night, and one of them restored each week in an empty database, because a
//! backup that was never restored is only a hope.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::upkeep::{
    BackupComparison, BackupInfo, BackupState, Backups, MakeBackup, TableThenAndNow, TrialState,
    TryBackup,
};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::backup::{
    BrokenBackup, Line, MANIFEST, Manifest, Packer, Seal, Stopped, TableSum, Tally, Unpacker,
    part_name, too_old,
};
use openmind_core::id::{Backup, Id};
use openmind_core::keys::RootKey;
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::backups::{Archive, Copier, TrialRestore};
use openmind_ports::database::DbFault;
use openmind_ports::repos::backups::BackupRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use openmind_ports::service::ServiceFault;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::jobs::wait;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
/// The parts stand in memory, of which the platform gives 128 MB. More than this fails where a
/// person can see it.
pub(crate) const MOST_SEALED: usize = 64 << 20;
const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);

/// What the job works with.
#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub store: &'a dyn Store,
    pub copier: &'a dyn Copier,
    pub archive: &'a dyn Archive,
    pub trial: &'a dyn TrialRestore,
}

impl fmt::Debug for Tools<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tools(..)")
    }
}

/// Why no backup was made or tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stuck {
    Db(DbFault),
    Service(ServiceFault),
    /// What came back is not what was sent.
    Broken,
}

impl From<DbFault> for Stuck {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<ServiceFault> for Stuck {
    fn from(fault: ServiceFault) -> Self {
        Self::Service(fault)
    }
}

impl From<BrokenBackup> for Stuck {
    fn from(_: BrokenBackup) -> Self {
        Self::Broken
    }
}

impl From<Stopped<DbFault>> for Stuck {
    fn from(stopped: Stopped<DbFault>) -> Self {
        match stopped {
            Stopped::Broken => Self::Broken,
            Stopped::By(fault) => Self::Db(fault),
        }
    }
}

impl openmind_core::telemetry::Plain for Stuck {
    fn words(&self) -> String {
        match self {
            Self::Service(fault) => fault.words(),
            Self::Db(_) | Self::Broken => self.to_string(),
        }
    }
}

impl fmt::Display for Stuck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(fault) => fault.fmt(f),
            Self::Service(fault) => fault.fmt(f),
            Self::Broken => f.write_str("the backup does not read back"),
        }
    }
}

/// Where all of one backup is kept.
pub(crate) fn place(id: &Id<Backup>) -> String {
    format!("backups/{id}/")
}

pub(crate) fn look<T: Default>(
    store: &dyn Store,
    read: impl Fn(&dyn Repos) -> Result<T, DbFault>,
) -> Result<T, DbFault> {
    let mut found = T::default();
    store.look(&mut |repos| {
        found = read(repos)?;
        Ok(())
    })?;
    Ok(found)
}

fn note(
    store: &dyn Store,
    ask: &Ask<'_>,
    write: impl Fn(&dyn Repos) -> Result<(), DbFault>,
) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        write(repos)?;
        let event = DomainEvent::BackupsChanged;
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Ending::Keep)
    })
}

/// Makes or tries a backup if it is time. Answers when to come back.
pub async fn run_due(tools: Tools<'_>, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let due = look(tools.store, |repos| {
        repos.jobs().due(&JobName::BACKUPS, ask.now)
    })?;
    for job in due {
        // A copy too large for the platform is stopped without a word. So its fault is written down
        // before, and it waits longer after each.
        let pause = after(ask.now, wait(job.faults_in_a_row));
        tools.store.change(&mut |repos| {
            repos.jobs().begin(job.name, pause)?;
            Ok(Ending::Keep)
        })?;
        let went = match job.name {
            JobName::NoteErased => crate::erasing::notes::keep(tools, ask).await,
            JobName::BackUp => back_up(tools, ask).await,
            JobName::TryBackup => {
                if job.faults_in_a_row > 0 {
                    // If the last trial was cut short, it might be again. So the newest is next.
                    forget_asked(tools)?;
                }
                try_one(tools, ask).await
            }
            JobName::MakeSessions
            | JobName::FinishSessions
            | JobName::MoveWaitlists
            | JobName::SettleVisits
            | JobName::KeepStandingTimes
            | JobName::PayStandingTimes
            | JobName::EndPasses
            | JobName::ForgetArrivals
            | JobName::RewardFriends
            | JobName::WriteToClients
            | JobName::MoveShares
            | JobName::SeekSubstitutes
            | JobName::ForgetAnswers
            | JobName::PlanReminders
            | JobName::PlanNumbers
            | JobName::PlanBoardEmails
            | JobName::ReadBalances
            | JobName::CheckBooks
            | JobName::BringOver
            | JobName::ChangeFlags
            | JobName::WatchForSites
            | JobName::WatchFlagTests
            | JobName::BillMemberships
            | JobName::EarnMemberships
            | JobName::CompareApps => continue,
        };
        note(tools.store, ask, |repos| match &went {
            Ok(next) => repos.jobs().went_well(job.name, ask.now, *next),
            Err(stuck) => repos.jobs().failed(job.name, stuck, pause),
        })?;
    }
    let latest = after(ask.now, HOUR);
    let next = look(tools.store, |repos| repos.jobs().next(&JobName::BACKUPS))?;
    Ok(next.map_or(latest, |next| next.min(latest)))
}

async fn back_up(tools: Tools<'_>, ask: &Ask<'_>) -> Result<Timestamp, Stuck> {
    let zone = look(tools.store, |repos| {
        let company = repos.company().get()?;
        company.map(|_| repos.company().time_zone()).transpose()
    })?;
    let Some(zone) = zone else {
        // There is nothing to keep yet.
        return Ok(after(ask.now, HOUR));
    };
    // Also shows that the bucket is there, before the studio waits for a copy.
    clear_unfinished(tools).await?;
    crate::erasing::notes::put_back(tools, ask).await?;
    let_go(tools, ask, &zone).await?;
    let id: Id<Backup> = ask.new_id()?;
    let version = tools.copier.schema_version()?;
    note(tools.store, ask, |repos| {
        repos.backups().start(&id, version, ask.now)
    })?;
    if let Err(stuck) = keep_copy(tools, ask, &id).await {
        note(tools.store, ask, |repos| {
            repos.backups().set_state(&id, BackupState::Failed)
        })?;
        return Err(stuck);
    }
    clear_moved_with(tools).await?;
    let night = zone.next_night(ask.now);
    Ok(night.unwrap_or_else(|| after(ask.now, HOUR)))
}

pub(crate) fn all(tools: Tools<'_>) -> Result<Vec<BackupRow>, DbFault> {
    look(tools.store, |repos| repos.backups().backups())
}

/// Removes what a try left behind that failed or was cut short.
async fn clear_unfinished(tools: Tools<'_>) -> Result<(), Stuck> {
    tools.archive.get("ready").await?;
    for row in all(tools)? {
        if matches!(row.state, BackupState::Copying | BackupState::Failed) {
            remove(tools, &row.id).await?;
        }
    }
    Ok(())
}

async fn remove(tools: Tools<'_>, id: &Id<Backup>) -> Result<(), Stuck> {
    tools.archive.remove_all(&place(id)).await?;
    tools.store.change(&mut |repos| {
        repos.backups().set_state(id, BackupState::Expired)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// Copies, reads back what arrived, and only then calls it a backup.
async fn keep_copy(tools: Tools<'_>, ask: &Ask<'_>, id: &Id<Backup>) -> Result<(), Stuck> {
    let seal = Seal {
        root: &ask.secrets.root,
        backup: id,
    };
    let (parts, counts) = pack(tools, ask, seal)?;
    let sizes = parts.iter().map(Vec::len).sum::<usize>();
    let mut number = 0;
    for part in parts {
        let name = place(id) + &part_name(number);
        tools.archive.put(&name, part).await?;
        number = number.saturating_add(1);
    }
    let manifest = Manifest {
        backup_id: id.clone(),
        schema_version: tools.copier.schema_version()?,
        parts: number,
        tables: read_back(tools.archive, seal, number).await?,
    };
    let arrived = manifest.tables.iter().map(|sum| (&*sum.table, sum.rows));
    if !arrived.eq(counts.iter().map(|(table, rows)| (table.as_str(), *rows))) {
        return Err(Stuck::Broken);
    }
    let text = serde_json::to_vec(&manifest).map_err(|_| Stuck::Broken)?;
    let sealed = seal.close(MANIFEST, &text, ask.random())?;
    tools.archive.put(&(place(id) + MANIFEST), sealed).await?;
    if !has_manifest(tools.archive, seal, &manifest).await? {
        return Err(Stuck::Broken);
    }
    let size = u64::try_from(sizes).map_err(|_| Stuck::Broken)?;
    tools.store.change(&mut |repos| {
        repos.backups().checked(&manifest, size)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// The sealed parts, and how many rows each table had.
type Packed = (Vec<Vec<u8>>, Vec<(String, u64)>);

/// The studio waits while this runs. So nothing in it waits for anyone else.
fn pack(tools: Tools<'_>, ask: &Ask<'_>, seal: Seal<'_>) -> Result<Packed, Stuck> {
    let nonce = || ask.random();
    let mut packer = Packer::new(seal, &nonce);
    let mut counts: Vec<(String, u64)> = Vec::new();
    tools.copier.copy_out(&mut |line| {
        match (line, counts.last_mut()) {
            (Line::Table(name), _) => counts.push((name.to_owned(), 0)),
            (Line::Row(_), Some((_, rows))) => *rows = rows.saturating_add(1),
            (Line::Row(_), None) => {}
        }
        packer.add(line).map_err(|_| DbFault::TooLarge)?;
        if packer.sealed_bytes() > MOST_SEALED {
            return Err(DbFault::TooLarge);
        }
        Ok(())
    })?;
    // Counted in another way, so a row that the copy left out is noticed.
    let there = look(tools.store, |repos| repos.backups().rows_now())?;
    if !counts.iter().all(|table| there.contains(table)) {
        return Err(Stuck::Broken);
    }
    Ok((packer.finish()?, counts))
}

/// Whether the archive has it too. Without it, nobody could open the backup elsewhere.
async fn has_manifest(
    archive: &dyn Archive,
    seal: Seal<'_>,
    manifest: &Manifest,
) -> Result<bool, ServiceFault> {
    let sealed = archive.get(&(place(seal.backup) + MANIFEST)).await?;
    let text = sealed.and_then(|sealed| seal.open(MANIFEST, &sealed).ok());
    let kept = text.and_then(|text| serde_json::from_slice::<Manifest>(&text).ok());
    Ok(kept.as_ref() == Some(manifest))
}

/// Opens part after part as they are in the archive, and sums what is in them.
async fn read_back(
    archive: &dyn Archive,
    seal: Seal<'_>,
    parts: u32,
) -> Result<Vec<TableSum>, Stuck> {
    let mut tally = Tally::default();
    let mut unpacker = Unpacker::default();
    let mut each = |line: Line<'_>| {
        tally.add(line);
        Ok::<_, DbFault>(())
    };
    for number in 0..parts {
        let name = part_name(number);
        let part = archive.get(&(place(seal.backup) + &name)).await?;
        let part = seal.open(&name, &part.ok_or(Stuck::Broken)?)?;
        unpacker.add(&part, &mut each)?;
    }
    unpacker.finish(&mut each)?;
    Ok(tally.finish())
}

/// Every part of a backup, opened. For a restore, which waits for nothing once it began.
pub async fn fetch(
    archive: &dyn Archive,
    seal: Seal<'_>,
    parts: u32,
) -> Result<Vec<Vec<u8>>, ServiceFault> {
    let mut opened = Vec::new();
    for number in 0..parts {
        let name = part_name(number);
        let part = archive.get(&(place(seal.backup) + &name)).await?;
        // A part that is missing or broken is left out, and then the whole does not unpack.
        opened.extend(part.and_then(|part| seal.open(&name, &part).ok()));
    }
    Ok(opened)
}

/// Removes what is older than we keep.
async fn let_go(tools: Tools<'_>, ask: &Ask<'_>, zone: &Zone) -> Result<(), Stuck> {
    let rows = all(tools)?;
    let good: Vec<_> = rows
        .iter()
        .filter(|row| row.state == BackupState::Checked)
        .map(|row| (row.id.clone(), zone.day(row.started_at)))
        .collect();
    for id in too_old(&good, zone.day(ask.now)) {
        remove(tools, &id).await?;
    }
    clear_moved_with(tools).await
}

/// The backup an instance was moved with goes after the first own one that was checked.
async fn clear_moved_with(tools: Tools<'_>) -> Result<(), Stuck> {
    let rows = all(tools)?;
    let moved_at = look(tools.store, |repos| {
        Ok(repos
            .moves()
            .came_from()?
            .into_iter()
            .map(|one| one.at)
            .max())
    })?;
    let Some(moved_at) = moved_at else {
        return Ok(());
    };
    let has_own = rows
        .iter()
        .any(|row| row.state == BackupState::Checked && row.started_at >= moved_at);
    if !has_own {
        return Ok(());
    }
    let old: Vec<_> = rows
        .iter()
        .filter(|row| row.state == BackupState::Checked && row.started_at < moved_at)
        .map(|row| row.id.clone())
        .collect();
    for id in old {
        remove(tools, &id).await?;
    }
    Ok(())
}

/// The one someone asked for, or else the newest.
fn to_try(rows: Vec<BackupRow>, knows: u32) -> Option<Manifest> {
    let mut good: Vec<_> = rows
        .into_iter()
        .filter(|row| row.state == BackupState::Checked && can_try(row, knows))
        .collect();
    let asked = good.iter().position(is_asked);
    let chosen = good.drain(..).nth(asked.unwrap_or(0))?;
    chosen.manifest
}

/// A backup whose shape this release can still make.
fn can_try(row: &BackupRow, knows: u32) -> bool {
    row.manifest
        .as_ref()
        .is_some_and(|manifest| manifest.schema_version <= knows)
}

/// Whether all of it comes back. A fault only means that nobody could tell.
pub(crate) async fn restores(
    tools: Tools<'_>,
    root: &RootKey,
    manifest: &Manifest,
) -> Result<bool, ServiceFault> {
    let seal = Seal {
        root,
        backup: &manifest.backup_id,
    };
    if !has_manifest(tools.archive, seal, manifest).await? {
        return Ok(false);
    }
    let restored = tools.trial.run(manifest).await?;
    Ok(restored.as_ref() == Some(&manifest.tables))
}

fn is_asked(row: &BackupRow) -> bool {
    row.state == BackupState::Checked && row.trial == Some(TrialState::Asked)
}

fn forget_asked(tools: Tools<'_>) -> Result<(), DbFault> {
    let asked: Vec<_> = all(tools)?.into_iter().filter(is_asked).collect();
    tools.store.change(&mut |repos| {
        for row in &asked {
            repos.backups().set_trial(&row.id, None, None)?;
        }
        Ok(Ending::Keep)
    })
}

async fn try_one(tools: Tools<'_>, ask: &Ask<'_>) -> Result<Timestamp, Stuck> {
    let knows = tools.copier.knows_steps();
    let Some(manifest) = to_try(all(tools)?, knows) else {
        return Ok(after(ask.now, HOUR));
    };
    let id = &manifest.backup_id;
    let trial = match restores(tools, &ask.secrets.root, &manifest).await {
        Ok(true) => TrialState::Equal,
        Ok(false) => TrialState::Different,
        Err(fault) => {
            // The next try takes the newest, so this one does not hold up all others.
            note(tools.store, ask, |repos| {
                repos.backups().set_trial(id, None, None)
            })?;
            return Err(fault.into());
        }
    };
    note(tools.store, ask, |repos| {
        repos.backups().set_trial(id, Some(trial), Some(ask.now))
    })?;
    let is_more = all(tools)?
        .iter()
        .any(|row| is_asked(row) && can_try(row, knows));
    Ok(if is_more {
        ask.now
    } else {
        after(ask.now, WEEK)
    })
}

fn need() -> Need {
    Need::Strong(Box::new(Need::Can(Permission::UpkeepAct, Scope::Company)))
}

/// A backup that can still be restored.
fn good_one(id: &Id<Backup>, repos: &dyn Repos) -> Result<Manifest, Stop> {
    let rows = repos.backups().backups()?.into_iter();
    let mut good = rows.filter(|row| row.state == BackupState::Checked && row.id == *id);
    let manifest = good.next().and_then(|row| row.manifest);
    Ok(manifest.ok_or(ProblemCode::NotFound)?)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListBackups {}

impl Query for ListBackups {
    type Answer = Backups;
    const FACTS: Facts = Facts {
        name: "list_backups",
        path: "/api/v1/upkeep/backups",
        title: "The backups",
        description: "The copies of the company's data, and whether a restore of them was tried.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::UpkeepAct, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Backups, Stop> {
        let rows = repos.backups().backups()?.into_iter();
        let shown = rows.filter(|row| row.state != BackupState::Expired);
        let items = shown.map(|row| BackupInfo {
            backup_id: row.id,
            state: row.state,
            made_at: row.started_at,
            size_bytes: row.size_bytes,
            trial: row.trial,
            tried_at: row.tried_at,
        });
        Ok(Backups {
            items: items.collect(),
            is_failing: repos.jobs().is_failing(JobName::BackUp)?
                || repos.jobs().is_failing(JobName::TryBackup)?,
        })
    }
}

/// What a restore of this backup would bring back.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareBackup {
    pub backup_id: Id<Backup>,
}

impl Query for CompareBackup {
    type Answer = BackupComparison;
    const FACTS: Facts = Facts {
        name: "compare_backup",
        path: "/api/v1/upkeep/backups/compare",
        title: "A backup beside today",
        description: "How much a backup holds of each thing, and how much there is now.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            backup_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::UpkeepAct, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<BackupComparison, Stop> {
        let then = good_one(&self.backup_id, repos)?.tables;
        let now = repos.backups().rows_now()?;
        let rows_now = |table: &str| {
            let found = now.iter().find(|(name, _)| name == table);
            found.map_or(0, |(_, rows)| *rows)
        };
        let tables = then.into_iter().map(|sum| TableThenAndNow {
            rows_now: rows_now(&sum.table),
            rows_then: sum.rows,
            table: sum.table,
        });
        Ok(BackupComparison {
            tables: tables.collect(),
        })
    }
}

impl Command for MakeBackup {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "make_backup",
        path: "/api/v1/upkeep/backups/make",
        title: "Make a backup now",
        description: "Copies all of the company's data now, and not only tonight.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        need()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        repos.jobs().hurry(JobName::BackUp, ask.now)?;
        Ok(Done {})
    }
}

impl Command for TryBackup {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "try_backup",
        path: "/api/v1/upkeep/backups/try",
        title: "Try a backup",
        description: "Restores a backup in an empty database of its own, to see that it works. The company's own data stays as it is.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            backup_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        need()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let id = good_one(&self.backup_id, repos)?.backup_id;
        repos
            .backups()
            .set_trial(&id, Some(TrialState::Asked), None)?;
        repos.jobs().hurry(JobName::TryBackup, ask.now)?;
        let event = DomainEvent::BackupsChanged;
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
