//! Brings a database back from the ledger at the other company, as it was at a moment
//! (`docs/design/31-ledger.md`). It is put together in an empty database, and becomes a backup that
//! can be restored like any other. The weekly proof goes the same way, and compares.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_contract::upkeep::{RebuildAnswer, RebuildRefusal};
use openmind_core::backup::{Contents, Line, Manifest, Seal};
use openmind_core::id::{Backup, Generation, Id, Kind as _, id_text};
use openmind_core::keys::{NONCE_BYTES, RootKey};
use openmind_core::ledger::chain::Until;
use openmind_core::ledger::{NOTES, Said, changes_folder, copy_folder, file_name};
use openmind_ports::ambient::Entropy;
use openmind_ports::backups::{Archive, Bench, Breath, Staging, StepName, Workshop};
use openmind_ports::database::DbFault;
use openmind_ports::ledger::{Ledger, Writing};
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::ServiceFault;
use serde::{Deserialize, Serialize};

use crate::backups::{Folder, Parts, REBUILT, Stuck, bring, place, write_copy};
use crate::erasing::notes::is_note;
use crate::ledger::all_names;

mod reading;
use reading::{Changes, Next, all_in, generations};
pub(crate) use reading::{FullCopy, copies_by, has_later_file, is_ours, when};

/// Where a state is kept for a moment while the steps of a release are done again.
pub(crate) const BETWEEN: &str = "rebuilding/";
/// Changes that go in at once.
const AT_ONCE: usize = 500;

/// What a rebuild works with.
#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub ledger: &'a dyn Ledger,
    /// Our own bucket.
    pub archive: &'a dyn Archive,
    pub root: &'a RootKey,
    pub workshop: &'a dyn Workshop,
    pub now: Timestamp,
    pub breath: &'a dyn Breath,
    pub entropy: &'a dyn Entropy,
}

impl fmt::Debug for Tools<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tools(..)")
    }
}

impl Tools<'_> {
    fn random<const N: usize>(&self) -> [u8; N] {
        let mut random = [0; N];
        self.entropy.fill(&mut random);
        random
    }
}

/// Why it did not come to an end.
#[derive(Debug)]
enum Stop {
    Stuck(Stuck),
    Torn {
        file: String,
        good_until: Option<Timestamp>,
    },
    /// The full copy itself is not whole.
    BadCopy,
    CopyIsLater,
    NeedsNewerRelease,
}

impl From<ServiceFault> for Stop {
    fn from(fault: ServiceFault) -> Self {
        Self::Stuck(Stuck::Service(fault))
    }
}

impl From<DbFault> for Stop {
    fn from(fault: DbFault) -> Self {
        Self::Stuck(Stuck::Db(fault))
    }
}

impl From<Stuck> for Stop {
    fn from(stuck: Stuck) -> Self {
        Self::Stuck(stuck)
    }
}

/// A fault of the database that another try would not change.
fn is_final(fault: &DbFault) -> bool {
    match fault {
        DbFault::Unavailable => false,
        DbFault::Constraint(_) | DbFault::Corrupt { .. } | DbFault::TooLarge => true,
    }
}

/// What becomes of the state once it is whole.
enum Then<'a> {
    SumUp,
    /// It becomes a backup, whose id says the moment.
    Keep {
        shows: &'a dyn Fn(Option<i64>) -> Id<Backup>,
    },
}

enum Came {
    Sums(Contents),
    Kept(Box<Manifest>, u64),
}

/// What a whole run answers.
struct Went {
    came: Came,
    has_doubles: bool,
    /// The file that the last change was in.
    place: u64,
    version: u32,
}

