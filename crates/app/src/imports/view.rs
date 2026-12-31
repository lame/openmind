//! What a person sees of an import.

use std::collections::BTreeMap;

use openmind_contract::imports::{
    GetImport, ImportBusy, ImportCards, ImportField, ImportFileInfo, ImportInfo, ImportName,
    ImportRowInfo, ImportRows, ImportTemplate, ImportView, ListImportRows, ListPastVisits,
    PastVisit, PastVisits,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::business::Business;
use openmind_core::id::Id;
use openmind_core::import::columns::{Columns, fields_of, guess, suggest};
use openmind_core::import::plan::{Head, ImportState, Layout, Step};
use openmind_core::import::read::likely_writing;
use openmind_core::import::{FutureUses, ImportPart, NameDecision};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::imports::{ImportFileRow, ImportRow};

use super::names::Ours;
use super::{MOST_ASKED, bills_wait, direct, files, found, sees_it};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::books::merchant;
use crate::card_accounts::takes_cards;

const PAGE: u32 = 50;
const MOST_PAST: u32 = 200;

fn templates() -> Vec<ImportTemplate> {
    let parts = ImportPart::ALL.into_iter().map(|part| {
        let fields = fields_of(part).iter().copied();
        let fields = fields.map(|(field, wanted)| ImportField { field, wanted });
        ImportTemplate {
            part,
            fields: fields.collect(),
        }
    });
    parts.collect()
}

fn busy(step: &Step) -> ImportBusy {
    match step {
        Step::Fetch(_) => ImportBusy::Fetching,
        Step::Read { .. } | Step::Sweep => ImportBusy::Reading,
        Step::Check => ImportBusy::Checking,
        Step::Prepare | Step::Apply | Step::Lay { .. } | Step::Pay { .. } | Step::Practise => {
            ImportBusy::Applying
        }
        Step::Switch => ImportBusy::Switching,
        Step::Undo => ImportBusy::Undoing,
    }
}

/// The columns that would do, for each thing that a file with these headers could be about.
fn fits(head: &Head) -> BTreeMap<ImportPart, Columns> {
    let fits = ImportPart::ALL
        .into_iter()
        .map(|part| (part, suggest(part, &head.headers)));
    fits.collect()
}

fn file_info(file: ImportFileRow) -> ImportFileInfo {
    let head = file.head.as_ref();
    let likely = head.and_then(|head| {
        let part = guess(&head.headers)?;
        let columns = suggest(part, &head.headers);
        Some(Layout {
            part,
            writing: likely_writing(&head.sample),
            columns,
        })
    });
    ImportFileInfo {
        complete: files::is_complete(&file),
        read: file.read_in.is_some(),
        fits: head.map(fits).unwrap_or_default(),
        likely,
        file_id: file.id,
        name: file.name,
        rows_read: file.rows_read,
        layout: file.layout,
        headers: head.map(|head| head.headers.clone()).unwrap_or_default(),
        sample: head.map(|head| head.sample.clone()).unwrap_or_default(),
    }
}

fn names(import: &ImportRow, ours: &Ours, repos: &dyn Repos) -> Result<Vec<ImportName>, DbFault> {
    let names = repos.imports().names(&import.id)?.into_iter();
    let names = names.map(|row| ImportName {
        our_id: match row.decision {
            NameDecision::Open => ours.likely(row.kind, &row.name),
            NameDecision::Ours | NameDecision::Create | NameDecision::LeaveOut => row.our_id,
        },
        kind: row.kind,
        plain: row.plain,
        name: row.name,
        decision: row.decision,
    });
    Ok(names.collect())
}

fn info(import: ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ImportInfo, Stop> {
    let files = repos.imports().files(&import.id)?;
    let is_over = matches!(import.state, ImportState::Moved | ImportState::Undone);
    let (mut counts, mut compared) = (Vec::new(), Vec::new());
    if import.step.is_none() {
        counts.clone_from(&import.counts);
        counts.sort_by_key(|one| (one.part, one.verdict));
        // After the move, what is here has gone on by itself.
        if !is_over {
            compared = repos.imports().compare(&import.id)?;
        }
    }
    let ours = Ours::read(&import, repos)?;
    let has_members = counts.iter().any(|one| one.part == ImportPart::Memberships);
    let is_waiting = bills_wait(&import, repos)?;
    let seller = merchant(repos, Some(&import.merchant))?;
    let live = seller.keeps_books(None).is_some();
    let follows = Business::ALL.into_iter();
    let follows = follows.filter(|line| !is_over && (!live || seller.lines.follows(*line)));
    // Before the first bills they matter. After that, a bill without a card says so itself.
    let without_card = if import.bills_from.is_none() && import.step.is_none() {
        repos.imports().without_card(&import.id, MOST_ASKED)?
    } else {
        Vec::new()
    };
    Ok(ImportInfo {
        names: names(&import, &ours, repos)?,
        choices: ours.choices(),
        busy: import.step.as_ref().map(busy),
        visits_taken_when_booked: import.future_uses == FutureUses::AlreadyTaken,
        files: files.into_iter().map(file_info).collect(),
        counts,
        compared,
        bills_wait: is_waiting && has_members,
        cards: ImportCards {
            missing: u32::try_from(without_card.len()).unwrap_or(u32::MAX),
            asked_at: import.cards_asked_at,
            taken: takes_cards(&import.merchant, repos)?,
        },
        direct: direct::way(import.source, ask),
        account: direct::account(&import, repos, ask)?,
        fetched_at: import.fetched.as_ref().map(|fetched| fetched.at),
        asked: match &import.step {
            Some(Step::Fetch(fetch)) => Some(fetch.asked),
            Some(_) | None => None,
        },
        follows: follows.collect(),
        live,
        currency: seller.currency.to_string(),
        import_id: import.id,
        studio_id: import.studio,
        source: import.source,
        state: import.state,
        fault: import.fault,
    })
}

impl Query for GetImport {
    type Answer = ImportView;
    const FACTS: Facts = Facts {
        name: "get_import",
        path: "/api/v1/imports/one",
        title: "How far an import is",
        description: "The files that were brought, what the names of the old system stand for, what will become of the rows, and what both systems say.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self { merchant_id: None }
    }

    fn needs(&self) -> Need {
        sees_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ImportView, Stop> {
        let mut all = repos.imports().all()?.into_iter();
        let wanted = |import: &ImportRow| {
            let merchant = self.merchant_id.as_ref();
            merchant.is_none_or(|merchant| import.merchant == *merchant)
        };
        let import = all.find(|import| wanted(import) && import.state != ImportState::Undone);
        Ok(ImportView {
            import: import.map(|import| info(import, repos, ask)).transpose()?,
            templates: templates(),
        })
    }
}

impl Query for ListImportRows {
    type Answer = ImportRows;
    const FACTS: Facts = Facts {
        name: "list_import_rows",
        path: "/api/v1/imports/rows",
        title: "The rows to look at",
        description: "Rows of an import that cannot come over, or not all of it, and why.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            part: ImportPart::Passes,
            after: None,
        }
    }

    fn needs(&self) -> Need {
        sees_it()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<ImportRows, Stop> {
        let import = found(&self.import_id, repos)?;
        if import.state == ImportState::Undone {
            return Err(ProblemCode::NotFound.into());
        }
        let after = self.after.as_deref().unwrap_or_default();
        let rows = repos
            .imports()
            .troubled(&import.id, self.part, after, PAGE)?;
        let is_full = u32::try_from(rows.len()).is_ok_and(|rows| rows >= PAGE);
        let next = rows.last().filter(|_| is_full);
        Ok(ImportRows {
            next: next.map(|row| row.outside_id.clone()),
            items: rows
                .into_iter()
                .map(|row| ImportRowInfo {
                    outside_id: row.outside_id,
                    verdict: row.verdict,
                    said: row.record.into_values(),
                    troubles: row.troubles,
                })
                .collect(),
        })
    }
}

impl Query for ListPastVisits {
    type Answer = PastVisits;
    const FACTS: Facts = Facts {
        name: "list_past_visits",
        path: "/api/v1/people/past-visits",
        title: "The visits from before the move",
        description: "What one person did in the system that the studio used before, the newest first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<PastVisits, Stop> {
        let rows = repos.imports().past_visits(&self.person_id, MOST_PAST)?;
        let items = rows.into_iter().map(|row| PastVisit {
            day: row.day,
            service: row.service,
            instructor: row.instructor,
            outcome: row.outcome,
        });
        Ok(PastVisits {
            items: items.collect(),
        })
    }
}
