//! The files that people upload, such as pictures and clips. Each part is at the other company too,
//! under the name that it has in our own bucket. The database says which there have to be, so what
//! one of the two places lacks comes from the other, also after everything was rebuilt.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Generation, Id};
use openmind_core::keys::NONCE_BYTES;
use openmind_core::ledger::{LOCKED_FOR, close_part, files_folder, generation_of, open_part};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::ledger::{Added, Care};
use openmind_ports::repos::Store;
use openmind_ports::repos::media::Stored;
use openmind_ports::service::{FaultKind, SafeCode, Service, ServiceFault, Step};

use super::care::{AT_ONCE, CareTools, LOCK_AGAIN, MARKED_AT_ONCE, SILENT_FOR, lock_all};
use super::{Tools, all_names};
use crate::backups::{Stuck, company_of, look};
use crate::moving::old::is_shut_store;
use crate::rebuild::has_later_file;

/// What every one of them begins with in our own bucket, and nothing else does.
const OURS: &str = "fil_";
/// How long one run goes on. The weekly proof comes after it in the same task.
const RUNS_FOR: SignedDuration = SignedDuration::from_mins(1);

/// The names of all parts that have to be in our bucket, and whether each was read already.
fn wanted(store: &dyn Store) -> Result<BTreeMap<String, bool>, DbFault> {
    let files = look(store, |repos| repos.media().stored())?;
    let parts = files.iter().flat_map(|stored| {
        let Stored {
            file,
            parts,
            was_read,
        } = stored;
        (0..*parts).map(move |number| (format!("{file}/{number}"), *was_read))
    });
    Ok(parts.collect())
}

/// Whether it still has to be there. Someone may have removed it meanwhile.
fn is_wanted(store: &dyn Store, part: &str) -> Result<bool, DbFault> {
    let Some((file, number)) = part.split_once('/') else {
        return Ok(false);
    };
    let (Ok(file), Ok(number)) = (file.parse(), number.parse::<u32>()) else {
        return Ok(false);
    };
    let stored = look(store, |repos| repos.media().stored_one(&file))?;
    Ok(stored.is_some_and(|stored| number < stored.parts))
}

/// Answers whether everything was looked at, and what went wrong. None of it holds up the rest.
pub(super) async fn tend(
    tools: Tools<'_>,
    with: CareTools<'_>,
    care: &mut Care,
) -> (bool, Vec<Stuck>) {
    let mut troubles = Vec::new();
    let went = tend_all(tools, with, care, &mut troubles).await;
    let is_done = went.unwrap_or_else(|stuck| {
        troubles.push(stuck);
        true
    });
    if !troubles.is_empty() {
        care.files_since.get_or_insert(tools.clock.now());
    }
    (is_done, troubles)
}

async fn tend_all(
    tools: Tools<'_>,
    with: CareTools<'_>,
    care: &mut Care,
    troubles: &mut Vec<Stuck>,
) -> Result<bool, Stuck> {
    let Some(company) = company_of(with.store)? else {
        return Ok(true);
    };
    let until = after(tools.clock.now(), RUNS_FOR);
    let folder = files_folder(&company);
    let place = Place {
        tools,
        with,
        folder: &folder,
    };
    let here = with.archive.names(OURS).await?;
    let here: BTreeSet<_> = here.into_iter().collect();
    let there = all_names(tools.ledger, &folder).await?;
    let there: BTreeSet<_> = there
        .iter()
        .filter_map(|name| name.strip_prefix(&folder))
        .map(str::to_owned)
        .collect();
    // Read last, so that whatever was added until now is known.
    let wanted = wanted(with.store)?;
    let is_even = place
        .even_out((&wanted, &here, &there), care, (until, troubles))
        .await?;
    let extra = there.iter().filter(|part| !wanted.contains_key(*part));
    troubles.extend(place.mark(extra.collect(), care).await.err());
    let locked = place.lock(care, (until, troubles)).await;
    let is_locked = locked.unwrap_or_else(|stuck| {
        troubles.push(stuck);
        true
    });
    if is_even && !care.files_went_wrong && troubles.is_empty() {
        care.files_since = None;
    }
    Ok(is_even && is_locked)
}

struct Place<'a> {
    tools: Tools<'a>,
    with: CareTools<'a>,
    folder: &'a str,
}

