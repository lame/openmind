//! Backups: one each night, and one of them restored each week in an empty database, because a
//! backup that was never restored is only a hope.

use std::fmt;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::upkeep::{
    BackupComparison, BackupInfo, BackupState, Backups, MakeBackup, TableThenAndNow, TrialState,
    TryBackup,
};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::backup::{
    BITE, BrokenBackup, FORM, Line, MANIFEST, Manifest, Packer, Seal, Stopped, Tally, Unpacker,
    part_name, too_old,
};
use openmind_core::id::{Backup, Id};
use openmind_core::keys::{NONCE_BYTES, RootKey};
use openmind_core::ledger::Place;
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::backups::{
    Archive, Breath, Copier, Each, Erased, Feed, How, ReplaceFault, Replaced, Replacer, Shape,
    TrialRestore,
};
use openmind_ports::database::DbFault;
use openmind_ports::repos::backups::BackupRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use openmind_ports::service::ServiceFault;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::jobs::wait;
use crate::rebuild::BETWEEN;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
const WEEK: SignedDuration = SignedDuration::from_hours(7 * 24);

/// What the job works with.
#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub store: &'a dyn Store,
    pub copier: &'a dyn Copier,
    pub archive: &'a dyn Archive,
    pub trial: &'a dyn TrialRestore,
    pub breath: &'a dyn Breath,
}

impl fmt::Debug for Tools<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tools(..)")
    }
}

/// Why no backup was made or tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stuck {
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
pub fn place(id: &Id<Backup>) -> String {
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
            | JobName::TendReports
            | JobName::BringOver
            | JobName::ChangeFlags
            | JobName::WatchForSites
            | JobName::WatchFlagTests
            | JobName::WatchHealth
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

async fn keep_copy(tools: Tools<'_>, ask: &Ask<'_>, id: &Id<Backup>) -> Result<(), Stuck> {
    let seal = Seal {
        root: &ask.secrets.root,
        backup: id,
    };
    let folder = Folder {
        archive: tools.archive,
        name: &place(id),
    };
    let with = (tools.copier, tools.breath);
    let company = company_of(tools.store)?;
    let name = |manifest: &mut Manifest| manifest.company.clone_from(&company);
    let (manifest, bytes) = write_copy(with, folder, seal, &|| ask.random(), name).await?;
    tools.store.change(&mut |repos| {
        repos.backups().checked(&manifest, bytes)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// `None` before the set-up.
pub(crate) fn company_of(store: &dyn Store) -> Result<Option<String>, DbFault> {
    let mut company = None;
    store.look(&mut |repos| {
        let repo = repos.company();
        company = repo.get()?.map(|_| repo.id()).transpose()?;
        Ok(())
    })?;
    Ok(company)
}

/// Where the parts of a copy are.
#[async_trait(?Send)]
pub trait Parts {
    async fn part(&self, seal: Seal<'_>, name: &str) -> Result<Option<Vec<u8>>, ServiceFault>;
}

/// A folder in our own bucket. Its name ends with `/`.
#[derive(Clone, Copy)]
pub struct Folder<'a> {
    pub archive: &'a dyn Archive,
    pub name: &'a str,
}

impl fmt::Debug for Folder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Folder({})", self.name)
    }
}

#[async_trait(?Send)]
impl Parts for Folder<'_> {
    async fn part(&self, _seal: Seal<'_>, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.archive.get(&format!("{}{name}", self.name)).await
    }
}

/// The backups in our own bucket, each in its folder.
#[derive(Clone, Copy)]
pub struct OwnBackups<'a>(pub &'a dyn Archive);

impl fmt::Debug for OwnBackups<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OwnBackups(..)")
    }
}

#[async_trait(?Send)]
impl Parts for OwnBackups<'_> {
    async fn part(&self, seal: Seal<'_>, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.0.get(&(place(seal.backup) + name)).await
    }
}

/// Copies a database, reads back what arrived, and only then writes the manifest, which makes it a
/// whole copy. Answers how many bytes it has.
pub(crate) async fn write_copy(
    (copier, breath): (&dyn Copier, &dyn Breath),
    folder: Folder<'_>,
    seal: Seal<'_>,
    nonce: &dyn Fn() -> [u8; NONCE_BYTES],
    change: impl Fn(&mut Manifest),
) -> Result<(Manifest, u64), Stuck> {
    let schema_version = copier.schema_version()?;
    let sent = send_copy((copier, breath), folder, seal, nonce).await?;
    let mut manifest = Manifest {
        form: FORM,
        backup_id: seal.backup.clone(),
        schema_version,
        parts: sent.parts,
        tables: sent.tally.finish()?,
        until: sent.until,
        is_rebuilt: false,
        company: None,
    };
    change(&mut manifest);
    let arrived = bring((&folder, breath), seal, sent.parts, &mut |feed| {
        feed(&mut |_| Ok(()))
    })
    .await?;
    if arrived.tally.finish()? != manifest.tables {
        return Err(Stuck::Broken);
    }
    let text = serde_json::to_vec(&manifest).map_err(|_| Stuck::Broken)?;
    let sealed = seal.close(MANIFEST, &text, nonce())?;
    let name = format!("{}{MANIFEST}", folder.name);
    folder.archive.put(&name, sealed).await?;
    if !has_manifest(&folder, seal, &manifest).await? {
        return Err(Stuck::Broken);
    }
    Ok((manifest, sent.bytes))
}