/// Fills an empty database from a full copy and the changes after it.
async fn replay(
    tools: Tools<'_>,
    (copy, manifest): (&FullCopy<'_>, &Manifest),
    until: Until,
    then: Then<'_>,
) -> Result<Went, Stop> {
    if manifest.schema_version > tools.workshop.knows() {
        return Err(Stop::NeedsNewerRelease);
    }
    let from = manifest.until.clone().ok_or(Stop::BadCopy)?;
    let began = when(&manifest.backup_id);
    let line = (tools.ledger, tools.root);
    let mut changes = Changes::begin(line, (&copy.generation, began, from), until).await?;
    let mut between: Option<Manifest> = None;
    let mut version = manifest.schema_version;
    let scratch = Folder {
        archive: tools.archive,
        name: BETWEEN,
    };
    loop {
        let bench = tools.workshop.empty().await?;
        let before: (&dyn Parts, &Manifest) = match &between {
            None => (copy, manifest),
            Some(before) => (&scratch, before),
        };
        let is_last = matches!(then, Then::SumUp);
        let with = (&mut changes, version, is_last);
        let steps = match gather(tools, bench.as_ref(), before, with).await? {
            Gathered::Sums(sums) => return Ok(went(&changes, Came::Sums(sums), version)),
            Gathered::Steps(steps) => steps,
        };
        let to = version.checked_add(steps).ok_or(Stop::NeedsNewerRelease)?;
        bench.settle(version, to).await?;
        version = to;
        if let (0, Then::Keep { shows }) = (steps, &then) {
            let id = shows(changes.reached());
            let folder = place(&id);
            let (kept, bytes) = keep(tools, bench.as_ref(), (&id, &folder)).await?;
            return Ok(went(&changes, Came::Kept(Box::new(kept), bytes), version));
        }
        let (kept, _) = keep(tools, bench.as_ref(), (&manifest.backup_id, BETWEEN)).await?;
        between = Some(kept);
    }
}

/// Before the first part, so that it is removed again whatever happens from there on.
async fn note_down(tools: Tools<'_>, what: &str) -> Result<(), ServiceFault> {
    let now = tools.now.as_millisecond().to_string();
    let note = format!("{REBUILT}{what}");
    tools.archive.put(&note, now.into_bytes()).await
}

enum Gathered {
    /// So many steps of a release come next.
    Steps(u32),
    Sums(Contents),
}

/// Gathers a state and the changes up to the next steps of a release. Without any it is the end,
/// and is summed up if nothing else is to become of it.
async fn gather(
    tools: Tools<'_>,
    bench: &dyn Bench,
    before: (&dyn Parts, &Manifest),
    (changes, version, is_last): (&mut Changes<'_>, u32, bool),
) -> Result<Gathered, Stop> {
    let mut staging = bench.begin_staging()?;
    fill(tools, staging.as_mut(), before).await?;
    let steps = put_in(tools, staging.as_mut(), changes, version).await?;
    if steps == 0 && is_last {
        return Ok(Gathered::Sums(sum_up(tools, staging.as_mut()).await?));
    }
    Ok(Gathered::Steps(steps))
}

fn went(changes: &Changes<'_>, came: Came, version: u32) -> Went {
    Went {
        came,
        has_doubles: changes.has_doubles,
        place: changes.place,
        version,
    }
}

/// Gathers a copy.
async fn fill(
    tools: Tools<'_>,
    staging: &mut dyn Staging,
    (from, manifest): (&dyn Parts, &Manifest),
) -> Result<(), Stop> {
    let seal = Seal {
        root: tools.root,
        backup: &manifest.backup_id,
    };
    let brought = bring((from, tools.breath), seal, manifest.parts, &mut |feed| {
        staging.take(feed)
    })
    .await;
    let brought = match brought {
        Ok(brought) => brought,
        Err(Stuck::Broken) => return Err(Stop::BadCopy),
        Err(Stuck::Db(fault)) if is_final(&fault) => return Err(Stop::BadCopy),
        Err(stuck) => return Err(stuck.into()),
    };
    let tables = brought.tally.finish().map_err(|_| Stop::BadCopy)?;
    (tables == manifest.tables)
        .then_some(())
        .ok_or(Stop::BadCopy)
}

/// Does the changes again, up to the end or to the next steps of a release. Answers how many steps
/// run there.
async fn put_in(
    tools: Tools<'_>,
    staging: &mut dyn Staging,
    changes: &mut Changes<'_>,
    version: u32,
) -> Result<u32, Stop> {
    let mut steps = 0_u32;
    loop {
        // An upgrade runs all its steps in one change.
        if steps > 0 && !changes.is_step_next() {
            return Ok(steps);
        }
        match changes.next(AT_ONCE).await? {
            Next::End => return Ok(steps),
            Next::Step { name, sha256 } => {
                let step = StepName {
                    name: &name,
                    sha256: &sha256,
                };
                if !tools.workshop.is_next(version.saturating_add(steps), step) {
                    return Err(Stop::NeedsNewerRelease);
                }
                steps = steps.saturating_add(1);
            }
            Next::Rows(rows) => {
                staging.take(&mut |each| {
                    let rows = rows.iter().filter_map(|said| match said {
                        Said::Row { table, change } => Some(Line::Change { table, change }),
                        Said::Step { .. } | Said::Begin | Said::End(_) => None,
                    });
                    rows.into_iter().try_for_each(&mut *each)
                })?;
                tools.breath.take().await;
            }
        }
    }
}

async fn sum_up(tools: Tools<'_>, staging: &mut dyn Staging) -> Result<Contents, Stop> {
    let mut sums = Contents::default();
    while staging.sum_up(&mut sums)? {
        tools.breath.take().await;
    }
    Ok(sums)
}

async fn keep(
    tools: Tools<'_>,
    bench: &dyn Bench,
    (id, folder): (&Id<Backup>, &str),
) -> Result<(Manifest, u64), Stop> {
    let what = if folder == BETWEEN {
        "between"
    } else {
        id.as_str()
    };
    note_down(tools, what).await?;
    let folder = Folder {
        archive: tools.archive,
        name: folder,
    };
    let seal = Seal {
        root: tools.root,
        backup: id,
    };
    let nonce = || tools.random::<NONCE_BYTES>();
    let mark = |manifest: &mut Manifest| {
        // Its lines were counted in another database.
        manifest.until = None;
        manifest.is_rebuilt = true;
    };
    let with = (bench.copier(), tools.breath);
    Ok(write_copy(with, folder, seal, &nonce, mark).await?)
}

/// What a rebuild made, for the database that is there now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rebuilt {
    pub answer: RebuildAnswer,
    pub manifest: Option<Manifest>,
    pub size_bytes: u64,
}

impl Rebuilt {
    pub fn refused(why: RebuildRefusal) -> Self {
        torn(why, (None, None))
    }
}

fn torn(why: RebuildRefusal, (file, good_until): (Option<String>, Option<Timestamp>)) -> Rebuilt {
    let answer = RebuildAnswer::Refused {
        why,
        file,
        good_until,
    };
    Rebuilt {
        answer,
        manifest: None,
        size_bytes: 0,
    }
}

/// Where states are put together, apart from the studio's own database.
#[async_trait(?Send)]
pub trait RebuildRoom {
    async fn rebuild(&self, moment: Timestamp) -> Result<Rebuilt, ServiceFault>;
    async fn prove(&self, pair: &Pair) -> Result<Proof, ServiceFault>;
}

/// Writes it down in the database that is there, so that it shows with the others and is removed
/// once it is old. A new one knows nobody yet, and finds it in the bucket.
pub fn adopt(store: &dyn Store, rebuilt: &Rebuilt) -> Result<(), DbFault> {
    let Some(manifest) = &rebuilt.manifest else {
        return Ok(());
    };
    if !crate::upkeep::facts(store)?.is_set_up {
        return Ok(());
    }
    let id = &manifest.backup_id;
    store.change(&mut |repos| {
        let backups = repos.backups();
        backups.start(id, manifest.schema_version, when(id))?;
        backups.checked(manifest, rebuilt.size_bytes)?;
        Ok(Ending::Keep)
    })
}

/// Makes a backup that shows this moment, or the last whole change before it.
pub async fn rebuild(tools: Tools<'_>, moment: Timestamp) -> Result<Rebuilt, Stuck> {
    let went = make(tools, moment).await;
    tools.archive.remove_all(BETWEEN).await?;
    match went {
        Ok(rebuilt) => Ok(rebuilt),
        // What was sent can't be put in, and no other try would change that.
        Err(Stop::Stuck(Stuck::Db(fault))) if is_final(&fault) => {
            Ok(Rebuilt::refused(RebuildRefusal::Torn))
        }
        Err(Stop::Stuck(stuck)) => Err(stuck),
        Err(Stop::Torn { file, good_until }) => {
            Ok(torn(RebuildRefusal::Torn, (Some(file), good_until)))
        }
        Err(Stop::NeedsNewerRelease) => Ok(Rebuilt::refused(RebuildRefusal::NeedsNewerRelease)),
        Err(Stop::BadCopy | Stop::CopyIsLater) => Ok(Rebuilt::refused(RebuildRefusal::NoCopy)),
    }
}

async fn make(tools: Tools<'_>, moment: Timestamp) -> Result<Rebuilt, Stop> {
    let mut all = generations(tools.ledger).await?;
    all.retain(|generation| when(generation) <= moment);
    let mut later = None;
    let mut is_passed_over = false;
    for generation in all.iter().rev() {
        // Another installation may write there, with a root key of its own.
        if !is_ours((tools.ledger, tools.root), generation).await? {
            is_passed_over = true;
            continue;
        }
        for id in copies_by(tools.ledger, generation, moment).await? {
            let copy = FullCopy::find(tools.ledger, generation, &id).await?;
            let Some(manifest) = copy.manifest(tools.root).await? else {
                continue;
            };
            let until = Until::Moment(moment.as_millisecond());
            let shows = |reached: Option<i64>| {
                let at = reached.and_then(|at| u64::try_from(at).ok());
                let at = at.unwrap_or_else(|| id.made_at_ms());
                let text = id_text(Backup::PREFIX, at, tools.random());
                text.parse().unwrap_or_else(|_| id.clone())
            };
            let then = Then::Keep { shows: &shows };
            let went = match replay(tools, (&copy, &manifest), until, then).await {
                // An older one, with more changes after it, may be good.
                Err(Stop::BadCopy | Stop::CopyIsLater) => continue,
                went => went?,
            };
            let Came::Kept(manifest, size_bytes) = went.came else {
                return Err(Stop::BadCopy);
            };
            let shows_at = when(&manifest.backup_id);
            let erased_since = bring_notes(tools, shows_at).await?;
            return Ok(Rebuilt {
                answer: RebuildAnswer::Rebuilt {
                    backup_id: manifest.backup_id.clone(),
                    shows_at,
                    begins_anew_at: later,
                    erased_since,
                    has_doubles: went.has_doubles,
                    is_passed_over,
                },
                manifest: Some(*manifest),
                size_bytes,
            });
        }
        later = Some(when(generation));
    }
    Ok(Rebuilt::refused(RebuildRefusal::NoCopy))
}

/// Who was deleted must stay deleted, also if our own bucket was lost with the database. Brings the
/// notes back that it lacks, and answers how many people were deleted since.
async fn bring_notes(tools: Tools<'_>, shows_at: Timestamp) -> Result<u32, Stop> {
    let here = tools.archive.names(NOTES).await?;
    for (name, writings) in notes_there(tools.ledger).await? {
        if here.contains(&name) {
            continue;
        }
        // One that does not open is not from here. In our bucket it would delete somebody.
        for writing in writings.iter().rev() {
            let bytes = tools.ledger.read_writing(writing).await?;
            if let Some(bytes) = bytes.filter(|bytes| is_note(tools.root, &name, bytes)) {
                tools.archive.put(&name, bytes).await?;
                break;
            }
        }
    }
    let known = BTreeSet::new();
    let notes = crate::erasing::notes::read((tools.archive, tools.root), &known, Timestamp::MAX);
    let since = notes.await?.into_iter();
    let since = since.filter(|(_, erasure)| erasure.now > shows_at).count();
    Ok(u32::try_from(since).unwrap_or(u32::MAX))
}

/// The notes of each person there, by their name in our bucket, the newest last.
async fn notes_there(ledger: &dyn Ledger) -> Result<BTreeMap<String, Vec<Writing>>, ServiceFault> {
    let mut all = BTreeMap::new();
    let mut after: Option<String> = None;
    loop {
        let page = ledger.writings_after(NOTES, after.as_deref()).await?;
        let Some(last) = page.last() else {
            break;
        };
        after = Some(last.name.clone());
        for one in page {
            // `erasures/<person>/<when>`
            if let Some((person, _)) = one.name.rsplit_once('/') {
                let of_person: &mut Vec<_> = all.entry(person.to_owned()).or_default();
                of_person.push(one.clone());
            }
        }
    }
    Ok(all)
}

/// Two full copies of one generation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pair {
    pub generation: Id<Generation>,
    pub older: Id<Backup>,
    pub newer: Id<Backup>,
}

