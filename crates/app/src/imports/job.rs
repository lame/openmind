//! The work of an import in the background. Each run is one short step that is kept as a whole, so
//! a studio that is open meanwhile stays quick, and one that was cut short is done again.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, Import};
use openmind_core::import::plan::{ImportState, Step};
use openmind_core::import::record::Record;
use openmind_core::import::{ImportPart, Trouble, TroubleKind, Verdict};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::files::Files;
use openmind_ports::old_system::OldSystems;
use openmind_ports::repos::imports::{ImportRow, StagedRow};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Repos, Store};

use super::round::Round;
use super::{bring, check, direct, files, note, practise, reading, settle, undo};
use crate::action::Ask;
use crate::jobs::{next, wait};

const HOUR: SignedDuration = SignedDuration::from_hours(1);
/// How long the old system's words are kept after the move, to look something up.
const KEPT: SignedDuration = SignedDuration::from_hours(60 * 24);
const CHECKED_AT_ONCE: u32 = 200;
const BROUGHT_AT_ONCE: u32 = 40;
pub(super) const PAST_AT_ONCE: u32 = 600;

/// What came of a step.
pub(crate) enum Went {
    /// There is more of it.
    On,
    /// The import is like this now.
    To(Box<ImportRow>),
}

impl From<ImportRow> for Went {
    fn from(import: ImportRow) -> Self {
        Self::To(Box::new(import))
    }
}

pub(crate) fn change<T>(
    store: &dyn Store,
    mut work: impl FnMut(&dyn Repos) -> Result<T, DbFault>,
) -> Result<T, DbFault> {
    let mut made = Err(DbFault::Unavailable);
    store.change(&mut |repos| {
        made = Ok(work(repos)?);
        Ok(Ending::Keep)
    })?;
    made
}

/// What one step left: whether there is more at once, and when the next quick class is due.
struct Next {
    more: bool,
    due: Option<Timestamp>,
}

/// Does the next step of an import, if one is due. Answers when to come back.
pub async fn run_due(
    (store, files): (&dyn Store, &dyn Files),
    systems: &dyn OldSystems,
    ask: &Ask<'_>,
) -> Result<Timestamp, DbFault> {
    let due = change(store, |repos| repos.jobs().due(&JobName::IMPORTS, ask.now))?;
    for job in due {
        if work_stopped(store)? {
            break;
        }
        let went = one_step((store, files), systems, ask).await;
        change(store, |repos| match &went {
            Ok(next_step) => {
                let pause = if next_step.more {
                    SignedDuration::ZERO
                } else {
                    HOUR
                };
                let at = after(ask.now, pause);
                let at = next_step.due.map_or(at, |due| at.min(due));
                repos.jobs().went_well(job.name, ask.now, at)
            }
            Err(fault) => {
                let pause = after(ask.now, wait(job.faults_in_a_row));
                repos.jobs().failed(job.name, &fault.to_string(), pause)?;
                tell_of(fault, repos)
            }
        })?;
    }
    Ok(next(store, &JobName::IMPORTS, ask.now)?.min(after(ask.now, HOUR)))
}

fn work_stopped(store: &dyn Store) -> Result<bool, DbFault> {
    let mut stopped = false;
    store.look(&mut |repos| {
        stopped = crate::moving::old::is_shut(repos)?;
        Ok(())
    })?;
    Ok(stopped)
}

/// The screen says why nothing moves.
fn tell_of(fault: &DbFault, repos: &dyn Repos) -> Result<(), DbFault> {
    let all = repos.imports().all()?.into_iter();
    for import in all.filter(|import| import.step.is_some()) {
        repos.imports().change(&ImportRow {
            fault: Some(fault.to_string()),
            ..import
        })?;
    }
    Ok(())
}

/// Answers whether there is more to do at once, and when a waiting class is due.
async fn one_step(
    (store, files): (&dyn Store, &dyn Files),
    systems: &dyn OldSystems,
    ask: &Ask<'_>,
) -> Result<Next, DbFault> {
    let all = change(store, |repos| repos.imports().all())?;
    let busy = all
        .iter()
        .find_map(|import| import.step.clone().map(|step| (import, step)));
    let Some((import, step)) = busy else {
        return change(store, |repos| {
            if clean_up(&all, repos, ask)? {
                return Ok(Next {
                    more: true,
                    due: None,
                });
            }
            let begun = direct::begin_due(&all, repos, ask)?;
            Ok(Next {
                more: begun.began,
                due: begun.due,
            })
        });
    };
    match &step {
        Step::Fetch(left) => direct::fetch((store, systems), import, left, ask).await?,
        Step::Read { file, at } => reading::read((store, files), import, (file, *at), ask).await?,
        Step::Apply => apply(store, import, ask)?,
        Step::Sweep
        | Step::Check
        | Step::Prepare
        | Step::Lay { .. }
        | Step::Pay { .. }
        | Step::Practise
        | Step::Switch
        | Step::Undo => in_step((store, import), ask, |repos| {
            inside(&step, &Round::new(import, repos, ask)?)
        })?,
    }
    Ok(Next {
        more: true,
        due: None,
    })
}

