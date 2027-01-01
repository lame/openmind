//! The files that someone brings: taking them in, and saying what they are about.

use std::num::NonZeroU32;

use jiff::SignedDuration;
use openmind_contract::imports::{ImportFileStarted, SetImportFile, StartImportFile};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::Need;
use openmind_core::id::{Id, StoredFile};
use openmind_core::import::ImportPart;
use openmind_core::import::columns::{header_of, lacking};
use openmind_core::import::csv::Rest;
use openmind_core::import::plan::{Layout, read_head};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::files::Files;
use openmind_ports::repos::imports::ImportFileRow;
use openmind_ports::repos::{Repos, Store};

use super::sealed::Sealed;
use super::{note, runs_it, waiting};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Stop};
use crate::actions::Outcome;
use crate::card_accounts::takes_cards;
use crate::form::Form;
use crate::marketing::clips::change;
use crate::marketing::media::outcome;
use crate::parts::Parts;
use crate::run::allow;

/// Where the parts of a file come in. They are no JSON, so this is no action.
pub const PART_ADDRESS: &str = "/api/v1/imports/files/part";
/// The start of a file is in its first part, and the job reads two of them at most in one step.
pub const PART: NonZeroU32 = NonZeroU32::new(1024 * 1024).unwrap();
const LARGEST_FILE: u32 = 2_000_000_000;
const LONGEST_FILE_NAME: usize = 200;
const MOST_FILES: usize = 100;
const KEEP_TRYING: SignedDuration = SignedDuration::from_hours(24 * 30);

pub(crate) const PART_FACTS: Facts = Facts {
    name: "send_import_part",
    path: PART_ADDRESS,
    title: "Send a part of a file",
    description: "Takes in the next part of a file for an import.",
    from: CalledFrom::OwnPages,
    scope: None,
};

pub(super) fn parts(file: &ImportFileRow) -> Result<Parts, DbFault> {
    let column = "part_bytes";
    Ok(Parts {
        file: file.id.clone(),
        bytes: file.bytes,
        part_bytes: NonZeroU32::new(file.part_bytes).ok_or(DbFault::Corrupt { column })?,
    })
}

fn count(file: &ImportFileRow) -> u32 {
    file.bytes.div_ceil(file.part_bytes.max(1))
}

pub(super) fn is_complete(file: &ImportFileRow) -> bool {
    file.parts_here >= count(file)
}