/// Whether the older copy and the changes since make the newer one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "came", rename_all = "snake_case")]
pub enum Proof {
    /// The files before this place are not needed for what comes after the newer copy.
    Same {
        place: u64,
    },
    Different {
        tables: Vec<String>,
    },
    /// A file is missing or does not fit, or one of the copies is not whole.
    Torn {
        file: String,
    },
    NeedsNewerRelease,
}

/// Compares two full copies, from files that are read back from the other company.
pub async fn prove(tools: Tools<'_>, pair: &Pair) -> Result<Proof, Stuck> {
    let went = compare(tools, pair).await;
    tools.archive.remove_all(BETWEEN).await?;
    match went {
        Ok(proof) => Ok(proof),
        Err(Stop::Stuck(Stuck::Db(fault))) if is_final(&fault) => Ok(Proof::Torn {
            file: changes_folder(&pair.generation),
        }),
        Err(Stop::Stuck(stuck)) => Err(stuck),
        Err(Stop::Torn { file, .. }) => Ok(Proof::Torn { file }),
        Err(Stop::NeedsNewerRelease) => Ok(Proof::NeedsNewerRelease),
        Err(Stop::BadCopy | Stop::CopyIsLater) => Ok(Proof::Torn {
            file: pair.older.to_string(),
        }),
    }
}

