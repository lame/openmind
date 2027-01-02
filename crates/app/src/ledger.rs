//! Sends every change to another company, soon after it was saved, and a full copy each week
//! (`docs/design/31-ledger.md`). Nobody who books waits for any of this.

use std::cell::Cell;
use std::fmt;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::upkeep::BackupState;
use openmind_core::backup::{MANIFEST, Manifest, Seal, part_name};
use openmind_core::id::{Backup, Generation, Id, Kind as _};
use openmind_core::keys::RootKey;
use openmind_core::ledger::{
    COPY_EVERY, Head, LOCKED_FOR, SIGN_OF_LIFE, changes_folder, close, copy_folder, file_name,
};
use openmind_core::sign_in::after;
use openmind_core::signed::digest_hex;
use openmind_ports::ambient::{Clock, Entropy, IdSource};
use openmind_ports::backups::{Archive, Breath};
use openmind_ports::database::DbFault;
use openmind_ports::ledger::{Added, Ledger, LedgerBook, Sending};
use openmind_ports::repos::Store;
use openmind_ports::service::ServiceFault;

use crate::backups::{Stuck, look, place};
use crate::moving::old::is_shut_store;
use crate::upkeep::ask_for_backup;

mod care;
mod files;
pub use care::{CareTools, begin_anew, tend};

/// How long one run goes on, before it lets the next one begin.
const RUNS_FOR: SignedDuration = SignedDuration::from_mins(1);
/// Between two looks whether someone took a table or a trigger away.
const LOOK_OVER: SignedDuration = SignedDuration::from_hours(1);
/// The longest wait for a company that does not answer.
const LONGEST_WAIT_SECONDS: i64 = 60;
/// A full copy is large, so it is not tried as often.
const COPY_AGAIN: SignedDuration = SignedDuration::from_mins(10);

/// A new generation is whole only with its first full copy, so that one is looked for more often.
const FIRST_COPY_AGAIN: SignedDuration = SignedDuration::from_mins(1);
const FIRST_HOUR: SignedDuration = SignedDuration::from_hours(1);

/// A backup that failed is asked for again, but not all the time.
const ASK_AGAIN: SignedDuration = SignedDuration::from_hours(1);
/// How long one run brings a full copy over. A timed task has 15 minutes for everything.
const COPIES_FOR: SignedDuration = SignedDuration::from_mins(3);

/// What the sender works with.
#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub book: &'a dyn LedgerBook,
    pub ledger: &'a dyn Ledger,
    pub root: &'a RootKey,
    pub clock: &'a dyn Clock,
    pub ids: &'a dyn IdSource,
    pub entropy: &'a dyn Entropy,
    /// Whether the database was compared with the ledger since it woke. Only while it sleeps can
    /// it be set back in time.
    pub is_compared: &'a Cell<bool>,
}

impl fmt::Debug for Tools<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tools(..)")
    }
}

/// What one step came to.
enum Step {
    More,
    /// Nothing is left to do until then.
    Rest(Timestamp),
}

/// Sends what waits, in its order. Answers when to come back, if nothing changes until then.
pub async fn send(tools: Tools<'_>) -> Result<Timestamp, DbFault> {
    let until = after(tools.clock.now(), RUNS_FOR);
    loop {
        let now = tools.clock.now();
        let Some(sending) = tools.book.sending()? else {
            begin(tools)?;
            continue;
        };
        if is_elsewhere(tools)? {
            begin(tools)?;
            continue;
        }
        if now < sending.next_try_at {
            return Ok(sending.next_try_at);
        }
        match step(tools, &sending, now).await {
            Ok(Step::More) if now < until => {}
            Ok(Step::More) => return Ok(now),
            Ok(Step::Rest(at)) => return Ok(at.min(first_copy_due(tools, now)?)),
            Err(Stuck::Db(fault)) => return Err(fault),
            Err(Stuck::Service(_) | Stuck::Broken) => {
                let next = after(tools.clock.now(), wait(sending.tries));
                tools.book.failed(next)?;
                return Ok(next);
            }
        }
    }
}

/// Whether the settings name another place than the one it was sent to until now, also if someone
/// changed them by hand. There nothing is, so it needs a full copy of its own. If an older release
/// did not write down where it sent to, nobody knows, and one copy too many does no harm.
fn is_elsewhere(tools: Tools<'_>) -> Result<bool, DbFault> {
    Ok(tools.book.place()?.as_deref() != Some(tools.ledger.place()))
}

/// Until the first full copy is there nothing could be brought back, so the work that makes it has to
/// run soon.
fn first_copy_due(tools: Tools<'_>, now: Timestamp) -> Result<Timestamp, DbFault> {
    let sending = tools.book.sending()?;
    let due = sending.filter(|sending| sending.copied_at.is_none());
    Ok(due.map_or(Timestamp::MAX, |sending| {
        sending.copy_next_at.max(after(now, FIRST_COPY_AGAIN))
    }))
}

