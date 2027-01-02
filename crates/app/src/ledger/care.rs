//! What is done for the files that are there already (`docs/design/31-ledger.md`): each week the
//! full copies are compared, what a proven one replaced is marked, and what is still needed stays
//! locked. Nothing is marked before something newer was proven. Uploaded files are in `files`.

use std::fmt;

use futures_util::future::try_join_all;
use jiff::{SignedDuration, Timestamp};
use openmind_core::backup::MANIFEST;
use openmind_core::id::{Backup, Generation, Id, Person};
use openmind_core::ledger::{
    LOCKED_FOR, NOTES, changes_folder, copy_folder, generation_of, place_of,
};
use openmind_core::sign_in::after;
use openmind_ports::backups::Archive;
use openmind_ports::database::DbFault;
use openmind_ports::ledger::{Care, FailedProof, Ledger};
use openmind_ports::repos::erasing::KeptNote;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::ServiceFault;

use super::{Tools, all_names, files, is_elsewhere};
use crate::backups::{Stuck, company_of};
use crate::moving::old::is_shut_store;
use crate::rebuild::{
    FullCopy, Pair, Proof, RebuildRoom, copies_by, has_later_file, is_ours, when,
};
use crate::upkeep::ask_for_backup;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
/// When there is more to do than one run may.
const SOON: SignedDuration = SignedDuration::from_mins(1);
/// How long one run marks or locks. A timed task has 15 minutes for everything.
const RUNS_FOR: SignedDuration = SignedDuration::from_mins(2);
/// How long all of it may take. The proof can need 8 minutes.
const ALL_OF_IT: SignedDuration = SignedDuration::from_mins(13);
/// A proof that did not fit is tried again, because a new copy may be there.
const PROVE_AGAIN: SignedDuration = SignedDuration::from_hours(24);
/// What is needed longer than half of its lock gets a new one.
pub(super) const LOCK_AGAIN: SignedDuration = SignedDuration::from_hours(45 * 24);
/// The other company takes no more in one request.
pub(super) const MARKED_AT_ONCE: usize = 1_000;
/// Requests that are on their way at once.
pub(super) const AT_ONCE: usize = 6;
/// Each living generation has a file at least each hour.
pub(super) const SILENT_FOR: SignedDuration = SignedDuration::from_hours(-30 * 24);
const NOTES_AT_ONCE: u32 = 100;

#[derive(Clone, Copy)]
pub struct CareTools<'a> {
    pub store: &'a dyn Store,
    pub archive: &'a dyn Archive,
    pub room: &'a dyn RebuildRoom,
}

impl fmt::Debug for CareTools<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CareTools(..)")
    }
}

/// What came of one run.
#[derive(Debug)]
pub struct Tended {
    pub next_at: Timestamp,
    /// One stops none of the others, so there can be several.
    pub faults: Vec<Stuck>,
}

impl Tended {
    fn at(next_at: Timestamp) -> Self {
        Self {
            next_at,
            faults: Vec::new(),
        }
    }
}

/// Does what is due.
pub async fn tend(tools: Tools<'_>, with: CareTools<'_>) -> Result<Tended, Stuck> {
    let now = tools.clock.now();
    let Some(sending) = tools.book.sending()? else {
        return Ok(Tended::at(after(now, SOON)));
    };
    if is_elsewhere(tools)? {
        return Ok(Tended::at(after(now, SOON)));
    }
    let before = tools.book.care()?;
    let mut care = match before {
        Some(care) if care.generation == sending.generation => care,
        before => Care::new(sending.generation.clone(), before),
    };
    if now < care.next_at {
        return Ok(Tended::at(care.next_at));
    }
    // A studio that stops for its move waits for what runs here.
    if is_shut_store(with.store)? {
        return Ok(Tended::at(after(now, HOUR)));
    }
    // Written down before, so that one that is cut short does not begin again at once.
    care.next_at = after(now, HOUR);
    tools.book.keep_care(&care)?;
    let until = after(now, RUNS_FOR);
    // A fault in one stops none of the others. The locks come before the proof, because that one can
    // be cut short each time.
    let sent = send_notes(tools, with).await;
    care.notes_since = match &sent {
        Ok(_) => None,
        Err(_) => care.notes_since.or(Some(now)),
    };
    let locked = lock(tools, &mut care, until).await;
    tools.book.keep_care(&care)?;
    let (brought, troubles) = files::tend(tools, with, &mut care).await;
    tools.book.keep_care(&care)?;
    let proved = prove(tools, with, &mut care).await;
    // A restore or a person may have begun anew meanwhile. Then this is about what is over.
    if !tools.book.keep_care(&care)? {
        return Ok(Tended::at(after(tools.clock.now(), SOON)));
    }
    let until = after(tools.clock.now(), RUNS_FOR).min(after(now, ALL_OF_IT));
    let marked = mark((tools, with.store), &mut care, until).await;
    tools.book.keep_care(&care)?;
    let went = [sent, locked, Ok(brought), proved.map(|()| true), marked];
    let is_cut_short = went.iter().any(|one| matches!(one, Ok(false)));
    let mut faults: Vec<_> = went.into_iter().filter_map(Result::err).collect();
    if is_cut_short && faults.is_empty() {
        care.next_at = after(tools.clock.now(), SOON);
        tools.book.keep_care(&care)?;
    }
    // They hold up nothing, but somebody has to know.
    faults.extend(troubles);
    Ok(Tended {
        next_at: care.next_at,
        faults,
    })
}

