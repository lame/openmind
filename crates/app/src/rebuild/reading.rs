//! Reads the ledger back: which full copies there are, and the files with the changes after one.
//!
//! Everything is read as it was once written. So what was marked as replaced in the last months can
//! be read too, and where somebody wrote a second file under a name, the first one counts.

use std::collections::{BTreeMap, VecDeque};

use async_trait::async_trait;
use futures_util::future::join_all;
use jiff::{SignedDuration, Timestamp};
use openmind_core::backup::{FORM, MANIFEST, Manifest, Seal};
use openmind_core::id::{Backup, Generation, Id, Kind};
use openmind_core::keys::RootKey;
use openmind_core::ledger::chain::{Chain, Torn, Until};
use openmind_core::ledger::{
    Opened, Place, Said, changes_folder, copy_folder, file_name, generation_of, open, place_of,
};
use openmind_ports::ledger::{Ledger, Writing};
use openmind_ports::service::ServiceFault;

use super::Stop;
use crate::backups::Parts;

/// Comes after every letter that our names have.
const LAST: char = '~';
/// Files that are on their way at once. The platform takes no more connections.
const AT_ONCE: usize = 6;
/// The other company's clock and ours are never further apart.
const CLOCKS_APART: SignedDuration = SignedDuration::from_hours(1);

pub(crate) fn when<K: Kind>(id: &Id<K>) -> Timestamp {
    let made_at = i64::try_from(id.made_at_ms()).unwrap_or(i64::MAX);
    Timestamp::from_millisecond(made_at).unwrap_or(Timestamp::MAX)
}

/// Every generation that has a file, the oldest first.
pub(crate) async fn generations(ledger: &dyn Ledger) -> Result<Vec<Id<Generation>>, ServiceFault> {
    let start = format!("{}_", Generation::PREFIX);
    let mut found = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = ledger.writings_after(&start, after.as_deref()).await?;
        let Some(next) = page.first() else {
            return Ok(found);
        };
        after = Some(match generation_of(&next.name) {
            Some(generation) => {
                let all = format!("{generation}/{LAST}");
                found.push(generation);
                all
            }
            None => next.name.clone(),
        });
    }
}

/// The writings of each name, the oldest first.
pub(crate) type Named = BTreeMap<String, Vec<Writing>>;

pub(crate) async fn all_in(ledger: &dyn Ledger, folder: &str) -> Result<Named, ServiceFault> {
    let mut all = Named::new();
    let mut after: Option<String> = None;
    loop {
        let page = ledger.writings_after(folder, after.as_deref()).await?;
        let Some(last) = page.last() else {
            return Ok(all);
        };
        after = Some(last.name.clone());
        for one in page {
            all.entry(one.name.clone()).or_default().push(one);
        }
    }
}

/// A full copy in the ledger.
pub(crate) struct FullCopy<'a> {
    ledger: &'a dyn Ledger,
    pub generation: Id<Generation>,
    pub backup: Id<Backup>,
    names: Named,
}

impl<'a> FullCopy<'a> {
    pub async fn find(
        ledger: &'a dyn Ledger,
        generation: &Id<Generation>,
        backup: &Id<Backup>,
    ) -> Result<Self, ServiceFault> {
        Ok(Self {
            ledger,
            generation: generation.clone(),
            backup: backup.clone(),
            names: all_in(ledger, &copy_folder(generation, backup)).await?,
        })
    }

    /// `None` if it was never finished, or does not open.
    pub async fn manifest(&self, root: &RootKey) -> Result<Option<Manifest>, ServiceFault> {
        let seal = Seal {
            root,
            backup: &self.backup,
        };
        let sealed = self.part(seal, MANIFEST).await?;
        let text = sealed.and_then(|sealed| seal.open(MANIFEST, &sealed).ok());
        let manifest = text.and_then(|text| serde_json::from_slice::<Manifest>(&text).ok());
        Ok(manifest.filter(|one| one.form == FORM && one.backup_id == self.backup))
    }
}