type Names = BTreeSet<String>;

impl Place<'_> {
    /// Brings each part to where it is missing. `false` if there is more to bring. The next run goes
    /// on after the last one, so one that can't be brought holds up no other.
    async fn even_out(
        &self,
        (wanted, here, there): (&BTreeMap<String, bool>, &Names, &Names),
        care: &mut Care,
        (until, troubles): (Timestamp, &mut Vec<Stuck>),
    ) -> Result<bool, Stuck> {
        if care.files_after.is_none() {
            care.files_went_wrong = false;
        }
        for (part, was_read) in wanted {
            let is_ours = here.contains(part);
            let was_before = care.files_after.as_ref().is_some_and(|last| part <= last);
            if (is_ours && there.contains(part)) || was_before {
                continue;
            }
            // A studio that stops for its move waits for what runs here.
            if self.tools.clock.now() >= until || is_shut_store(self.with.store)? {
                return Ok(false);
            }
            let went = if is_ours {
                self.send(part).await
            } else {
                self.bring_back(part, *was_read).await
            };
            care.files_went_wrong |= went.is_err();
            troubles.extend(went.err());
            care.files_after = Some(part.clone());
            self.tools.book.keep_care(care)?;
        }
        care.files_after = None;
        Ok(true)
    }

    async fn send(&self, part: &str) -> Result<(), Stuck> {
        // If it went just now, the next run looks again.
        let Some(bytes) = self.with.archive.get(part).await? else {
            return Ok(());
        };
        let name = format!("{}{part}", self.folder);
        let mut nonce = [0; NONCE_BYTES];
        self.tools.entropy.fill(&mut nonce);
        let sealed = close_part(self.tools.root, &name, &bytes, nonce);
        // It can be large, and both would be kept until it has arrived.
        drop(bytes);
        let sealed = sealed.map_err(|_| Stuck::Broken)?;
        let locked_until = after(self.tools.clock.now(), LOCKED_FOR);
        let added = self.tools.ledger.add(&name, &sealed, locked_until).await?;
        drop(sealed);
        // The answer to an earlier try was lost, or somebody else took the name.
        if added == Added::Taken && !self.is_ours(&name).await? {
            return Err(self.clear(name).await);
        }
        Ok(())
    }

    /// Also from one that was marked, as after a rebuild to a moment before it was removed.
    async fn bring_back(&self, part: &str, was_read: bool) -> Result<(), Stuck> {
        let (store, archive) = (self.with.store, self.with.archive);
        // It may have come since the bucket was looked through.
        if archive.get(part).await?.is_some() {
            return Ok(());
        }
        let found = self.find(part).await?;
        if !is_wanted(store, part)? {
            return Ok(());
        }
        let Some(bytes) = found else {
            return if was_read {
                Ok(())
            } else {
                Err(Stuck::Service(trouble("files.lost", part)))
            };
        };
        let put = archive.put(part, bytes).await;
        // Whoever removed it just now would otherwise have it back, also if only the answer was lost.
        if !is_wanted(store, part)? {
            archive.remove(part).await?;
        }
        Ok(put?)
    }

    /// The oldest writing that opens, because somebody else may have written a later one.
    async fn find(&self, part: &str) -> Result<Option<Vec<u8>>, Stuck> {
        let name = format!("{}{part}", self.folder);
        let writings = self.tools.ledger.writings_after(&name, None).await?;
        for writing in writings.iter().filter(|writing| writing.name == name) {
            let sealed = self.tools.ledger.read_writing(writing).await?;
            let opened = sealed.and_then(|sealed| open_part(self.tools.root, &name, &sealed).ok());
            if opened.is_some() {
                return Ok(opened);
            }
        }
        Ok(None)
    }

    /// What was removed, or belonged to a client who was deleted.
    async fn mark(&self, parts: Vec<&String>, care: &Care) -> Result<(), Stuck> {
        if parts.is_empty() || care.failed.is_some() || self.is_shared(care).await? {
            return Ok(());
        }
        let names = parts.iter().map(|part| format!("{}{part}", self.folder));
        let names: Vec<_> = names.collect();
        for some in names.chunks(MARKED_AT_ONCE) {
            self.tools.ledger.replaced(some).await?;
        }
        Ok(())
    }

    /// Whether another database wrote there within a month. If it has our company in it, as in a
    /// rehearsal of a rebuild, it needs files that this one does not know.
    async fn is_shared(&self, care: &Care) -> Result<bool, ServiceFault> {
        let silent_since = after(self.tools.clock.now(), SILENT_FOR);
        let mut last: Option<String> = None;
        while let Some(other) = self.next_generation(last.as_deref()).await? {
            if other != care.generation
                && !care.before.contains(&other)
                && has_later_file(self.tools.ledger, &other, silent_since).await?
            {
                return Ok(true);
            }
            last = Some(format!("{other}/~"));
        }
        Ok(false)
    }

    async fn next_generation(
        &self,
        after: Option<&str>,
    ) -> Result<Option<Id<Generation>>, ServiceFault> {
        let names = self.tools.ledger.names_after("gen_", after).await?;
        Ok(names.iter().find_map(|name| generation_of(name)))
    }

    /// They are needed for as long as they are here, so their locks must not run out. `false` if
    /// there is more to lock.
    async fn lock(
        &self,
        care: &mut Care,
        (until, troubles): (Timestamp, &mut Vec<Stuck>),
    ) -> Result<bool, Stuck> {
        let now = self.tools.clock.now();
        if care
            .files_locked_at
            .is_some_and(|last| now < after(last, LOCK_AGAIN))
        {
            return Ok(true);
        }
        let twice = self.written_twice().await?;
        loop {
            let last = care.files_locked_after.as_deref();
            let names = self.tools.ledger.names_after(self.folder, last).await?;
            if names.is_empty() {
                care.files_locked_after = None;
                care.files_locked_at = Some(now);
                return Ok(true);
            }
            for some in names.chunks(AT_ONCE) {
                troubles.extend(self.lock_some(some, &twice).await?);
                care.files_locked_after = some.last().cloned();
                self.tools.book.keep_care(care)?;
            }
            if self.tools.clock.now() >= until {
                return Ok(false);
            }
        }
    }

    /// But for those that are not ours. Answers what is wrong with them.
    async fn lock_some(&self, names: &[String], twice: &Names) -> Result<Vec<Stuck>, Stuck> {
        let (mut good, mut troubles) = (Vec::new(), Vec::new());
        for name in names {
            if !twice.contains(name) || self.is_ours(name).await? {
                good.push(name.clone());
            } else {
                troubles.push(self.clear(name.clone()).await);
            }
        }
        lock_all(self.tools, &good).await?;
        Ok(troubles)
    }

    /// The names with more than one writing. Somebody may have marked the good one and written
    /// another over it, and the good one goes after 90 days.
    async fn written_twice(&self) -> Result<Names, ServiceFault> {
        let (mut twice, mut last) = (BTreeSet::new(), None::<String>);
        loop {
            let ledger = self.tools.ledger;
            let writings = ledger.writings_after(self.folder, last.as_deref()).await?;
            let Some(end) = writings.last() else {
                return Ok(twice);
            };
            last = Some(end.name.clone());
            let pairs = writings.iter().zip(writings.iter().skip(1));
            let same = pairs.filter(|(one, next)| one.name == next.name);
            twice.extend(same.map(|(one, _)| one.name.clone()));
        }
    }

    async fn is_ours(&self, name: &str) -> Result<bool, ServiceFault> {
        let sealed = self.tools.ledger.get(name).await?;
        Ok(sealed.is_none_or(|sealed| open_part(self.tools.root, name, &sealed).is_ok()))
    }

    /// Makes room for the good one, which the next run sends. Answers what a person has to know.
    async fn clear(&self, name: String) -> Stuck {
        let part = name.strip_prefix(self.folder).unwrap_or(&name);
        let found = trouble("files.not_ours", part);
        match self.tools.ledger.replaced(&[name]).await {
            Ok(()) => Stuck::Service(found),
            Err(fault) => Stuck::Service(fault),
        }
    }
}

/// The log names the file, because a person has to look at it.
fn trouble(step: &'static str, part: &str) -> ServiceFault {
    ServiceFault {
        service: Service::Files,
        step: Step(step),
        kind: FaultKind::NotFound,
        status: None,
        code: SafeCode::read(&part.replace('/', ":")),
        retry_after: None,
    }
}