/// The first file there that is marked as replaced, from this name on.
async fn marked_from(
    ledger: &dyn Ledger,
    folder: &str,
    from: Option<&str>,
) -> Result<Option<String>, ServiceFault> {
    let is_wanted = |name: &String| from.is_none_or(|from| name.as_str() >= from);
    // In this order, because new files come meanwhile.
    let all = all_in(ledger, folder).await?;
    let left: BTreeSet<_> = all_names(ledger, folder).await?.into_iter().collect();
    Ok(all
        .into_keys()
        .filter(is_wanted)
        .find(|name| !left.contains(name)))
}

async fn compare(tools: Tools<'_>, pair: &Pair) -> Result<Proof, Stop> {
    let bad = |id: &Id<Backup>| {
        Ok(Proof::Torn {
            file: id.to_string(),
        })
    };
    let find = |id| FullCopy::find(tools.ledger, &pair.generation, id);
    let (older, newer) = (find(&pair.older).await?, find(&pair.newer).await?);
    let Some(then) = older.manifest(tools.root).await? else {
        return bad(&pair.older);
    };
    let Some(now) = newer.manifest(tools.root).await? else {
        return bad(&pair.newer);
    };
    let Some(end) = now.until.clone() else {
        return bad(&pair.newer);
    };
    let went = replay(tools, (&older, &then), Until::Line(end), Then::SumUp).await?;
    let Came::Sums(rebuilt) = went.came else {
        return bad(&pair.older);
    };
    if went.version != now.schema_version {
        return bad(&pair.newer);
    }
    let bench = tools.workshop.empty().await?;
    let mut staging = bench.begin_staging()?;
    match fill(tools, staging.as_mut(), (&newer, &now)).await {
        Err(Stop::BadCopy) => return bad(&pair.newer),
        filled => filled?,
    }
    let copied = sum_up(tools, staging.as_mut()).await?;
    let tables = rebuilt.differ(copied);
    // A marked file can still be read for a while, so the comparison alone would not show it.
    let needed = [
        (changes_folder(&pair.generation), Some(went.place)),
        (copy_folder(&pair.generation, &pair.newer), None),
    ];
    for (folder, from) in needed {
        let from = from.map(|place| file_name(&pair.generation, place));
        if let Some(file) = marked_from(tools.ledger, &folder, from.as_deref()).await? {
            return Ok(Proof::Torn { file });
        }
    }
    Ok(if tables.is_empty() {
        Proof::Same { place: went.place }
    } else {
        Proof::Different { tables }
    })
}
