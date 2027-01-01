//! A sealed note in the bucket for each person who was erased. A database that is lost cannot say
//! who they were, but the bucket can.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, Person};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::sign_in::after;
use openmind_ports::backups::Archive;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Ending;
use openmind_ports::repos::erasing::{Erasure, PersonErasure};
use openmind_ports::service::ServiceFault;
use serde::{Deserialize, Serialize};

use crate::action::Ask;
use crate::backups::{Stuck, Tools};
use crate::imports::erased::forget_staged;

const FOLDER: &str = "erasures/";
const ERASED: &str = "Erased client";
const UNKEPT_AT_ONCE: u32 = 20;
const SOON: SignedDuration = SignedDuration::from_secs(10);
const DAY: SignedDuration = SignedDuration::from_hours(24);

#[derive(Serialize, Deserialize)]
struct Note {
    called: String,
    at: Timestamp,
    marks: Vec<String>,
}

fn name(person: &Id<Person>) -> String {
    format!("{FOLDER}{person}")
}

/// Writes the notes of those whose note is not kept yet, at most twenty at once. Answers when to
/// look again.
pub(crate) async fn keep(tools: Tools<'_>, ask: &Ask<'_>) -> Result<Timestamp, Stuck> {
    let rows = crate::backups::look(tools.store, |repos| repos.erasing().unkept(UNKEPT_AT_ONCE))?;
    for (person, erasure) in rows {
        let name = name(&person);
        let note = Note {
            called: erasure.called,
            at: erasure.now,
            marks: erasure.marks,
        };
        let plain = serde_json::to_vec(&note).map_err(|_| Stuck::Broken)?;
        let sealed = ask
            .secrets
            .root
            .seal_bytes(Purpose::Erased, &name, &plain, ask.random())
            .map_err(|_| Stuck::Broken)?;
        tools.archive.put(&name, sealed).await?;
        let marks = u32::try_from(note.marks.len()).map_err(|_| Stuck::Db(DbFault::TooLarge))?;
        tools.store.change(&mut |repos| {
            repos.erasing().kept(&person, marks, ask.now)?;
            Ok(Ending::Keep)
        })?;
    }
    // More than twenty, or someone who got another mark meanwhile.
    let left = crate::backups::look(tools.store, |repos| repos.erasing().unkept(1))?;
    Ok(after(ask.now, if left.is_empty() { DAY } else { SOON }))
}

/// Whether we wrote it about this person.
pub(crate) fn is_note(root: &RootKey, name: &str, bytes: &[u8]) -> bool {
    let plain = root.open_bytes(Purpose::Erased, name, bytes);
    plain.is_ok_and(|plain| serde_json::from_slice::<Note>(&plain).is_ok())
}

/// Every note in the bucket, but for those who are `known`. One that does not open still says who,
/// and stands as erased.
pub(crate) async fn read(
    (archive, root): (&dyn Archive, &RootKey),
    known: &BTreeSet<Id<Person>>,
    now: Timestamp,
) -> Result<Vec<PersonErasure>, ServiceFault> {
    let names = archive.names(FOLDER).await?;
    let mut found = Vec::new();
    for name in names {
        let Some(text) = name.strip_prefix(FOLDER) else {
            continue;
        };
        let Ok(person) = text.parse::<Id<Person>>() else {
            continue;
        };
        if known.contains(&person) {
            continue;
        }
        let bytes = archive.get(&name).await?.unwrap_or_default();
        let plain = root.open_bytes(Purpose::Erased, &name, &bytes).ok();
        let note = plain.and_then(|plain| serde_json::from_slice::<Note>(&plain).ok());
        let erasure = match note {
            Some(note) => Erasure {
                called: note.called,
                now: note.at,
                marks: note.marks,
            },
            None => Erasure {
                called: ERASED.to_owned(),
                now,
                marks: Vec::new(),
            },
        };
        found.push((person, erasure));
    }
    found.sort_by(|(one, _), (other, _)| one.as_str().cmp(other.as_str()));
    Ok(found)
}

/// Notes that the bucket has and the table of erasures lacks, written into the table.
pub(crate) async fn put_back(tools: Tools<'_>, ask: &Ask<'_>) -> Result<(), Stuck> {
    let known = crate::backups::look(tools.store, |repos| repos.erasing().erased_people())?;
    let missing = read((tools.archive, &ask.secrets.root), &known, ask.now).await?;
    tools.store.change(&mut |repos| {
        repos.erasing().again(&missing, ask.now)?;
        forget_staged(repos, &ask.secrets.root)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}