/// Does some work, and notes what comes next with it, so that nothing is ever done twice.
pub(crate) fn in_step(
    (store, import): (&dyn Store, &ImportRow),
    ask: &Ask<'_>,
    mut work: impl FnMut(&dyn Repos) -> Result<Went, DbFault>,
) -> Result<(), DbFault> {
    change(store, |repos| {
        let now = repos.imports().get(&import.id)?;
        if now.is_none_or(|now| (now.round, &now.step) != (import.round, &import.step)) {
            // A person took it back meanwhile, or began another round.
            return Ok(());
        }
        match work(repos)? {
            Went::To(new) => settle_down(import, &new, repos, ask),
            Went::On if import.fault.is_some() => repos.imports().change(&ImportRow {
                fault: None,
                ..import.clone()
            }),
            Went::On => Ok(()),
        }
    })
}

fn settle_down(
    before: &ImportRow,
    new: &ImportRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let mut new = new.clone();
    if new.step.is_none() {
        new.counts = repos.imports().counts(&new.id)?;
    }
    // A person may read it again only when something is there to see.
    let is_new_kind = std::mem::discriminant(&before.step) != std::mem::discriminant(&new.step);
    repos.imports().change(&new)?;
    if is_new_kind {
        note(&new.id, repos, ask)?;
    }
    Ok(())
}

fn to(round: &Round<'_>, step: Option<Step>) -> Went {
    Went::from(ImportRow {
        step,
        fault: None,
        ..round.import.clone()
    })
}

/// The steps that need nothing but our own database.
fn inside(step: &Step, round: &Round<'_>) -> Result<Went, DbFault> {
    Ok(match step {
        Step::Sweep if reading::sweep(round)? => Went::On,
        Step::Sweep => to(round, Some(Step::Check)),
        Step::Check => check_some(round)?,
        Step::Prepare => {
            round.repos.imports().clear_uses(&round.import.id)?;
            to(round, Some(Step::Apply))
        }
        Step::Lay { after } => to(round, settle::lay(after.as_ref(), round)?),
        Step::Pay { after } => match settle::pay(after.as_deref(), round)? {
            None => to(round, Some(Step::Practise)),
            next => to(round, next),
        },
        Step::Practise => match practise::practise(round)? {
            Some(_) => Went::On,
            None => Went::from(ImportRow {
                state: ImportState::Applied,
                step: None,
                fault: None,
                ..round.import.clone()
            }),
        },
        Step::Switch => Went::from(settle::switch(round)?),
        Step::Undo => undo_some(round)?,
        Step::Fetch(_) | Step::Read { .. } | Step::Apply => Went::On,
    })
}

/// Looks at the next rows, part by part, because each needs those before it.
fn check_some(round: &Round<'_>) -> Result<Went, DbFault> {
    let (imports, id) = (round.repos.imports(), &round.import.id);
    for part in ImportPart::ALL {
        if part.is_history() {
            if imports.check_past(id, part, PAST_AT_ONCE)? > 0 {
                return Ok(Went::On);
            }
            continue;
        }
        let rows = imports.rows(id, (part, Verdict::Unchecked), None, CHECKED_AT_ONCE)?;
        if rows.is_empty() {
            continue;
        }
        for row in rows {
            imports.mark(id, &check::check(row, round)?)?;
        }
        return Ok(Went::On);
    }
    Ok(Went::from(direct::after_check(round)?))
}

/// The next rows to bring over: first what goes, the last part first, and then what comes.
fn next_rows(round: &Round<'_>, most: u32) -> Result<Vec<StagedRow>, DbFault> {
    let (imports, id) = (round.repos.imports(), &round.import.id);
    for part in ImportPart::ALL.into_iter().rev() {
        let gone = imports.rows(id, (part, Verdict::Gone), None, most)?;
        if !gone.is_empty() {
            return Ok(gone);
        }
    }
    let parts = ImportPart::ALL.into_iter();
    for part in parts.filter(|part| !part.is_history()) {
        for verdict in [Verdict::Update, Verdict::Link, Verdict::Create] {
            let rows = imports.rows(id, (part, verdict), None, most)?;
            if !rows.is_empty() {
                return Ok(rows);
            }
        }
    }
    Ok(Vec::new())
}