/// What went to the archive.
struct SentCopy {
    parts: u32,
    bytes: u64,
    tally: Tally,
    until: Option<Place>,
}

impl SentCopy {
    async fn send(&mut self, folder: Folder<'_>, parts: Vec<Vec<u8>>) -> Result<(), Stuck> {
        for part in parts {
            let bytes = u64::try_from(part.len()).map_err(|_| Stuck::Broken)?;
            let name = format!("{}{}", folder.name, part_name(self.parts));
            folder.archive.put(&name, part).await?;
            self.bytes = self.bytes.saturating_add(bytes);
            self.parts = self.parts.checked_add(1).ok_or(Stuck::Broken)?;
        }
        Ok(())
    }
}

/// Reads a little, sends it, and lets the studio go on in between. So no more than a part or two
/// stand in memory, however large the database is.
async fn send_copy(
    (copier, breath): (&dyn Copier, &dyn Breath),
    folder: Folder<'_>,
    seal: Seal<'_>,
    nonce: &dyn Fn() -> [u8; NONCE_BYTES],
) -> Result<SentCopy, Stuck> {
    let mut packer = Packer::new(seal, nonce);
    let mut sent = SentCopy {
        parts: 0,
        bytes: 0,
        tally: Tally::default(),
        until: None,
    };
    let mut copying = copier.begin_copy()?;
    loop {
        let is_more = copying.go_on(&mut |line| add(&mut packer, &mut sent.tally, line))?;
        sent.send(folder, packer.sealed()).await?;
        if !is_more {
            break;
        }
        breath.take().await;
    }
    let until = copying.finish(&mut |line| add(&mut packer, &mut sent.tally, line))?;
    sent.until = Some(until);
    sent.send(folder, packer.finish()?).await?;
    Ok(sent)
}

fn add(packer: &mut Packer<'_>, tally: &mut Tally, line: Line<'_>) -> Result<(), DbFault> {
    let added = tally.add(line).and_then(|()| packer.add(line));
    added.map_err(|_| DbFault::TooLarge)
}

/// Whether the archive has it too. Without it, nobody could open the backup elsewhere.
async fn has_manifest(
    from: &dyn Parts,
    seal: Seal<'_>,
    manifest: &Manifest,
) -> Result<bool, ServiceFault> {
    let sealed = from.part(seal, MANIFEST).await?;
    let text = sealed.and_then(|sealed| seal.open(MANIFEST, &sealed).ok());
    let kept = text.and_then(|text| serde_json::from_slice::<Manifest>(&text).ok());
    Ok(kept.as_ref() == Some(manifest))
}