/// A second, then twice as long each time, up to a minute.
fn wait(tries: u32) -> SignedDuration {
    let seconds = 1_i64.checked_shl(tries.min(16)).unwrap_or(i64::MAX);
    SignedDuration::from_secs(seconds.min(LONGEST_WAIT_SECONDS))
}

fn begin(tools: Tools<'_>) -> Result<(), DbFault> {
    let id = tools.ids.next(Generation::PREFIX);
    let id = id.parse().map_err(|_| DbFault::Corrupt { column: "id" })?;
    tools
        .book
        .begin(&id, tools.ledger.place(), tools.clock.now())?;
    // Then a key that may not list, or a missing trigger, shows at once.
    tools.is_compared.set(false);
    Ok(())
}

async fn step(tools: Tools<'_>, sending: &Sending, now: Timestamp) -> Result<Step, Stuck> {
    // First what was on its way, or the ledger would seem to be ahead of the database.
    if let Some(bytes) = tools.book.packed()? {
        let name = file_name(&sending.generation, sending.next_place);
        match tools
            .ledger
            .add(&name, &bytes, after(now, LOCKED_FOR))
            .await?
        {
            Added::Now | Added::Before => {
                tools.book.arrived(&digest_hex(&bytes), tools.clock.now())?;
            }
            // Another future of this database has sent it already.
            Added::Taken => begin(tools)?,
        }
        return Ok(Step::More);
    }
    if !tools.is_compared.get() {
        if is_behind(tools.ledger, sending).await? {
            begin(tools)?;
        } else {
            tools.is_compared.set(true);
        }
        return Ok(Step::More);
    }
    // By its own clock: in a busy studio something arrives all the time.
    let next_look = sending.looked_over_at.map(|at| after(at, LOOK_OVER));
    let Some(next_look) = next_look.filter(|next| *next > now) else {
        tools.book.look_over(now)?;
        return Ok(Step::More);
    };
    let next_sign = sending.arrived_at.map(|at| after(at, SIGN_OF_LIFE));
    let is_due = next_sign.is_none_or(|next| next <= now);
    let mut nonce = [0; _];
    tools.entropy.fill(&mut nonce);
    let is_packed = tools.book.pack(is_due, &|sending, lines| {
        let place = (sending.generation.clone(), sending.next_place);
        let head = Head::new(place, sending.before_sha256.clone(), now);
        close(tools.root, &head, lines, nonce).map_err(|_| DbFault::TooLarge)
    })?;
    Ok(match next_sign {
        Some(next) if !is_packed => Step::Rest(next.min(next_look)),
        Some(_) | None => Step::More,
    })
}

/// Whether the ledger has a later file than the database knows of. Then the database was set back.
async fn is_behind(ledger: &dyn Ledger, sending: &Sending) -> Result<bool, ServiceFault> {
    let last = sending.next_place.checked_sub(1);
    let last = last.map(|last| file_name(&sending.generation, last));
    let folder = changes_folder(&sending.generation);
    let later = ledger.names_after(&folder, last.as_deref()).await?;
    Ok(!later.is_empty())
}

/// What a full copy works with.
#[derive(Clone, Copy)]
pub struct CopyTools<'a> {
    pub store: &'a dyn Store,
    pub archive: &'a dyn Archive,
    pub breath: &'a dyn Breath,
}

impl fmt::Debug for CopyTools<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CopyTools(..)")
    }
}

/// Brings the newest good backup over, if it is time for a full copy. Answers when to come back.
pub async fn copy(tools: Tools<'_>, with: CopyTools<'_>) -> Result<Timestamp, Stuck> {
    let now = tools.clock.now();
    let Some(sending) = tools.book.sending()? else {
        // The sender begins a generation at once.
        return Ok(after(now, FIRST_COPY_AGAIN));
    };
    if is_elsewhere(tools)? {
        return Ok(after(now, FIRST_COPY_AGAIN));
    }
    if now < sending.copy_next_at {
        return Ok(sending.copy_next_at);
    }
    let again = after(now, COPY_AGAIN);
    // Written down before, so that one that is cut short does not begin again at once.
    tools.book.copy_later(again, sending.copy_asked_at)?;
    let Some((backup, shows)) = newest(tools, with, &sending).await? else {
        return ask_for_one(tools, with, &sending);
    };
    if !bring_over(tools, with, (&sending.generation, &backup)).await? {
        // The next run goes on where this one stopped.
        let soon = after(tools.clock.now(), FIRST_COPY_AGAIN);
        tools.book.copy_later(soon, sending.copy_asked_at)?;
        return Ok(soon);
    }
    let next = after(shows, COPY_EVERY);
    // Meanwhile a restore can have ended this generation.
    if tools.book.sending()?.map(|it| it.generation) == Some(sending.generation) {
        tools.book.copied(shows, next)?;
    }
    Ok(next)
}

