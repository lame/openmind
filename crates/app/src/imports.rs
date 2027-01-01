//! Bringing a studio over from another system: what a person does. The work itself is done in the
//! background, by [`job`], one short step after the other.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::imports::{
    CutOver, DecideImportNames, DecidedName, ImportStarted, ImportWork, RunImport, StartImport,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::business::Business;
use openmind_core::id::{Id, Import};
use openmind_core::import::plan::{Compared, Count, ImportState, SignedOff, Step};
use openmind_core::import::{
    FutureUses, ImportPart, ImportSource, NameDecision, NameKind, Verdict,
};
use openmind_core::merchant::MerchantState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::imports::{ImportFileRow, ImportRow, NameRow};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Stop};
use crate::books::merchant;
use crate::card_accounts::takes_cards;
use crate::form::Form;

pub mod answers;
mod bring;
mod cards;
mod check;
pub mod direct;
pub(crate) mod erased;
pub mod files;
pub mod heard;
pub mod job;
mod names;
mod people;
pub mod practice;
mod practise;
mod reading;
mod round;
pub(crate) mod sealed;
mod settle;
mod undo;
pub mod view;

const LONGEST_NOTE: usize = 1_000;
const MOST_NAMES: usize = 500;
/// More members than any studio has.
const MOST_ASKED: u32 = 10_000;
const ASKED_EVERY: SignedDuration = SignedDuration::from_hours(24);

/// Whoever brings a company over sees everyone in it and changes everything.
pub(crate) fn runs_it() -> Need {
    Need::Strong(Box::new(sees_it()))
}

fn sees_it() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

fn found(id: &Id<Import>, repos: &dyn Repos) -> Result<ImportRow, Stop> {
    let import = repos.imports().get(id)?;
    Ok(import.ok_or(ProblemCode::NotFound)?)
}

/// One that waits for a person, and has not moved.
fn waiting(id: &Id<Import>, repos: &dyn Repos) -> Result<ImportRow, Stop> {
    let import = found(id, repos)?;
    if import.step.is_some() {
        return Err(ProblemCode::WrongMoment.into());
    }
    match import.state {
        ImportState::Open | ImportState::Applied => Ok(import),
        ImportState::Moved | ImportState::Undone => Err(ProblemCode::NotOpen.into()),
    }
}

/// One that can still be taken back. Also in the middle of a step, if that step does not work.
fn undoable(id: &Id<Import>, repos: &dyn Repos) -> Result<ImportRow, Stop> {
    let import = found(id, repos)?;
    let is_stuck = import.fault.is_some() && import.step != Some(Step::Undo);
    // Reading the old system directly can take hours, and changes nothing here.
    let can_stop = is_stuck || matches!(import.step, Some(Step::Fetch(_)));
    if can_stop && matches!(import.state, ImportState::Open | ImportState::Applied) {
        return Ok(import);
    }
    waiting(id, repos)
}

/// Where something runs here by now, not all of it can be taken back.
fn is_not_live(import: &ImportRow, repos: &dyn Repos) -> Result<(), Stop> {
    match merchant(repos, Some(&import.merchant))?.state {
        MerchantState::Setup | MerchantState::Shadow => Ok(()),
        MerchantState::Live | MerchantState::Paused => Err(ProblemCode::NotOpen.into()),
    }
}

/// Whether some lines of its business run here, and others still follow the old system.
fn still_follows(import: &ImportRow, repos: &dyn Repos) -> Result<bool, Stop> {
    Ok(merchant(repos, Some(&import.merchant))?.lines.follow_any())
}

/// Whether its memberships run here, and their first bills wait for a person.
fn bills_wait(import: &ImportRow, repos: &dyn Repos) -> Result<bool, Stop> {
    let seller = merchant(repos, Some(&import.merchant))?;
    let line = Some(Business::Classes);
    let runs_here = import.state == ImportState::Moved || seller.keeps_books(line).is_some();
    Ok(runs_here && import.bills_from.is_none())
}

fn note(import: &Id<Import>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let import = import.clone();
    let event = DomainEvent::ImportMoved { import };
    repos.events().add(&event, ask.actor, ask.now)
}

/// The job does this next.
fn begin(
    mut import: ImportRow,
    step: Step,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    if let Some(fetched) = import.fetched.as_mut()
        && let Some(soon) = fetched.soon.as_mut()
    {
        soon.is_over = true;
    }
    let import = ImportRow {
        step: Some(step),
        fault: None,
        ..import
    };
    repos.imports().change(&import)?;
    repos.jobs().hurry(JobName::BringOver, ask.now)?;
    note(&import.id, repos, ask)?;
    Ok(Done {})
}