#[async_trait(?Send)]
impl Parts for FullCopy<'_> {
    /// The oldest one that opens.
    async fn part(&self, seal: Seal<'_>, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        let whole = copy_folder(&self.generation, &self.backup) + name;
        for writing in self.names.get(&whole).into_iter().flatten() {
            let bytes = self.ledger.read_writing(writing).await?;
            if let Some(bytes) = bytes.filter(|bytes| seal.open(name, bytes).is_ok()) {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }
}

/// The full copies of a generation that began by then, the newest first.
pub(crate) async fn copies_by(
    ledger: &dyn Ledger,
    generation: &Id<Generation>,
    moment: Timestamp,
) -> Result<Vec<Id<Backup>>, ServiceFault> {
    let folder = format!("{generation}/full/");
    let mut found = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = ledger.writings_after(&folder, after.as_deref()).await?;
        let Some(next) = page.first() else {
            break;
        };
        let id = next.name.strip_prefix(&folder);
        let id = id.and_then(|rest| rest.split_once('/')?.0.parse().ok());
        after = Some(match &id {
            Some(id) => copy_folder(generation, id) + &LAST.to_string(),
            None => next.name.clone(),
        });
        found.extend(id.filter(|id| when(id) <= moment));
    }
    found.reverse();
    Ok(found)
}

/// The first file at a place or after it, and when it arrived.
async fn first_from(
    ledger: &dyn Ledger,
    generation: &Id<Generation>,
    place: u64,
) -> Result<Option<(u64, Timestamp)>, ServiceFault> {
    let folder = changes_folder(generation);
    let before = place.checked_sub(1);
    let before = before.map(|before| file_name(generation, before));
    let page = ledger.writings_after(&folder, before.as_deref()).await?;
    let found = page
        .iter()
        .find_map(|one| Some((place_of(generation, &one.name)?, one.at)));
    Ok(found)
}

/// A file from before this full copy began, so that what comes after the copy is in it or in later
/// ones. It looks for it by halves, because a generation can have a million files.
pub(crate) async fn place_before(
    ledger: &dyn Ledger,
    (generation, began): (&Id<Generation>, Timestamp),
) -> Result<Option<u64>, ServiceFault> {
    let bound = began.saturating_sub(CLOCKS_APART).unwrap_or(Timestamp::MIN);
    let Some((mut good, at)) = first_from(ledger, generation, 0).await? else {
        return Ok(None);
    };
    if at >= bound {
        return Ok(Some(good));
    }
    let mut too_late = None;
    let mut step = 1_u64;
    loop {
        let next = match too_late {
            None => good.saturating_add(step),
            Some(late) => good.midpoint(late),
        };
        if next <= good {
            return Ok(Some(good));
        }
        match first_from(ledger, generation, next).await? {
            Some((place, at)) if at < bound => {
                good = place;
                step = step.saturating_mul(2);
            }
            Some(_) | None => too_late = Some(next),
        }
    }
}