/// One that runs already would swallow the wish, and one that failed needs another.
fn ask_for_one(
    tools: Tools<'_>,
    with: CopyTools<'_>,
    sending: &Sending,
) -> Result<Timestamp, Stuck> {
    let now = tools.clock.now();
    let rows = look(with.store, |repos| repos.backups().backups())?;
    let is_running = rows.iter().any(|row| row.state == BackupState::Copying);
    let asked_at = sending
        .copy_asked_at
        .filter(|at| now < after(*at, ASK_AGAIN));
    if asked_at.is_none() && !is_running {
        ask_for_backup(with.store, now)?;
    }
    let asked_at = asked_at.or((!is_running).then_some(now));
    let is_new = sending.copied_at.is_none() && now < after(sending.begun_at, FIRST_HOUR);
    let soon = if is_new { FIRST_COPY_AGAIN } else { COPY_AGAIN };
    let again = after(now, soon);
    tools.book.copy_later(again, asked_at)?;
    Ok(again)
}

struct Found {
    id: Id<Backup>,
    parts: u32,
}

/// The newest good backup that belongs to this generation, and is newer than the last copy. One that
/// began before the generation does not belong to it: it can lack what nobody saw, or come from
/// another database that counted its lines for itself.
async fn newest(
    tools: Tools<'_>,
    with: CopyTools<'_>,
    sending: &Sending,
) -> Result<Option<(Found, Timestamp)>, Stuck> {
    let rows = look(with.store, |repos| repos.backups().backups())?;
    let good = rows.into_iter().filter(|row| {
        let is_new = sending.copied_at.is_none_or(|at| row.started_at > at);
        row.is_of_its_day() && is_new && row.started_at >= sending.begun_at
    });
    let Some(row) = good.max_by_key(|row| row.started_at) else {
        return Ok(None);
    };
    let sealed = with.archive.get(&(place(&row.id) + MANIFEST)).await?;
    let Some(manifest) = sealed.and_then(|sealed| read_manifest(tools.root, &row.id, &sealed))
    else {
        // It is gone from our bucket, or broken. Another one is needed either way.
        return Ok(None);
    };
    if !is_after(&manifest, sending.begins_after) {
        return Ok(None);
    }
    let found = Found {
        id: row.id,
        parts: manifest.parts,
    };
    Ok(Some((found, row.started_at)))
}

fn read_manifest(root: &RootKey, backup: &Id<Backup>, sealed: &[u8]) -> Option<Manifest> {
    let text = Seal { root, backup }.open(MANIFEST, sealed).ok()?;
    serde_json::from_slice(&text).ok()
}

fn is_after(manifest: &Manifest, begins_after: i64) -> bool {
    let until = manifest.until.as_ref();
    until.is_some_and(|until| until.number >= begins_after)
}

/// The parts are sealed already. The manifest comes last, so a copy without one is not whole.
/// `false` if there is more to bring, because a timed task may not take long.
async fn bring_over(
    tools: Tools<'_>,
    with: CopyTools<'_>,
    (generation, backup): (&Id<Generation>, &Found),
) -> Result<bool, Stuck> {
    let until = after(tools.clock.now(), COPIES_FOR);
    let (from, to) = (place(&backup.id), copy_folder(generation, &backup.id));
    // What an earlier try brought over stays, because nobody can write over it.
    let there = all_names(tools.ledger, &to).await?;
    let parts = (0..backup.parts).map(part_name);
    for part in parts.chain([MANIFEST.to_owned()]) {
        let name = to.clone() + &part;
        if there.contains(&name) {
            continue;
        }
        // A studio that stops for its move waits for what runs here.
        if tools.clock.now() >= until || is_shut_store(with.store)? {
            return Ok(false);
        }
        let bytes = with.archive.get(&(from.clone() + &part)).await?;
        let bytes = bytes.ok_or(Stuck::Broken)?;
        let locked_until = after(tools.clock.now(), LOCKED_FOR);
        if tools.ledger.add(&name, &bytes, locked_until).await? == Added::Taken {
            return Err(Stuck::Broken);
        }
        with.breath.take().await;
    }
    Ok(true)
}

pub(crate) async fn all_names(
    ledger: &dyn Ledger,
    folder: &str,
) -> Result<Vec<String>, ServiceFault> {
    let mut all = ledger.names_after(folder, None).await?;
    while let Some(last) = all.last().cloned() {
        let more = ledger.names_after(folder, Some(&last)).await?;
        if more.is_empty() {
            break;
        }
        all.extend(more);
    }
    Ok(all)
}