impl Command for StartImport {
    type Done = ImportStarted;
    const FACTS: Facts = Facts {
        name: "start_import",
        path: "/api/v1/imports/start",
        title: "Bring a studio over",
        description: "Begins to bring clients, passes, memberships and bookings over from another system. Nothing of the studio changes until it is applied, and until the move all of it can be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            source: ImportSource::Csv,
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ImportStarted, Stop> {
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        let seller = merchant(repos, Some(&rules.merchant))?;
        if seller.state != MerchantState::Setup {
            return Err(ProblemCode::NotOpen.into());
        }
        let import = ImportRow {
            id: ask.new_id()?,
            merchant: seller.id,
            studio: self.studio_id.clone(),
            source: self.source,
            future_uses: self.source.likely_future_uses(),
            state: ImportState::Open,
            round: 0,
            step: None,
            fault: None,
            signed: None,
            started_by: ask.person()?.clone(),
            started_at: ask.now,
            moved_at: None,
            bills_from: None,
            counts: Vec::new(),
            cards_asked_at: None,
            fetched: None,
        };
        let mut all = repos.imports().all()?.into_iter();
        if all.any(|one| one.merchant == import.merchant && one.state != ImportState::Undone) {
            return Err(ProblemCode::InUse.into());
        }
        repos.imports().add(&import)?;
        note(&import.id, repos, ask)?;
        Ok(ImportStarted {
            import_id: import.id,
        })
    }
}

/// The first of the files to read. All of them must be here, and a person must have said what each
/// is about.
fn first_to_read(import: &ImportRow, repos: &dyn Repos) -> Result<ImportFileRow, Stop> {
    let mut new = repos.imports().files(&import.id)?;
    new.retain(|file| file.read_in.is_none());
    let is_ready = |file: &ImportFileRow| {
        let is_wanted = file.layout.is_some() && file.head.is_some();
        is_wanted && files::is_complete(file)
    };
    if !new.iter().all(is_ready) {
        return Err(Refusal::wrong("files").into());
    }
    let first = new.into_iter().next();
    first.ok_or_else(|| Refusal::fields(&[("files", FieldCode::Missing)]).into())
}

fn read(import: ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let first = first_to_read(&import, repos)?;
    let round = import.round.saturating_add(1);
    let step = Step::Read {
        at: first.head.map_or(0, |head| head.starts),
        file: first.id,
    };
    begin(ImportRow { round, ..import }, step, repos, ask)
}

fn apply(import: ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    if import.round == 0 {
        return Err(Refusal::fields(&[("files", FieldCode::Missing)]).into());
    }
    if !still_follows(&import, repos)? {
        is_not_live(&import, repos)?;
        // From here on the studio follows the old system, so nobody can book or sell anything.
        repos
            .books()
            .set_state(&import.merchant, MerchantState::Shadow)?;
    }
    begin(import, Step::Prepare, repos, ask)
}

/// Gives up a step that does not work, where not all can be taken back any more. What is here stays,
/// and fresh files can be read.
fn stop(import: ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let is_stuck = import.fault.is_some() && import.step.is_some();
    if !is_stuck || is_not_live(&import, repos).is_ok() {
        return Err(ProblemCode::WrongMoment.into());
    }
    if matches!(
        import.step,
        Some(Step::Fetch(_) | Step::Read { .. } | Step::Sweep | Step::Check)
    ) {
        // Not all of this round was looked at, so the change-over waits for the next one.
        reading::forget_round(&import, repos)?;
    }
    let fetched = direct::stopped_fetched(&import);
    let import = ImportRow {
        step: None,
        fault: None,
        signed: None,
        counts: repos.imports().counts(&import.id)?,
        fetched,
        ..import
    };
    repos.imports().change(&import)?;
    note(&import.id, repos, ask)?;
    Ok(Done {})
}

/// After the move. The old system charged for the last time, so ours may begin.
fn start_billing(import: &ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    // A step writes the import back as it read it, and would lose this.
    if import.step.is_some() {
        return Err(ProblemCode::WrongMoment.into());
    }
    if !bills_wait(import, repos)? {
        return Err(ProblemCode::NotOpen.into());
    }
    repos.imports().release_bills(&import.id)?;
    repos.imports().change(&ImportRow {
        bills_from: Some(ask.now),
        ..import.clone()
    })?;
    repos.jobs().hurry(JobName::BillMemberships, ask.now)?;
    note(&import.id, repos, ask)?;
    Ok(Done {})
}

/// The page says since when, and how many still have none.
fn ask_for_cards(import: &ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    if !bills_wait(import, repos)? {
        return Err(ProblemCode::NotOpen.into());
    }
    let is_early = |asked: Timestamp| after(asked, ASKED_EVERY) > ask.now;
    if import.cards_asked_at.is_some_and(is_early) {
        return Err(ProblemCode::WrongMoment.into());
    }
    if !takes_cards(&import.merchant, repos)? {
        return Err(ProblemCode::NoCards.into());
    }
    let page = format!("{}/pay/card/{}", ask.origin, import.studio);
    for person in repos.imports().without_card(&import.id, MOST_ASKED)? {
        let id = ask.new_id()?;
        let effect = NewEffect {
            once_key: format!("card_ask:{id}"),
            lane: format!("person:{person}"),
            effect: Effect::RemindOfCard {
                person,
                merchant: import.merchant.clone(),
                page: page.clone(),
            },
            merchant: None,
            run_after: ask.now,
            give_up_at: after(ask.now, ASKED_EVERY),
            id,
        };
        repos.effects().add(&effect, ask.now)?;
    }
    repos.imports().change(&ImportRow {
        cards_asked_at: Some(ask.now),
        ..import.clone()
    })?;
    note(&import.id, repos, ask)?;
    Ok(Done {})
}

impl Command for RunImport {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "run_import",
        path: "/api/v1/imports/run",
        title: "Go on with an import",
        description: "Reads the new files or the connected old system, brings over what was read, takes all of it back, or, after the move, asks members for a card or lets the first bills go out. It is done in the background.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            work: ImportWork::Read,
            visits_taken_when_booked: None,
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        if self.work == ImportWork::StartBilling {
            return start_billing(&found(&self.import_id, repos)?, repos, ask);
        }
        if self.work == ImportWork::AskForCards {
            return ask_for_cards(&found(&self.import_id, repos)?, repos, ask);
        }
        if self.work == ImportWork::Stop {
            return stop(found(&self.import_id, repos)?, repos, ask);
        }
        if self.work == ImportWork::Undo {
            let import = undoable(&self.import_id, repos)?;
            is_not_live(&import, repos)?;
            return begin(import, Step::Undo, repos, ask);
        }
        let mut import = waiting(&self.import_id, repos)?;
        match self.visits_taken_when_booked {
            Some(true) => import.future_uses = FutureUses::AlreadyTaken,
            Some(false) => import.future_uses = FutureUses::NotYet,
            None => {}
        }
        match self.work {
            ImportWork::Read => read(import, repos, ask),
            ImportWork::Apply => apply(import, repos, ask),
            ImportWork::Fetch => direct::begin_reading(import, false, repos, ask),
            ImportWork::FetchAll => direct::begin_reading(import, true, repos, ask),
            ImportWork::Undo
            | ImportWork::Stop
            | ImportWork::StartBilling
            | ImportWork::AskForCards => begin(import, Step::Undo, repos, ask),
        }
    }
}