fn bring_some(round: &Round<'_>, most: u32) -> Result<Went, DbFault> {
    let (imports, id) = (round.repos.imports(), &round.import.id);
    let rows = next_rows(round, most)?;
    if rows.is_empty() {
        for part in [ImportPart::PastVisits, ImportPart::PastSales] {
            if imports.keep_past(id, part, PAST_AT_ONCE)? > 0 {
                return Ok(Went::On);
            }
        }
        return Ok(to(round, Some(Step::Lay { after: None })));
    }
    for row in rows {
        let (part, outside_id) = (row.part, row.outside_id.clone());
        let was = row.clone();
        practise::before(&was, round)?;
        let now = bring::bring(row, round)?;
        match &now {
            Some(row) => imports.mark(id, row)?,
            None => imports.drop_row(id, part, &outside_id)?,
        }
        practise::after(&was, now.as_ref(), round)?;
    }
    Ok(Went::On)
}

/// Brings the next rows over together. If the database refuses one of them, each goes alone, so
/// only that one is a problem.
fn apply(store: &dyn Store, import: &ImportRow, ask: &Ask<'_>) -> Result<(), DbFault> {
    for most in [BROUGHT_AT_ONCE, 1] {
        let went = in_step((store, import), ask, |repos| {
            bring_some(&Round::new(import, repos, ask)?, most)
        });
        match went {
            Err(DbFault::Constraint(_)) => {}
            went => return went,
        }
    }
    in_step((store, import), ask, |repos| {
        let round = Round::new(import, repos, ask)?;
        for mut row in next_rows(&round, 1)? {
            let field = Record::name_field(row.part);
            row.troubles.push(Trouble::of(TroubleKind::Conflict, field));
            row.verdict = Verdict::Problem;
            repos.imports().mark(&import.id, &row)?;
        }
        Ok(Went::On)
    })
}

/// Forgets what was practised and heard of an import, some at a time.
fn forget_about(import: &Id<Import>, repos: &dyn Repos) -> Result<bool, DbFault> {
    if repos.practice().forget(import, PAST_AT_ONCE)? {
        return Ok(true);
    }
    if repos.old_notices().forget(import, PAST_AT_ONCE)? {
        return Ok(true);
    }
    repos.old_answers().forget(import, PAST_AT_ONCE)
}

fn undo_some(round: &Round<'_>) -> Result<Went, DbFault> {
    let (imports, id) = (round.repos.imports(), &round.import.id);
    if forget_about(id, round.repos)? {
        return Ok(Went::On);
    }
    if imports.give_up(id, PAST_AT_ONCE)? {
        imports.clear_uses(id)?;
        return Ok(Went::On);
    }
    for part in ImportPart::ALL.into_iter().rev() {
        let rows = imports.rows(id, (part, Verdict::Gone), None, BROUGHT_AT_ONCE)?;
        if rows.is_empty() {
            continue;
        }
        for row in rows {
            // A class that someone uses here stays, and is one of ours from now on.
            undo::remove(&row, round)?;
            imports.drop_row(id, part, &row.outside_id)?;
        }
        return Ok(Went::On);
    }
    Ok(Went::from(undo::finish(round)?))
}

/// Who was behind with paying is known only from what the old system said, and is not billed.
fn waits_for_bills(import: &ImportRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let is_waiting = import.state == ImportState::Moved && import.bills_from.is_none();
    Ok(is_waiting && !repos.imports().memberships(&import.id, None, 1)?.is_empty())
}

/// Deletes what the old system said: at once after all was undone, and long after a move. The files
/// go last, and with them the note that it was read directly, so an import without both is clean.
fn clean_up(all: &[ImportRow], repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    for import in all {
        let since = match import.state {
            ImportState::Undone => Some(ask.now),
            ImportState::Moved => import.moved_at.map(|moved| after(moved, KEPT)),
            ImportState::Open | ImportState::Applied => None,
        };
        if since.is_none_or(|since| since > ask.now) || waits_for_bills(import, repos)? {
            continue;
        }
        let files = repos.imports().files(&import.id)?;
        if files.is_empty() && import.fetched.is_none() {
            continue;
        }
        if forget_about(&import.id, repos)? {
            return Ok(true);
        }
        let left = if import.state == ImportState::Undone {
            repos.imports().forget_wholly(&import.id, PAST_AT_ONCE)?
        } else {
            repos.imports().forget(&import.id, PAST_AT_ONCE)?
        };
        if left == 0 {
            for file in &files {
                files::remove(file, repos, ask)?;
            }
            repos.imports().change(&ImportRow {
                fetched: None,
                ..import.clone()
            })?;
        }
        return Ok(true);
    }
    Ok(false)
}
