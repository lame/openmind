//! Passing over what an old system still says of a client who was erased here.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use jiff::Timestamp;
use openmind_core::id::{Id, Import, Merchant, Person};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::ImportState;
use openmind_core::import::record::Record;
use openmind_core::import::{ImportPart, ImportSource};
use openmind_core::keys::RootKey;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::imports::{ImportRow, Outside, StagedRow};
use openmind_ports::repos::jobs::JobName;

use super::round::Round;
use crate::erasing::{address_mark, client_mark, email_mark};
use crate::form::LONGEST_NAME;
use crate::pieces::{Pieces, at_once, room, walk};

/// The row of one client takes as long as so many sessions with their bookings, because of its hashes.
const ONE_CLIENT: u32 = 4;

/// What the old system's text calls the source.
fn source_word(source: ImportSource) -> &'static str {
    match source {
        ImportSource::Mindbody => "mindbody",
        ImportSource::Arketa => "arketa",
        ImportSource::Csv => "csv",
        ImportSource::Openmind => "openmind",
    }
}

/// The given name as the import keeps it.
fn given_name(record: &Record) -> String {
    let name = match record.text(Field::GivenName) {
        Some(given) => given.to_owned(),
        None => record
            .text(Field::FullName)
            .and_then(|full| full.split_whitespace().next())
            .unwrap_or_default()
            .to_owned(),
    };
    name.chars().take(LONGEST_NAME).collect()
}

struct Marks<'a> {
    repos: &'a dyn Repos,
    root: &'a RootKey,
    import: &'a Id<Import>,
    merchant: &'a Id<Merchant>,
    source: &'a str,
    by_mark: &'a RefCell<BTreeMap<String, Id<Person>>>,
}

impl<'a> Marks<'a> {
    fn of(
        import: &'a ImportRow,
        (repos, root): (&'a dyn Repos, &'a RootKey),
        by_mark: &'a RefCell<BTreeMap<String, Id<Person>>>,
    ) -> Self {
        Self {
            repos,
            root,
            import: &import.id,
            merchant: &import.merchant,
            source: source_word(import.source),
            by_mark,
        }
    }

    /// Forgets the client of a people row, if they were erased.
    fn forget(&self, row: &StagedRow) -> Result<(), DbFault> {
        let Some(person) = self.people(&row.record)? else {
            return Ok(());
        };
        let erasing = self.repos.erasing();
        erasing.forget_client(self.import, &person, &row.outside_id)
    }

    fn find(&self, mark: &str) -> Option<Id<Person>> {
        self.by_mark.borrow().get(mark).cloned()
    }

    fn has_people_row(&self, who: &str) -> Result<bool, DbFault> {
        let imports = self.repos.imports();
        let by_id = imports.find(self.import, ImportPart::People, Outside::Id(who))?;
        if !by_id.is_empty() {
            return Ok(true);
        }
        let by_name = imports.find(self.import, ImportPart::People, Outside::OtherName(who))?;
        Ok(!by_name.is_empty())
    }