/// `row` as a person decided it.
fn decided(row: &NameRow, wish: &DecidedName, ours: &names::Ours) -> Result<NameRow, Stop> {
    let is_made = matches!(
        row.kind,
        NameKind::Service | NameKind::Pass | NameKind::Membership
    );
    let mut form = Form::default();
    let is_right = match wish.decision {
        NameDecision::Ours => {
            let id = wish.our_id.as_deref();
            id.is_some_and(|id| ours.has(row.kind, id))
        }
        NameDecision::Create => is_made && wish.our_id.is_none(),
        NameDecision::Open | NameDecision::LeaveOut => wish.our_id.is_none(),
    };
    form.check("names", is_right);
    form.finish()?;
    Ok(NameRow {
        decision: wish.decision,
        our_id: wish.our_id.clone(),
        ..row.clone()
    })
}

/// Whether rows with this name may be here already. Then it stays, or all is undone first.
fn is_fixed(row: &NameRow, import: &ImportRow) -> bool {
    let has_rows = matches!(row.decision, NameDecision::Ours | NameDecision::Create);
    row.made || (import.state == ImportState::Applied && has_rows)
}

impl Command for DecideImportNames {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "decide_import_names",
        path: "/api/v1/imports/names",
        title: "Say what the old names stand for",
        description: "Says which service, person, room, pass or membership of yours each name of the old system means, whether to make a new one, or to leave its rows out. Then the rows are looked at again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            names: vec![DecidedName {
                kind: NameKind::Pass,
                plain: "10 class pass".to_owned(),
                decision: NameDecision::Create,
                our_id: None,
            }],
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let import = waiting(&self.import_id, repos)?;
        let mut form = Form::default();
        form.check("names", (1..=MOST_NAMES).contains(&self.names.len()));
        form.finish()?;
        let known = repos.imports().names(&import.id)?;
        let ours = names::Ours::read(&import, repos)?;
        for wish in &self.names {
            let mut rows = known.iter();
            let row = rows.find(|row| row.kind == wish.kind && row.plain == wish.plain);
            let row = row.ok_or(ProblemCode::NotFound)?;
            let new = decided(row, wish, &ours)?;
            if new == *row {
                continue;
            }
            if is_fixed(row, &import) {
                return Err(ProblemCode::InUse.into());
            }
            repos
                .imports()
                .decide(&import.id, &new, Some(ask.person()?))?;
        }
        begin(import, Step::Sweep, repos, ask)
    }
}