/// Whether files with changes there open with our root key. It tries the first and the last of a page,
/// because one of them can be damaged.
pub(crate) async fn is_ours(
    (ledger, root): (&dyn Ledger, &RootKey),
    generation: &Id<Generation>,
) -> Result<bool, ServiceFault> {
    let folder = changes_folder(generation);
    let page = ledger.writings_after(&folder, None).await?;
    let (Some(first), Some(last)) = (page.first(), page.last()) else {
        return Ok(false);
    };
    let ends = [&first.name, &last.name];
    for writing in page.iter().filter(|one| ends.contains(&&one.name)) {
        let bytes = ledger.read_writing(writing).await?;
        if bytes.is_some_and(|bytes| open(root, &writing.name, &bytes).is_ok()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a file arrived there at this time or later.
pub(crate) async fn has_later_file(
    ledger: &dyn Ledger,
    generation: &Id<Generation>,
    at: Timestamp,
) -> Result<bool, ServiceFault> {
    let bound = at.saturating_add(CLOCKS_APART).unwrap_or(Timestamp::MAX);
    let Some(before) = place_before(ledger, (generation, bound)).await? else {
        return Ok(false);
    };
    for place in [before, before.saturating_add(1)] {
        let next = first_from(ledger, generation, place).await?;
        if next.is_some_and(|(_, arrived)| arrived >= at) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What comes next in the ledger.
pub(crate) enum Next {
    /// Changes of rows, in their order.
    Rows(Vec<Said>),
    /// A step of a release that ran here.
    Step {
        name: String,
        sha256: String,
    },
    End,
}

/// The changes after a full copy.
pub(crate) struct Changes<'a> {
    ledger: &'a dyn Ledger,
    root: &'a RootKey,
    generation: Id<Generation>,
    chain: Chain,
    /// The last name that was listed.
    listed: Option<String>,
    /// Each with its writings.
    left: VecDeque<(String, Vec<Writing>)>,
    ready: VecDeque<Said>,
    is_done: bool,
    /// The file that was read last.
    pub place: u64,
    /// A name had more than one file that would fit.
    pub has_doubles: bool,
}

impl<'a> Changes<'a> {
    /// `after`: what the full copy goes up to.
    pub async fn begin(
        (ledger, root): (&'a dyn Ledger, &'a RootKey),
        (generation, began, after): (&Id<Generation>, Timestamp, Place),
        until: Until,
    ) -> Result<Self, ServiceFault> {
        let place = place_before(ledger, (generation, began)).await?;
        let place = place.unwrap_or_default();
        let before = place.checked_sub(1);
        Ok(Self {
            ledger,
            root,
            generation: generation.clone(),
            chain: Chain::new(after, until),
            listed: before.map(|before| file_name(generation, before)),
            left: VecDeque::new(),
            ready: VecDeque::new(),
            is_done: false,
            place,
            has_doubles: false,
        })
    }

    /// The end of the last change that counted, in milliseconds.
    pub fn reached(&self) -> Option<i64> {
        Some(self.chain.reached()?.at_ms)
    }

    /// Whether another step follows at once.
    pub fn is_step_next(&self) -> bool {
        matches!(self.ready.front(), Some(Said::Step { .. }))
    }

    pub async fn next(&mut self, at_most: usize) -> Result<Next, Stop> {
        loop {
            if let Some(Said::Step { name, sha256 }) = self.ready.front().cloned() {
                self.ready.pop_front();
                return Ok(Next::Step { name, sha256 });
            }
            let steps = self.ready.iter();
            let rows = steps.take_while(|said| !matches!(said, Said::Step { .. }));
            let rows = rows.take(at_most).count();
            if rows > 0 {
                return Ok(Next::Rows(self.ready.drain(..rows).collect()));
            }
            let went = match self.read_on().await {
                // What was good before it is already in `ready`.
                Err(Stop::Torn { .. }) if self.chain.is_there() => {
                    self.is_done = true;
                    !self.ready.is_empty()
                }
                went => went?,
            };
            if !went {
                return self.ended();
            }
        }
    }

    fn ended(&self) -> Result<Next, Stop> {
        if self.chain.is_whole() {
            return Ok(Next::End);
        }
        let next = self.place.saturating_add(1);
        Err(self.torn(file_name(&self.generation, next)))
    }

    fn torn(&self, file: String) -> Stop {
        let good_until = self.reached();
        let good_until = good_until.and_then(|ms| Timestamp::from_millisecond(ms).ok());
        Stop::Torn { file, good_until }
    }

    /// Reads the next files. `false` if there are none, or no more are needed.
    async fn read_on(&mut self) -> Result<bool, Stop> {
        if self.is_done || self.chain.is_over() {
            return Ok(false);
        }
        if self.left.is_empty() {
            self.list_on().await?;
        }
        let many = self.left.len().min(AT_ONCE);
        let some: Vec<_> = self.left.drain(..many).collect();
        let read = some
            .iter()
            .map(|(name, writings)| self.read(name, writings));
        let read = join_all(read).await;
        let is_any = !some.is_empty();
        for ((name, _), files) in some.into_iter().zip(read) {
            if self.chain.is_over() {
                break;
            }
            let mut fitting = files?.into_iter().filter(|file| self.chain.fits(file));
            let file = fitting.next();
            self.has_doubles |= fitting.next().is_some();
            let file = file.ok_or_else(|| self.torn(name.clone()))?;
            self.place = file.head.place;
            match self.chain.take(file) {
                Ok(said) => self.ready.extend(said),
                Err(Torn::Broken) => return Err(self.torn(name)),
                Err(Torn::CopyIsLater) => return Err(Stop::CopyIsLater),
            }
        }
        Ok(is_any)
    }

    async fn list_on(&mut self) -> Result<(), ServiceFault> {
        let folder = changes_folder(&self.generation);
        let after = self.listed.as_deref();
        for one in self.ledger.writings_after(&folder, after).await? {
            match self.left.back_mut() {
                Some((name, all)) if *name == one.name => all.push(one),
                _ => self.left.push_back((one.name.clone(), vec![one])),
            }
        }
        if let Some((last, _)) = self.left.back() {
            self.listed = Some(last.clone());
        }
        Ok(())
    }

    /// Every file under this name that opens.
    async fn read(&self, name: &str, writings: &[Writing]) -> Result<Vec<Opened>, ServiceFault> {
        let mut opened = Vec::new();
        for writing in writings {
            let bytes = self.ledger.read_writing(writing).await?;
            opened.extend(bytes.and_then(|bytes| open(self.root, name, &bytes).ok()));
        }
        Ok(opened)
    }
}
