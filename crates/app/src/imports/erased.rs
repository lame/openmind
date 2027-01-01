//! Passing over what an old system still says of a client who was erased here.

use std::cell::RefCell;
use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Id, Import, Merchant, Person};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::ImportState;
use openmind_core::import::record::Record;
use openmind_core::import::{ImportPart, ImportSource};
use openmind_core::keys::RootKey;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::imports::{ImportRow, Outside};
use openmind_ports::repos::jobs::JobName;

use super::round::Round;
use crate::erasing::{address_mark, client_mark, email_mark};
use crate::form::LONGEST_NAME;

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

impl Marks<'_> {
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
    let marks = Marks {
        repos: round.repos,
        root: &round.ask.secrets.root,
        import: &round.import.id,
        merchant: &round.import.merchant,
        source: source_word(round.import.source),
        by_mark: &round.erased,
    };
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
    let marks = Marks {
        repos,
        root,
        import: &import.id,
        merchant: &import.merchant,
        source: source_word(import.source),
        by_mark: &marks,
    };
    marks.who(who)
}

/// Forgets what imports that are still worked on hold of clients who were erased.
pub(crate) fn forget_staged(repos: &dyn Repos, root: &RootKey) -> Result<(), DbFault> {
    let found = repos.erasing().marks()?;
    if found.is_empty() {
        return Ok(());
    }
    let marks = RefCell::new(found);
    for import in repos.imports().all()? {
        match import.state {
            ImportState::Moved | ImportState::Undone => continue,
            ImportState::Open | ImportState::Applied => {}
        }
        let marks = Marks {
            repos,
            root,
            import: &import.id,
            merchant: &import.merchant,
            source: source_word(import.source),
            by_mark: &marks,
        };
        for row in repos.imports().people_rows(&import.id)? {
            let Some(person) = marks.people(&row.record)? else {
                continue;
            };
            repos
                .erasing()
                .forget_client(&import.id, &person, &row.outside_id)?;
        }
    }
    Ok(())
}