/// Whether rows of this verdict wait to be brought over.
fn is_waiting(verdict: Verdict) -> bool {
    match verdict {
        Verdict::Unchecked | Verdict::Create | Verdict::Link | Verdict::Update | Verdict::Gone => {
            true
        }
        Verdict::Same | Verdict::LeftOut | Verdict::Over | Verdict::Problem => false,
    }
}

/// A row that has a problem now may have come over before.
fn is_maybe_here(verdict: Verdict) -> bool {
    matches!(verdict, Verdict::Same | Verdict::Problem)
}

/// Whether someone has to say why it may stay as it is.
fn is_unclear(counts: &[Count], compared: &[Compared]) -> bool {
    let has_problem = |count: &Count| count.troubled > 0 || count.verdict == Verdict::LeftOut;
    counts.iter().any(has_problem) || compared.iter().any(Compared::is_off)
}

/// Each of these still follows. None at all is right once: the studio goes live, and all of its lines
/// follow.
fn are_to_move(lines: Option<&BTreeSet<Business>>, seller: &MerchantRow) -> bool {
    let Some(lines) = lines else {
        return true;
    };
    let is_first = !seller.lines.follow_any();
    let mut all = lines.iter();
    (is_first || !lines.is_empty()) && all.all(|line| is_first || seller.lines.follows(*line))
}

impl Command for CutOver {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "cut_over",
        path: "/api/v1/imports/cut-over",
        title: "Change over",
        description: "From now on the studio runs here, or only some lines of its business while the others go on following the old system: clients can book, and the books begin with what they still have to get. Do it after the last class of a day, with autopay off in the old system. The first bills wait until you let them go out. It cannot be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            autopay_off_on: None,
            note: None,
            lines: None,
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let import = waiting(&self.import_id, repos)?;
        let counts = import.counts.clone();
        let files = repos.imports().files(&import.id)?;
        // A file that nobody read may say something else.
        let is_unread = files.iter().any(|file| file.read_in.is_none());
        let waits = counts.iter().any(|one| is_waiting(one.verdict));
        if import.state != ImportState::Applied || waits || is_unread {
            return Err(ProblemCode::WrongMoment.into());
        }
        let seller = merchant(repos, Some(&import.merchant))?;
        let mut form = Form::default();
        let lines = self
            .lines
            .as_ref()
            .map(|lines| lines.iter().copied().collect());
        let lines: Option<BTreeSet<Business>> = lines;
        form.check("lines", are_to_move(lines.as_ref(), &seller));
        let with_members = lines
            .as_ref()
            .is_none_or(|lines| lines.contains(&Business::Classes));
        let has_members = with_members
            && counts
                .iter()
                .any(|one| one.part == ImportPart::Memberships && is_maybe_here(one.verdict));
        let today = seller.zone.day(ask.now);
        let compared = repos.imports().compare(&import.id)?;
        let note = self.note.as_deref().unwrap_or_default();
        let note = form.lines("note", note, LONGEST_NOTE);
        let is_unclear = is_unclear(&counts, &compared)
            || practice::differs((&import, &seller), lines.as_ref(), repos)?;
        form.check("note", !note.is_empty() || !is_unclear);
        // Tomorrow, when the old system charged this morning.
        let tomorrow = today.tomorrow().unwrap_or(today);
        let is_off = self.autopay_off_on;
        let is_off = is_off.map_or(!has_members, |day| day <= tomorrow);
        form.check("autopay_off_on", is_off);
        form.finish()?;
        let signed = SignedOff {
            autopay_off_on: self.autopay_off_on,
            note: (!note.is_empty()).then_some(note),
            lines,
        };
        let import = ImportRow {
            signed: Some(signed),
            ..import
        };
        begin(import, Step::Prepare, repos, ask)
    }
}