impl Command for StartImportFile {
    type Done = ImportFileStarted;
    const FACTS: Facts = Facts {
        name: "start_import_file",
        path: "/api/v1/imports/files/start",
        title: "Add a file to an import",
        description: "Begins to take in a CSV file. Says in how many parts to send it, one after the other.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            name: "clients.csv".to_owned(),
            bytes: 4_000_000,
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ImportFileStarted, Stop> {
        let import = waiting(&self.import_id, repos)?;
        let mut form = Form::default();
        let name = form.text("name", &self.name, LONGEST_FILE_NAME);
        form.check("bytes", (1..=LARGEST_FILE).contains(&self.bytes));
        form.finish()?;
        if repos.imports().files(&import.id)?.len() >= MOST_FILES {
            return Err(ProblemCode::DailyLimit.into());
        }
        let file = ImportFileRow {
            id: ask.new_id()?,
            import: import.id,
            name,
            bytes: self.bytes,
            part_bytes: PART.get(),
            parts_here: 0,
            layout: None,
            head: None,
            read_in: None,
            rows_read: 0,
            added_at: ask.now,
        };
        repos.imports().put_file(&file)?;
        Ok(ImportFileStarted {
            part_bytes: file.part_bytes,
            parts: count(&file),
            file_id: file.id,
        })
    }
}

fn known(id: &Id<StoredFile>, repos: &dyn Repos) -> Result<ImportFileRow, Stop> {
    let file = repos.imports().file(id)?;
    Ok(file.ok_or(ProblemCode::NotFound)?)
}

/// Takes in the next part. The same one again does no harm.
pub async fn take_part(
    (store, files): (&dyn Store, &dyn Files),
    ask: &Ask<'_>,
    (file_id, number): (&str, &str),
    bytes: Vec<u8>,
) -> Outcome {
    let taken = async {
        allow(ask, &PART_FACTS, &runs_it())?;
        let id = file_id.parse().map_err(|_| ProblemCode::NotFound)?;
        let number: u32 = number.parse().map_err(|_| ProblemCode::NotFound)?;
        let file = change(store, |repos| {
            let file = known(&id, repos)?;
            waiting(&file.import, repos)?;
            Ok(file)
        })?;
        if number < file.parts_here {
            return Ok(Done {});
        }
        let parts = parts(&file)?;
        let length = u32::try_from(bytes.len()).ok();
        if number != file.parts_here || parts.length(number) != length {
            return Err(Refusal::fields(&[("part", FieldCode::WrongForm)]).into());
        }
        let rest = if count(&file) > 1 {
            Rest::Follows
        } else {
            Rest::None
        };
        // Without a head, the screen says that it is no file we can read.
        let head = (number == 0).then(|| read_head(&bytes, rest).ok());
        parts.put(&Sealed::new(files, ask), number, bytes).await?;
        change(store, |repos| {
            let mut file = known(&id, repos)?;
            if file.parts_here == number {
                file.parts_here = number.saturating_add(1);
                file.head = head.clone().unwrap_or(file.head);
                repos.imports().put_file(&file)?;
            }
            if is_complete(&file) {
                note(&file.import, repos, ask)?;
            }
            Ok(Done {})
        })
    };
    outcome(taken.await, ask)
}

/// Deletes its bytes, soon.
pub(crate) fn remove(
    file: &ImportFileRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!("delete_file:{}", file.id),
        lane: format!("file:{}", file.id),
        effect: Effect::DeleteFile {
            parts: count(file),
            file: file.id.clone(),
        },
        merchant: None,
        run_after: ask.now,
        give_up_at: after(ask.now, KEEP_TRYING),
    };
    repos.effects().add(&effect, ask.now)?;
    repos.imports().remove_file(&file.id)
}

/// Whether a file can be read like this, and if not, which fields still need a column.
fn check_layout(layout: &Layout, file: &ImportFileRow) -> Result<(), Refusal> {
    let width = file.head.as_ref().map_or(0, |head| head.headers.len());
    let mut columns = layout.columns.values();
    let fits = columns.all(|column| *column < width);
    if !fits {
        return Err(Refusal::wrong("layout"));
    }
    let lacking = lacking(layout.part, &layout.columns);
    if lacking.is_empty() {
        return Ok(());
    }
    let missing: Vec<_> = lacking.into_iter().map(header_of).collect();
    let missing = missing
        .iter()
        .map(|name| (name.as_str(), FieldCode::Missing));
    Err(Refusal::fields(&missing.collect::<Vec<_>>()))
}

impl Command for SetImportFile {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_import_file",
        path: "/api/v1/imports/files/set",
        title: "Say what a file is about",
        description: "Says what the rows of a file are, which column holds what, and how days and amounts are written. Without that, the file is taken away.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            file_id: Id::example(1),
            layout: None,
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let file = known(&self.file_id, repos)?;
        let import = waiting(&file.import, repos)?;
        if file.read_in.is_some() {
            return Err(ProblemCode::NotOpen.into());
        }
        match &self.layout {
            None => remove(&file, repos, ask)?,
            Some(layout) => {
                check_layout(layout, &file)?;
                let is_cards = layout.part == ImportPart::SavedCards;
                if is_cards && !takes_cards(&import.merchant, repos)? {
                    return Err(ProblemCode::NoCards.into());
                }
                repos.imports().put_file(&ImportFileRow {
                    layout: Some(layout.clone()),
                    ..file
                })?;
            }
        }
        note(&import.id, repos, ask)?;
        Ok(Done {})
    }
}
