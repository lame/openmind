//! Clients, as they come over: what the old system says is taken, unless staff changed it here too.

use jiff::SignedDuration;
use openmind_core::consent::{Consent, ConsentState, Evidence, staff_may_note};
use openmind_core::id::{Id, Person, Tag};
use openmind_core::import::columns::Field;
use openmind_core::import::matching::{Merged, merge};
use openmind_core::import::record::Record;
use openmind_core::import::{Trouble, TroubleKind};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::directory::{
    ContactRow, Details, DirectoryRow, Presence, Reach, Written,
};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::tags::TagRow;

use super::round::{Looked, Round};
use crate::form::LONGEST_NAME;

/// Of tags that the import makes. Staff can change it.
const TAG_COLOR: &str = "#8a8a8a";
const MOST_TAGS: usize = 20;

fn short(record: &Record, field: Field) -> String {
    let text = record.text(field).unwrap_or_default();
    text.chars().take(LONGEST_NAME).collect()
}

fn details(record: &Record) -> Details {
    Details {
        name: PersonName {
            given: short(record, Field::GivenName),
            family: short(record, Field::FamilyName),
        },
        pronouns: String::new(),
        born_on: record.day(Field::BornOn),
        locale: None,
    }
}

/// What to keep of one value, and a note if both systems changed it.
fn merged<T: PartialEq>(
    field: Field,
    (before, theirs, ours): (T, T, T),
    notes: &mut Vec<Trouble>,
) -> T {
    match merge(&before, &theirs, &ours) {
        Merged::Keep => ours,
        Merged::Take => theirs,
        Merged::Ask => {
            notes.push(Trouble::of(TroubleKind::ChangedHere, field));
            ours
        }
    }
}

/// Makes a client who is not here yet. Of those who share an address, the one who was added first
/// signs in with it, so each comes a moment after the one before.
pub(super) fn make(record: &Record, round: &Round<'_>) -> Looked<Id<Person>> {
    let person: Id<Person> = round.ask.new_id()?;
    let mut added_at = round.ask.now;
    if let Some(email) = record.email() {
        let last = round.repos.imports().last_with(&email)?;
        let next = last.map(|last| after(last, SignedDuration::from_millis(1)));
        added_at = next.map_or(added_at, |next| next.max(added_at));
    }
    let directory = round.repos.directory();
    directory.add(&person, &details(record), added_at)?;
    Ok(person)
}

/// Brings a client to what the old system says now. `before` is what it said the last time, and is
/// empty for someone who was here before the import.
pub(super) fn update(
    person: &Id<Person>,
    (before, record): (&Record, &Record),
    round: &Round<'_>,
) -> Looked<Vec<Trouble>> {
    let mut notes = Vec::new();
    let known = round.repos.directory().get(person)?;
    let known = known.ok_or(Trouble::unknown(Field::PersonId))?;
    let new = Details {
        name: PersonName {
            given: merged(
                Field::GivenName,
                (
                    short(before, Field::GivenName),
                    short(record, Field::GivenName),
                    known.details.name.given.clone(),
                ),
                &mut notes,
            ),
            family: merged(
                Field::FamilyName,
                (
                    short(before, Field::FamilyName),
                    short(record, Field::FamilyName),
                    known.details.name.family.clone(),
                ),
                &mut notes,
            ),
        },
        born_on: merged(
            Field::BornOn,
            (
                before.day(Field::BornOn),
                record.day(Field::BornOn),
                known.details.born_on,
            ),
            &mut notes,
        ),
        ..known.details.clone()
    };
    if new != known.details {
        let row = DirectoryRow {
            details: new,
            ..known
        };
        // Nobody else writes meanwhile: it was read in the same transaction.
        round.repos.directory().change(&row, round.ask.now)?;
    }
    reach(person, Field::Email, (before, record), &mut notes, round)?;
    reach(person, Field::Phone, (before, record), &mut notes, round)?;
    agree(person, (before, record), &mut notes, round)?;
    give_tags(person, record, round)?;
    Ok(notes)
}