/// Begins a new generation with a full copy of its own. A person asks for it who has seen what was
/// wrong with the one before, so that one may be marked once the new one is proven.
pub fn begin_anew(tools: Tools<'_>, store: &dyn Store) -> Result<(), DbFault> {
    super::begin(tools)?;
    tools.book.forget_care()?;
    ask_for_backup(store, tools.clock.now())
}

/// Who was deleted must stay deleted when everything comes back, also if our own bucket is gone.
/// One that can't be sent holds up none of the others.
async fn send_notes(tools: Tools<'_>, with: CareTools<'_>) -> Result<bool, Stuck> {
    let mut last: Option<Id<Person>> = None;
    let mut went = Ok(());
    let until = after(tools.clock.now(), RUNS_FOR);
    loop {
        let notes = tools.book.unsent_notes(last.as_ref(), NOTES_AT_ONCE)?;
        let Some((_, end)) = notes.last() else {
            return went.map(|()| true);
        };
        last = Some(end.clone());
        for note in &notes {
            went = went.and(send_note(tools, with, note).await);
        }
        if tools.clock.now() >= until {
            return went.map(|()| false);
        }
    }
}

async fn send_note(tools: Tools<'_>, with: CareTools<'_>, note: &KeptNote) -> Result<(), Stuck> {
    let (at, person) = note;
    let own = format!("{NOTES}{person}");
    let Some(bytes) = with.archive.get(&own).await? else {
        with.store.change(&mut |repos| {
            repos.erasing().lost_note(person)?;
            Ok(Ending::Keep)
        })?;
        return Ok(());
    };
    let name = format!("{own}/{:015}", at.as_millisecond());
    let locked_until = after(tools.clock.now(), LOCKED_FOR);
    // If one is there already, it says the same.
    tools.ledger.add(&name, &bytes, locked_until).await?;
    tools.book.note_sent(note)?;
    Ok(())
}

/// The full copies of this generation that are whole, the oldest first.
async fn copies(
    ledger: &dyn Ledger,
    generation: &Id<Generation>,
) -> Result<Vec<Id<Backup>>, ServiceFault> {
    let folder = format!("{generation}/full/");
    let names = all_names(ledger, &folder).await?;
    let whole = names.iter().filter_map(|name| {
        let (id, part) = name.strip_prefix(&folder)?.split_once('/')?;
        (part == MANIFEST).then(|| id.parse().ok())?
    });
    Ok(whole.collect())
}

async fn prove(tools: Tools<'_>, with: CareTools<'_>, care: &mut Care) -> Result<(), Stuck> {
    let now = tools.clock.now();
    if care.prove_next_at.is_some_and(|next| now < next) {
        return Ok(());
    }
    let all = copies(tools.ledger, &care.generation).await?;
    if care.base.is_none() {
        care.base = all.first().cloned();
    }
    let Some(base) = care.base.clone() else {
        return Ok(());
    };
    let Some(newer) = all.last().filter(|last| last.as_str() > base.as_str()) else {
        return Ok(());
    };
    let pair = Pair {
        generation: care.generation.clone(),
        older: base,
        newer: newer.clone(),
    };
    // One that takes too long keeps an emergency rebuild waiting, so it comes back less and less often.
    let wait = 1_i64.checked_shl(care.proof_tries.min(5)).unwrap_or(24);
    care.prove_next_at = Some(after(now, SignedDuration::from_hours(wait.min(24))));
    care.proof_tries = care.proof_tries.saturating_add(1);
    tools.book.keep_care(care)?;
    let failed = |what: &str| {
        Some(FailedProof {
            generation: pair.generation.clone(),
            at: now,
            what: what.to_owned(),
        })
    };
    let proof = with.room.prove(&pair).await?;
    care.proof_tries = 0;
    match proof {
        Proof::Same { place } => {
            care.base = Some(pair.newer);
            care.needed_from = place;
            care.marks_since.get_or_insert(now);
            care.locked_after = None;
            care.prove_next_at = None;
            // A fault of an earlier generation waits for a person.
            if care
                .failed
                .as_ref()
                .is_some_and(|it| it.generation == pair.generation)
            {
                care.failed = None;
            }
        }
        Proof::Different { tables } => care.failed = failed(&tables.join(", ")),
        Proof::Torn { file } => care.failed = failed(&file),
        // An older release runs here for a while, and nothing is wrong with the files.
        Proof::NeedsNewerRelease => {}
    }
    if care.prove_next_at.is_some() {
        care.prove_next_at = Some(after(now, PROVE_AGAIN));
    }
    Ok(())
}