    /// Someone who is a client here today with the same email and given name came back.
    fn came_back(&self, record: &Record, given: &str) -> Result<bool, DbFault> {
        let Some(email) = record.email() else {
            return Ok(false);
        };
        let target = given.trim().to_lowercase();
        if target.is_empty() {
            return Ok(false);
        }
        for (person, _) in self.repos.imports().who_has(&email)? {
            let Some(row) = self.repos.directory().get(&person)? else {
                continue;
            };
            if row.details.name.given.trim().to_lowercase() == target {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether an import linked this client to someone who is not erased, such as one who came back.
    fn is_linked(&self, outside_id: &str) -> Result<bool, DbFault> {
        let imports = self.repos.imports();
        let rows = imports.find(self.import, ImportPart::People, Outside::Id(outside_id))?;
        let erased = self.repos.erasing().erased_people()?;
        let mut ours = rows
            .iter()
            .filter_map(|row| row.our_id.as_deref()?.parse().ok());
        Ok(ours.any(|person: Id<Person>| !erased.contains(&person)))
    }

    fn by_address(&self, record: &Record, given: &str) -> Option<Id<Person>> {
        let email = record
            .email()
            .and_then(|email| address_mark(self.root, email.as_str(), given))
            .and_then(|mark| self.find(&mark));
        if email.is_some() {
            return email;
        }
        record
            .phone()
            .and_then(|phone| address_mark(self.root, phone.as_str(), given))
            .and_then(|mark| self.find(&mark))
    }

    /// The erased person that a people row stands for, if one.
    fn people(&self, record: &Record) -> Result<Option<Id<Person>>, DbFault> {
        let outside_id = record.outside_id(ImportPart::People);
        let mark = client_mark(self.root, self.merchant, self.source, &outside_id);
        let given = given_name(record);
        let by_id = self.find(&mark);
        let by_address = match by_id {
            Some(_) => None,
            None => self.by_address(record, &given),
        };
        let (person, only_by_address) = match (by_id, by_address) {
            (Some(person), _) => (person, false),
            (None, Some(person)) => (person, true),
            (None, None) => return Ok(None),
        };
        if self.is_linked(&outside_id)? || self.came_back(record, &given)? {
            return Ok(None);
        }
        if only_by_address {
            self.repos.erasing().add_mark(&person, &mark)?;
            // The note gets the new mark too. Any time that is over means now.
            let jobs = self.repos.jobs();
            jobs.hurry(JobName::NoteErased, Timestamp::UNIX_EPOCH)?;
            self.by_mark.borrow_mut().insert(mark, person.clone());
        }
        Ok(Some(person))
    }

    fn who(&self, who: &str) -> Result<bool, DbFault> {
        let by_source = client_mark(self.root, self.merchant, self.source, who);
        let by_email = email_mark(self.root, who);
        let is_marked = self.find(&by_source).is_some() || self.find(&by_email).is_some();
        Ok(is_marked && !self.has_people_row(who)?)
    }

    fn is_erased(&self, part: ImportPart, record: &Record) -> Result<bool, DbFault> {
        if part == ImportPart::People {
            return Ok(self.people(record)?.is_some());
        }
        let Some(who) = record.who(part) else {
            return Ok(false);
        };
        self.who(who)
    }
}

/// Whether a row of an import is about someone who was erased.
pub(super) fn is_erased(
    part: ImportPart,
    record: &Record,
    round: &Round<'_>,
) -> Result<bool, DbFault> {
    if round.erased.borrow().is_empty() {
        return Ok(false);
    }
    let with = (round.repos, &round.ask.secrets.root);
    let marks = Marks::of(round.import, with, &round.erased);
    marks.is_erased(part, record)
}

/// Whether a notice names someone who was erased.
pub(super) fn is_notice_erased(
    person: Option<&str>,
    import: &ImportRow,
    repos: &dyn Repos,
    root: &RootKey,
) -> Result<bool, DbFault> {
    let Some(who) = person else {
        return Ok(false);
    };
    let found = repos.erasing().marks()?;
    if found.is_empty() {
        return Ok(false);
    }
    let marks = RefCell::new(found);
    Marks::of(import, (repos, root), &marks).who(who)
}

/// Rows of clients in imports, by their numbers there.
#[derive(Default)]
pub(crate) struct StagedOf {
    rows: Vec<(ImportRow, String)>,
    /// How many imports were read to their end, and where the next part of this one begins.
    read: usize,
    after: String,
}

impl StagedOf {
    /// Forgets those who are erased now.
    pub fn forget(&self, repos: &dyn Repos, root: &RootKey) -> Result<(), DbFault> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let by_mark = RefCell::new(repos.erasing().marks()?);
        for (import, outside_id) in &self.rows {
            let marks = Marks::of(import, (repos, root), &by_mark);
            let name = Outside::Id(outside_id);
            for row in repos.imports().find(&import.id, ImportPart::People, name)? {
                marks.forget(&row)?;
            }
        }
        Ok(())
    }
}

/// Looks for the rows that hashes stand for which are not written yet.
pub(crate) struct StagedClient<'a> {
    pub repos: &'a dyn Repos,
    pub root: &'a RootKey,
    pub marks: &'a [String],
}

impl StagedClient<'_> {
    fn step(
        &self,
        imports: &[ImportRow],
        so_far: &mut StagedOf,
        most: u32,
    ) -> Result<bool, DbFault> {
        let Some(import) = imports.get(so_far.read) else {
            return Ok(false);
        };
        let rows = self.repos.imports();
        let found = if is_worked_on(import) {
            rows.people_after(&import.id, &so_far.after, most)?
        } else {
            Vec::new()
        };
        for row in &found {
            let all = marks_of(self.root, import, &row.record);
            if all.iter().any(|mark| self.marks.contains(mark)) {
                so_far.rows.push((import.clone(), row.outside_id.clone()));
            }
        }
        if let Some(last) = found.last() {
            so_far.after.clone_from(&last.outside_id);
        } else {
            so_far.read = so_far.read.saturating_add(1);
            so_far.after.clear();
        }
        Ok(true)
    }

    pub fn find(
        &self,
        imports: &[ImportRow],
        pieces: Option<&Pieces>,
        name: &str,
    ) -> Result<Rc<StagedOf>, DbFault> {
        let most = (at_once(pieces) / ONE_CLIENT).max(1);
        walk(pieces, name, |so_far: &mut StagedOf| {
            room(pieces, at_once(pieces))?;
            self.step(imports, so_far, most)
        })
    }
}

fn is_worked_on(import: &ImportRow) -> bool {
    match import.state {
        ImportState::Moved | ImportState::Undone => false,
        ImportState::Open | ImportState::Applied => true,
    }
}

/// Every hash that may stand for the client of a people row.
fn marks_of(root: &RootKey, import: &ImportRow, record: &Record) -> Vec<String> {
    let given = given_name(record);
    let outside_id = record.outside_id(ImportPart::People);
    let number = client_mark(
        root,
        &import.merchant,
        source_word(import.source),
        &outside_id,
    );
    let email = record.email();
    let email = email.and_then(|email| address_mark(root, email.as_str(), &given));
    let phone = record.phone();
    let phone = phone.and_then(|phone| address_mark(root, phone.as_str(), &given));
    [Some(number), email, phone].into_iter().flatten().collect()
}

/// Forgets what imports that are still worked on hold of clients who were erased.
pub(crate) fn forget_staged(repos: &dyn Repos, root: &RootKey) -> Result<(), DbFault> {
    let found = repos.erasing().marks()?;
    if found.is_empty() {
        return Ok(());
    }
    let marks = RefCell::new(found);
    let imports = repos.imports().all()?;
    for import in imports.iter().filter(|import| is_worked_on(import)) {
        let marks = Marks::of(import, (repos, root), &marks);
        for row in repos.imports().people_rows(&import.id)? {
            marks.forget(&row)?;
        }
    }
    Ok(())
}