/// Whoever is a client there is one here, so what they have there is not hidden with them.
pub(super) fn bring_back(person: &Id<Person>, round: &Round<'_>) -> Result<(), DbFault> {
    let directory = round.repos.directory();
    let known = directory.get(person)?;
    if known.is_some_and(|known| known.presence == Presence::Archived) {
        directory.set_presence(person, Presence::Active, round.ask.now)?;
    }
    Ok(())
}

fn reach_in(record: &Record, field: Field) -> Option<Reach> {
    if field == Field::Email {
        record.email().map(Reach::Email)
    } else {
        record.phone().map(Reach::Phone)
    }
}

/// How they are reached. An address that we had already stays next to a new one.
fn reach(
    person: &Id<Person>,
    field: Field,
    (before, record): (&Record, &Record),
    notes: &mut Vec<Trouble>,
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let (old, new) = (reach_in(before, field), reach_in(record, field));
    if old == new {
        return Ok(());
    }
    let directory = round.repos.directory();
    let contacts = directory.contacts(person)?;
    let has = |reach: &Reach| contacts.iter().find(|one| one.reach == *reach);
    if !round.repos.people().roles(person)?.is_empty() {
        // Only who gives roles changes how someone who works here is reached.
        if new.as_ref().is_some_and(|new| has(new).is_none()) {
            notes.push(Trouble::of(TroubleKind::ChangedHere, field));
        }
        return Ok(());
    }
    match (old.as_ref(), old.as_ref().and_then(has)) {
        // Whoever signs in with it keeps it.
        (Some(_), Some(one)) if !one.signs_in => directory.remove_contact(person, one)?,
        (Some(_), None | Some(ContactRow { .. })) => {
            notes.push(Trouble::of(TroubleKind::ChangedHere, field));
        }
        (None, _) => {}
    }
    // One that changed over there since is like one that staff changed here.
    let written = if *before == Record::default() {
        Written::WithRecord
    } else {
        Written::Later
    };
    match new {
        Some(new) if has(&new).is_none() => {
            directory.add_contact(person, &round.ask.new_id()?, &new, written)
        }
        Some(_) | None => Ok(()),
    }
}

/// Whether they agreed to get news. An answer that is not clear stays unknown, which means no.
fn agree(
    person: &Id<Person>,
    (before, record): (&Record, &Record),
    notes: &mut Vec<Trouble>,
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let Some(yes) = record.is_yes(Field::Marketing) else {
        return Ok(());
    };
    if before.is_yes(Field::Marketing) == Some(yes) {
        return Ok(());
    }
    let state = if yes {
        ConsentState::Granted
    } else {
        ConsentState::Refused
    };
    let consents = round.repos.consents();
    let now = consents.marketing_email(person)?;
    let is_ours = now.is_some_and(|now| now.evidence != Evidence::Import && now.state != state);
    if is_ours || staff_may_note(now.as_ref(), state).is_err() {
        notes.push(Trouble::of(TroubleKind::ChangedHere, Field::Marketing));
        return Ok(());
    }
    if now.is_some_and(|now| now.state == state) {
        return Ok(());
    }
    let consent = Consent {
        state,
        evidence: Evidence::Import,
        at: round.ask.now,
    };
    consents.set_marketing_email(person, &consent)
}

/// Tags are only ever added: which ones to take away, staff know better.
fn give_tags(person: &Id<Person>, record: &Record, round: &Round<'_>) -> Result<(), DbFault> {
    let names = record.text(Field::Tags).unwrap_or_default();
    let names = names.split([',', ';', '|']).map(str::trim);
    for name in names.filter(|name| !name.is_empty()).take(MOST_TAGS) {
        let tag = tag(name, round)?;
        let by = &round.import.started_by;
        round.repos.tags().give(person, &tag, by, round.ask.now)?;
    }
    Ok(())
}

fn tag(name: &str, round: &Round<'_>) -> Result<Id<Tag>, DbFault> {
    let name: String = name.chars().take(LONGEST_NAME).collect();
    let mut tags = round.repos.tags().all()?.into_iter();
    if let Some(tag) = tags.find(|tag| tag.name.eq_ignore_ascii_case(&name)) {
        return Ok(tag.id);
    }
    let new = TagRow {
        id: round.ask.new_id()?,
        name,
        color: TAG_COLOR.to_owned(),
    };
    round.repos.tags().add(&new)?;
    Ok(new.id)
}
