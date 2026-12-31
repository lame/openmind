//! What a person sees of the practice, and says about it.

use std::collections::BTreeSet;

use jiff::Timestamp;
use openmind_contract::imports::{
    ExplainDifference, GetPractice, Practice, PracticeDifference, PracticeLine,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Need;
use openmind_core::business::Business;
use openmind_core::id::{Id, Service};
use openmind_core::import::ImportPart;
use openmind_core::import::plan::ImportState;
use openmind_core::practice::PracticeQuestion;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::imports::ImportRow;
use openmind_ports::repos::practice::{PracticeKey, PracticePlace, PracticeRow};
use openmind_ports::repos::services::ServiceRow;

use super::{LONGEST_NOTE, found, runs_it, sees_it};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::books::merchant;
use crate::form::Form;

const PAGE: u32 = 50;

/// Whether something would have gone differently here with one of these lines, and nobody said why
/// that is fine.
pub(super) fn differs(
    (import, seller): (&ImportRow, &MerchantRow),
    lines: Option<&BTreeSet<Business>>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let sums = repos.practice().sums(&import.id)?;
    // Without lines, all that still follow move.
    let still = |line| !seller.lines.follow_any() || seller.lines.follows(line);
    let counts = |line| lines.map_or_else(|| still(line), |lines| lines.contains(&line));
    Ok(sums.iter().any(|sum| sum.open > 0 && counts(sum.line)))
}

impl Query for GetPractice {
    type Answer = Practice;
    const FACTS: Facts = Facts {
        name: "get_practice",
        path: "/api/v1/imports/practice",
        title: "Practice before the change",
        description: "While a studio follows its old system, our rules answer each booking, cancellation and bill of it too. How many were answered, and each one that would have gone differently here.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            before: None,
        }
    }

    fn needs(&self) -> Need {
        sees_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Practice, Stop> {
        let import = found(&self.import_id, repos)?;
        if import.state == ImportState::Undone {
            return Err(ProblemCode::NotFound.into());
        }
        let seller = merchant(repos, Some(&import.merchant))?;
        let before = self.before.as_deref().map(place).transpose()?;
        // Its classes are read on the clock of the studio.
        let studios = repos.places().studios()?;
        let studio = studios.iter().find(|one| one.id == import.studio);
        let practice = repos.practice();
        let rows = practice.differences(&import.id, before.as_ref(), PAGE)?;
        let is_full = u32::try_from(rows.len()).is_ok_and(|rows| rows >= PAGE);
        let next = rows.last().filter(|_| is_full);
        let next = next.map(told).transpose()?;
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let language = company.default_locale.as_str();
        let services = repos.services().all()?.into_iter();
        let services: Vec<_> = services.map(|one| named(one, language)).collect();
        let sums = practice.sums(&import.id)?.into_iter();
        let differences = rows.into_iter();
        let differences = differences.map(|row| difference(row, &services, repos));
        Ok(Practice {
            lines: sums
                .map(|sum| PracticeLine {
                    line: sum.line,
                    asked: sum.asked,
                    differ: sum.differ,
                    unexplained: sum.open,
                    since: sum.first_at,
                    last_unexplained_at: sum.last_open_at,
                })
                .collect(),
            differences: differences.collect::<Result<_, _>>()?,
            answers: super::answers::there(&import, repos, ask, language)?,
            time_zone: studio
                .map_or_else(|| seller.zone.name(), |one| one.time_zone.name())
                .to_owned(),
            currency: seller.currency.to_string(),
            next,
        })
    }
}

/// Where this page ends, for the next one to begin there.
fn told(row: &PracticeRow) -> Result<String, DbFault> {
    let PracticeKey {
        question,
        part,
        outside_id,
    } = &row.key;
    let place = (row.at.as_millisecond(), question, part, outside_id);
    serde_json::to_string(&place).map_err(|_| DbFault::TooLarge)
}

/// Where the page before ended.
fn place(text: &str) -> Result<PracticePlace, Stop> {
    let read: Option<(i64, _, _, _)> = serde_json::from_str(text).ok();
    let place = read.and_then(|(at, question, part, outside_id)| {
        Some(PracticePlace {
            at: Timestamp::from_millisecond(at).ok()?,
            key: PracticeKey {
                question,
                part,
                outside_id,
            },
        })
    });
    Ok(place.ok_or(ProblemCode::NotFound)?)
}

type Named = (Id<Service>, String);

fn named(service: ServiceRow, language: &str) -> Named {
    let copy = service.copy.get(language);
    let copy = copy.or_else(|| service.copy.values().next());
    let name = copy.map_or_else(String::new, |copy| copy.name.clone());
    (service.id, name)
}

fn difference(
    row: PracticeRow,
    services: &[Named],
    repos: &dyn Repos,
) -> Result<PracticeDifference, Stop> {
    let mut services = services.iter();
    let service = services.find(|(id, _)| Some(id) == row.service.as_ref());
    let name = repos.people().name(&row.person)?;
    let name = name.ok_or(ProblemCode::NotFound)?;
    let noted_by = row.noted_by.filter(|_| row.note.is_some());
    let noted_by = noted_by.map(|by| repos.people().name(&by)).transpose()?;
    let noted_by = noted_by.flatten();
    let answers = row.answers.ok_or(DbFault::Corrupt {
        column: "ours_json",
    })?;
    Ok(PracticeDifference {
        question: row.key.question,
        part: row.key.part,
        outside_id: row.key.outside_id,
        line: row.line,
        person_name: format!("{} {}", name.given, name.family),
        person_id: row.person,
        service_name: service.map(|(_, name)| name.clone()),
        starts_at: row.starts_at,
        at: row.at,
        theirs: answers.theirs,
        ours: answers.ours,
        noted_by: noted_by.map(|name| format!("{} {}", name.given, name.family)),
        note: row.note,
    })
}

impl Command for ExplainDifference {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "explain_difference",
        path: "/api/v1/imports/practice/explain",
        title: "Say why a difference is fine",
        description: "Keeps a note with something that would have gone differently here, so it no longer counts as open. Without a note it does again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            question: PracticeQuestion::Booking,
            part: ImportPart::Bookings,
            outside_id: "4711".to_owned(),
            note: Some("The front desk booked it".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let import = found(&self.import_id, repos)?;
        let mut form = Form::default();
        let note = self.note.as_deref().unwrap_or_default();
        let note = form.lines("note", note, LONGEST_NOTE);
        form.finish()?;
        let key = PracticeKey {
            question: self.question,
            part: self.part,
            outside_id: self.outside_id.clone(),
        };
        let note = Some(note.as_str()).filter(|note| !note.is_empty());
        let by = (ask.person()?, ask.now);
        if repos.practice().explain(&import.id, &key, note, by)? {
            Ok(Done {})
        } else {
            Err(ProblemCode::NotFound.into())
        }
    }
}