/// Takes some lines of a backup. They come from what it is given.
pub type Take<'a> = &'a mut dyn FnMut(Feed<'_>) -> Result<(), DbFault>;

/// What came of a backup.
#[derive(Debug, Default)]
pub struct Brought {
    pub tally: Tally,
    /// Of its sealed parts.
    pub bytes: u64,
}

/// Opens a backup part after part and hands its lines on, a few at a time.
pub async fn bring(
    (from, breath): (&dyn Parts, &dyn Breath),
    seal: Seal<'_>,
    parts: u32,
    take: Take<'_>,
) -> Result<Brought, Stuck> {
    let Brought {
        mut tally,
        mut bytes,
    } = Brought::default();
    let mut unpacker = Unpacker::default();
    for number in 0..parts {
        let name = part_name(number);
        let part = from.part(seal, &name).await?;
        let part = part.ok_or(Stuck::Broken)?;
        bytes = bytes.saturating_add(u64::try_from(part.len()).unwrap_or(u64::MAX));
        let part = seal.open(&name, &part)?;
        for bite in part.chunks(BITE) {
            take(&mut |each| {
                let added = unpacker.add(bite, &mut |line| summed(&mut tally, line, each));
                added.map_err(plain)
            })?;
            breath.take().await;
        }
    }
    let mut unpacker = Some(unpacker);
    take(&mut |each| {
        let Some(unpacker) = unpacker.take() else {
            return Ok(());
        };
        let ended = unpacker.finish(&mut |line| summed(&mut tally, line, each));
        ended.map_err(plain)
    })?;
    Ok(Brought { tally, bytes })
}

fn summed(tally: &mut Tally, line: Line<'_>, each: Each<'_>) -> Result<(), DbFault> {
    tally.add(line).map_err(|_| BROKEN)?;
    each(line)
}

const BROKEN: DbFault = DbFault::Corrupt { column: "backup" };

fn plain(stopped: Stopped<DbFault>) -> DbFault {
    match stopped {
        Stopped::Broken => BROKEN,
        Stopped::By(fault) => fault,
    }
}

/// Puts a backup in the place of what is there now. It is gathered and built beside that first, while
/// the studio goes on, and then takes the place in one go. What was there before is still to be
/// thrown away then, by whoever calls [`clear`] next.
pub(crate) async fn replace(
    (archive, breath): (&dyn Archive, &dyn Breath),
    replacer: &dyn Replacer,
    (root, manifest, shape): (&RootKey, &Manifest, &Shape),
    (now, how, erased): (&dyn Fn() -> Timestamp, How, Erased<'_>),
) -> Result<Result<Replaced, ReplaceFault>, Stuck> {
    let seal = Seal {
        root,
        backup: &manifest.backup_id,
    };
    clear(replacer, breath).await?;
    let gathered = async {
        let bytes = {
            let mut staging = replacer.begin_staging()?;
            let brought = bring(
                (&OwnBackups(archive), breath),
                seal,
                manifest.parts,
                &mut |feed| staging.take(feed),
            )
            .await?;
            if brought.tally.finish()? != manifest.tables {
                return Err(Stuck::Broken);
            }
            brought.bytes
        };
        let mut building = replacer.begin_building(shape)?;
        while building.go_on()? {
            breath.take().await;
        }
        Ok(bytes)
    };
    let done = match gathered.await {
        // Gathering took a while, and what became due meanwhile may have been done too.
        Ok(bytes) => Ok(replacer.replace((manifest, bytes, shape), now(), (how, erased))),
        Err(stuck) => Err(stuck),
    };
    if !matches!(done, Ok(Ok(_))) {
        clear(replacer, breath).await?;
    }
    done
}

/// Throws away what a restore put away, or left when it was stopped.
pub async fn clear(replacer: &dyn Replacer, breath: &dyn Breath) -> Result<(), DbFault> {
    while replacer.clear_one()? {
        breath.take().await;
    }
    Ok(())
}

/// A note for each backup that was made from the ledger, with the time.
pub(crate) const REBUILT: &str = "rebuilt/";
const KEEPS_REBUILT: SignedDuration = SignedDuration::from_hours(24);

/// Removes what is older than we keep.
async fn let_go(tools: Tools<'_>, ask: &Ask<'_>, zone: &Zone) -> Result<(), Stuck> {
    let rows = all(tools)?;
    let good: Vec<_> = rows
        .iter()
        .filter(|row| row.is_of_its_day())
        .map(|row| (row.id.clone(), zone.day(row.started_at)))
        .collect();
    for id in too_old(&good, zone.day(ask.now)) {
        remove(tools, &id).await?;
    }
    let_go_rebuilt(tools, ask.now).await?;
    clear_moved_with(tools).await
}

/// One that shows an earlier moment was made for a person who wanted it then. It goes after a day,
/// also if it was never finished, and no row tells of it.
async fn let_go_rebuilt(tools: Tools<'_>, now: Timestamp) -> Result<(), Stuck> {
    for note in tools.archive.names(REBUILT).await? {
        let made_at = tools.archive.get(&note).await?.unwrap_or_default();
        let made_at = std::str::from_utf8(&made_at).ok();
        let made_at = made_at.and_then(|at| Timestamp::from_millisecond(at.parse().ok()?).ok());
        if made_at.is_some_and(|at| now < after(at, KEEPS_REBUILT)) {
            continue;
        }
        match note.strip_prefix(REBUILT).and_then(|id| id.parse().ok()) {
            Some(id) => remove(tools, &id).await?,
            None => tools.archive.remove_all(BETWEEN).await?,
        }
        tools.archive.remove(&note).await?;
    }
    Ok(())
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
        .is_some_and(|manifest| manifest.form == FORM && manifest.schema_version <= knows)
}

/// Tries whether all of it comes back, and answers the shape it has then. `None` if it does not. A
/// fault only means that nobody could tell.
pub(crate) async fn restores(
    tools: Tools<'_>,
    root: &RootKey,
    manifest: &Manifest,
) -> Result<Option<Shape>, ServiceFault> {
    let seal = Seal {
        root,
        backup: &manifest.backup_id,
    };
    if !has_manifest(&OwnBackups(tools.archive), seal, manifest).await? {
        return Ok(None);
    }
    let restored = tools.trial.run(manifest).await?;
    let all = restored.filter(|found| found.is_all_of(manifest));
    Ok(all.map(|found| found.shape))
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
        Ok(Some(_)) => TrialState::Equal,
        Ok(None) => TrialState::Different,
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