/// Marks what the proven copy replaced: older copies, the changes before it, and older generations.
/// `false` if there is more to mark.
async fn mark(
    (tools, store): (Tools<'_>, &dyn Store),
    care: &mut Care,
    until: Timestamp,
) -> Result<bool, Stuck> {
    let Some(base) = care.base.clone() else {
        return Ok(true);
    };
    if care.marks_since.is_none() || care.failed.is_some() {
        return Ok(true);
    }
    let own = &care.generation;
    let base_folder = copy_folder(own, &base);
    let is_replaced = |name: &str| match place_of(own, name) {
        Some(place) => place < care.needed_from,
        None => name < base_folder.as_str(),
    };
    for folder in [changes_folder(own), format!("{own}/full/")] {
        if !mark_in(tools, &folder, &is_replaced, until).await? {
            return Ok(false);
        }
    }
    let company = company_of(store)?;
    let mut next: Option<String> = None;
    while let Some(older) = older_generation(tools.ledger, own, next.as_deref()).await? {
        let is_known = care.before.contains(&older);
        if is_over(tools, &older, (is_known, company.as_deref())).await?
            && !mark_in(tools, &format!("{older}/"), &|_| true, until).await?
        {
            return Ok(false);
        }
        next = Some(format!("{older}/~"));
    }
    care.marks_since = None;
    Ok(true)
}

/// Another installation may write there, and its database may be lost, also one with our root key:
/// someone can set up a new one after a loss, and leave getting the old data back for later. So only
/// what this database wrote, or what has our own company in it, is over after a month of silence.
async fn is_over(
    tools: Tools<'_>,
    older: &Id<Generation>,
    (is_known, company): (bool, Option<&str>),
) -> Result<bool, ServiceFault> {
    let now = tools.clock.now();
    if has_later_file(tools.ledger, older, after(now, SILENT_FOR)).await?
        || !is_ours((tools.ledger, tools.root), older).await?
    {
        return Ok(false);
    }
    if is_known {
        return Ok(true);
    }
    for id in copies_by(tools.ledger, older, now).await? {
        let copy = FullCopy::find(tools.ledger, older, &id).await?;
        if let Some(manifest) = copy.manifest(tools.root).await? {
            return Ok(company.is_some() && manifest.company.as_deref() == company);
        }
    }
    Ok(false)
}

/// The next generation after this name that is older than ours.
async fn older_generation(
    ledger: &dyn Ledger,
    own: &Id<Generation>,
    after: Option<&str>,
) -> Result<Option<Id<Generation>>, ServiceFault> {
    let names = ledger.names_after("gen_", after).await?;
    let found = names.iter().find_map(|name| generation_of(name));
    Ok(found.filter(|found| found.as_str() < own.as_str()))
}

/// `false` if the time was over before the end.
async fn mark_in(
    tools: Tools<'_>,
    folder: &str,
    is_replaced: &dyn Fn(&str) -> bool,
    until: Timestamp,
) -> Result<bool, Stuck> {
    let mut last: Option<String> = None;
    loop {
        let mut names = tools.ledger.names_after(folder, last.as_deref()).await?;
        let Some(end) = names.last().cloned() else {
            return Ok(true);
        };
        last = Some(end);
        let many = names.len();
        // They sort by their age, so after one that stays all stay.
        names.retain(|name| is_replaced(name));
        for some in names.chunks(MARKED_AT_ONCE) {
            tools.ledger.replaced(some).await?;
        }
        if names.len() < many {
            return Ok(true);
        }
        if tools.clock.now() >= until {
            return Ok(false);
        }
    }
}

/// If no newer copy is proven for a long time, the last good one and what came after it get a longer
/// lock. `false` if there is more to lock.
async fn lock(tools: Tools<'_>, care: &mut Care, until: Timestamp) -> Result<bool, Stuck> {
    let Some(base) = &care.base else {
        return Ok(true);
    };
    let now = tools.clock.now();
    let since = care.locked_at.unwrap_or_else(|| when(base)).max(when(base));
    if now < after(since, LOCK_AGAIN) {
        return Ok(true);
    }
    let own = format!("{}/", care.generation);
    let base = copy_folder(&care.generation, base);
    loop {
        let after_name = care.locked_after.as_deref();
        let mut names = tools.ledger.names_after(&own, after_name).await?;
        let Some(last) = names.last().cloned() else {
            care.locked_after = None;
            care.locked_at = Some(now);
            return Ok(true);
        };
        names.retain(|name| match place_of(&care.generation, name) {
            Some(place) => place >= care.needed_from,
            None => *name >= base,
        });
        lock_all(tools, &names).await?;
        care.locked_after = Some(last);
        tools.book.keep_care(care)?;
        if tools.clock.now() >= until {
            return Ok(false);
        }
    }
}

/// Later than that of any file in the list, because nobody can make a lock shorter.
pub(super) async fn lock_all(tools: Tools<'_>, names: &[String]) -> Result<(), ServiceFault> {
    let locked_until = after(tools.clock.now(), LOCKED_FOR);
    for some in names.chunks(AT_ONCE) {
        let all = some
            .iter()
            .map(|name| tools.ledger.lock(name, locked_until));
        try_join_all(all).await?;
    }
    Ok(())
}
