//! Reads the system that a studio leaves directly, instead of files. What it says goes the same way
//! as the rows of a file, so all that comes after is the same. We only ever read there.

use std::collections::BTreeMap;

use openmind_contract::imports::{ConnectOldSystem, DirectWay, DisconnectOldSystem, OldAccount};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::import::columns::Columns;
use openmind_core::import::fetch::{Errand, Fetch, Want, Whom, is_due, loses_too_much};
use openmind_core::import::plan::{Fetched, ImportState, Step};
use openmind_core::import::read::{DayOrder, DecimalSign, Writing};
use openmind_core::import::translate::{Reading, is_over, is_used_up, translate};
use openmind_core::import::{ImportPart, ImportSource, Verdict};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::linked::LinkState;
use openmind_core::secret::Secret;
use openmind_core::variable::Variable;
use openmind_ports::database::DbFault;
use openmind_ports::old_system::{self, OldDoor, OldSystem, OldSystems, Page, ToldRow};
use openmind_ports::repos::connections::OldAccountRow;
use openmind_ports::repos::imports::{ImportRow, StagedRow};
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::{FaultKind, ServiceFault};
use serde::{Deserialize, Serialize};

use super::job::{Went, change, in_step};
use super::reading::{add_said_before, read_row};
use super::round::Round;
use super::{begin, found, is_waiting, note, runs_it, waiting};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Said, Stop};
use crate::form::Form;
use crate::run::require;

const LONGEST_SITE: usize = 20;
const LONGEST_USER: usize = 200;
const LONGEST_COUNTRY: usize = 3;
const LOOKED_AT_ONCE: u32 = 500;
/// It let us in and still refuses to answer, so that person may not see enough there.
const NOT_ALLOWED: &str = "not_allowed_there";
/// It answers in a way that we do not know.
const NOT_UNDERSTOOD: &str = "not_understood";
/// So much is gone there that a person should look first.
const GONE_MUCH: &str = "gone_much";
/// It refuses our sign-in.
const SIGNED_OUT: &str = "signed_out_there";

/// What is sealed in the row.
#[derive(Serialize, Deserialize)]
struct Kept {
    user: String,
    password: Token,
    access: Token,
    country_code: Option<String>,
}

fn seal(id: &Id<Connection>, kept: &Kept, ask: &Ask<'_>) -> Result<String, DbFault> {
    let kept = serde_json::to_string(kept).map_err(|_| DbFault::TooLarge)?;
    let kept = Secret::new(kept);
    let root = &ask.secrets.root;
    root.seal(Purpose::ServiceSecret, id.as_str(), &kept, ask.random())
        .map_err(|_| DbFault::TooLarge)
}

/// `None` for what another root key sealed, such as in a copy of the database.
fn unseal(row: &OldAccountRow, root: &RootKey) -> Option<Kept> {
    let sealed = row.sealed.as_deref()?;
    let kept = root.open(Purpose::ServiceSecret, row.id.as_str(), sealed);
    serde_json::from_str(kept.ok()?.reveal()).ok()
}

/// The key that the other company gave to whoever runs this instance. `None`: only files work.
fn key_for(source: ImportSource) -> Option<Variable> {
    match source {
        ImportSource::Mindbody => Some(Variable::MindbodyAppKey),
        ImportSource::Arketa | ImportSource::Csv | ImportSource::Openmind => None,
    }
}

fn app_key<'a>(source: ImportSource, ask: &'a Ask<'_>) -> Option<&'a Secret> {
    ask.secrets.variables.get(key_for(source)?)
}

pub(super) fn way(source: ImportSource, ask: &Ask<'_>) -> DirectWay {
    if key_for(source).is_none() {
        DirectWay::FilesOnly
    } else if app_key(source, ask).is_none() {
        DirectWay::NeedsKey
    } else {
        DirectWay::Open
    }
}

pub(super) fn account(
    import: &ImportRow,
    repos: &dyn Repos,
) -> Result<Option<OldAccount>, DbFault> {
    let row = repos.connections().old_account(&import.merchant)?;
    Ok(row.map(|row| OldAccount {
        needs_sign_in: row.state != LinkState::Working,
        site: row.site,
    }))
}

/// Tries the sign-in there, for someone who may connect it.
pub async fn try_out(
    systems: &dyn OldSystems,
    store: &dyn Store,
    wanted: &ConnectOldSystem,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    require(ask.actor, &wanted.needs())?;
    check(wanted)?;
    let import = change(store, |repos| Ok(waiting(&wanted.import_id, repos)))??;
    let (Some(system), Some(app_key)) = (systems.of(import.source), app_key(import.source, ask))
    else {
        return Err(ProblemCode::NotOpen.into());
    };
    let account = old_system::OldAccount {
        app_key: app_key.clone(),
        site: wanted.site.trim().to_owned(),
        user: wanted.user.trim().to_owned(),
        password: wanted.password.0.clone(),
    };
    match system.sign_in(&account).await {
        Ok(access) => Ok(Said::OldSystem(access)),
        Err(fault) => Err(match fault.kind {
            FaultKind::SignIn => Refusal::wrong("password").into(),
            FaultKind::RateLimited
            | FaultKind::Down
            | FaultKind::Refused
            | FaultKind::NotFound
            | FaultKind::ChangedFormat => ProblemCode::ServiceUnavailable.into(),
        }),
    }
}

fn check(wanted: &ConnectOldSystem) -> Result<(), Refusal> {
    let mut form = Form::default();
    let site = form.text("site", &wanted.site, LONGEST_SITE);
    // It goes into the head of each request.
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    form.check("site", site.bytes().all(is_plain));
    form.text("user", &wanted.user, LONGEST_USER);
    form.check("password", !wanted.password.0.reveal().is_empty());
    let is_number = |code: &String| {
        code.len() <= LONGEST_COUNTRY && code.bytes().all(|digit| digit.is_ascii_digit())
    };
    form.check("country_code", wanted.country_code.iter().all(is_number));
    form.finish()
}

impl Command for ConnectOldSystem {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "connect_old_system",
        path: "/api/v1/imports/connect",
        title: "Connect the old system",
        description: "Keeps the sign-in of someone on the staff at the system that the studio leaves, after it was tried there. We only read with it. It is sealed and never shown again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            site: "-99".to_owned(),
            user: "reader@example.com".to_owned(),
            password: Token(Secret::new("a-long-password".to_owned())),
            country_code: Some("1".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let Some(Said::OldSystem(access)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        let import = waiting(&self.import_id, repos)?;
        let before = repos.connections().old_account(&import.merchant)?;
        // Whoever only types the password again takes nothing back that was said before.
        let kept = before
            .as_ref()
            .and_then(|row| unseal(row, &ask.secrets.root));
        let code = self
            .country_code
            .clone()
            .or(kept.and_then(|kept| kept.country_code));
        let id = before.map_or_else(|| ask.new_id(), |row| Ok(row.id))?;
        let kept = Kept {
            user: self.user.trim().to_owned(),
            password: self.password.clone(),
            access: Token(access.clone()),
            country_code: code.filter(|code| !code.is_empty()),
        };
        let row = OldAccountRow {
            sealed: Some(seal(&id, &kept, ask)?),
            id,
            merchant: import.merchant.clone(),
            source: import.source,
            site: self.site.trim().to_owned(),
            state: LinkState::Working,
        };
        repos.connections().keep_old_account(&row, ask.now)?;
        note(&import.id, repos, ask)?;
        Ok(Done {})
    }
}

/// Forgets how to open it. There is nothing to give back there: the person can change their
/// password.
pub(super) fn forget(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(row) = repos.connections().old_account(merchant)? else {
        return Ok(());
    };
    let row = OldAccountRow {
        sealed: None,
        state: LinkState::Removed,
        ..row
    };
    repos.connections().keep_old_account(&row, ask.now)
}

impl Command for DisconnectOldSystem {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "disconnect_old_system",
        path: "/api/v1/imports/disconnect",
        title: "Disconnect the old system",
        description: "Forgets the sign-in at the system that the studio leaves, and stops reading it. What was read stays.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let import = found(&self.import_id, repos)?;
        forget(&import.merchant, repos, ask)?;
        if matches!(import.step, Some(Step::Fetch(_))) {
            repos.imports().change(&ImportRow {
                step: None,
                fault: None,
                counts: repos.imports().counts(&import.id)?,
                ..import.clone()
            })?;
        }
        note(&import.id, repos, ask)?;
        Ok(Done {})
    }
}

/// What to ask, this time.
fn questions(import: &ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Fetch, Stop> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|studio| studio.id == import.studio);
    let zone = studio.ok_or(ProblemCode::NotFound)?.time_zone;
    let today = zone.day(ask.now);
    Ok(match &import.fetched {
        Some(last) => Fetch::news(today, zone.day(last.at)),
        None => Fetch::whole(today),
    })
}

/// Someone asks for a reading.
pub(super) fn begin_reading(
    import: ImportRow,
    is_whole: bool,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    let account = repos.connections().old_account(&import.merchant)?;
    let is_open = account.is_some_and(|row| row.state == LinkState::Working);
    if !is_open || way(import.source, ask) != DirectWay::Open {
        return Err(Refusal::fields(&[("account", FieldCode::Missing)]).into());
    }
    let asked = ImportRow {
        fetched: import.fetched.clone().filter(|_| !is_whole),
        ..import.clone()
    };
    let fetch = questions(&asked, repos, ask)?;
    let round = import.round.saturating_add(1);
    begin(
        ImportRow { round, ..import },
        Step::Fetch(fetch),
        repos,
        ask,
    )
}

/// Once a day it is read again by itself, for as long as the studio runs there. Answers whether a
/// reading began.
pub(super) fn begin_due(
    all: &[ImportRow],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    for import in all {
        let is_there = matches!(import.state, ImportState::Open | ImportState::Applied);
        let is_stopped = [NOT_ALLOWED, NOT_UNDERSTOOD, GONE_MUCH];
        let is_stopped = import
            .fault
            .as_deref()
            .is_some_and(|it| is_stopped.contains(&it));
        let last = import
            .fetched
            .as_ref()
            .filter(|last| is_due(last.at, ask.now));
        if !is_there || is_stopped || last.is_none() {
            continue;
        }
        let account = repos.connections().old_account(&import.merchant)?;
        let is_open = account.is_some_and(|row| row.state == LinkState::Working);
        if !is_open || way(import.source, ask) != DirectWay::Open {
            continue;
        }
        let Ok(mut fetch) = questions(import, repos, ask) else {
            continue;
        };
        // What waits for a person already must not come over with it.
        let counts = repos.imports().counts(&import.id)?;
        fetch.by_itself = !counts.iter().any(|count| is_waiting(count.verdict));
        repos.imports().change(&ImportRow {
            round: import.round.saturating_add(1),
            step: Some(Step::Fetch(fetch)),
            fault: None,
            ..import.clone()
        })?;
        note(&import.id, repos, ask)?;
        return Ok(true);
    }
    Ok(false)
}

/// How one question went.
enum Heard {
    Page(Page),
    /// A person has to do something first.
    Stop(&'static str),
}

/// The account, opened with what we have.
struct Opened<'a> {
    system: &'a dyn OldSystem,
    app_key: &'a Secret,
    row: OldAccountRow,
    kept: Kept,
}

impl Opened<'_> {
    fn door(&self) -> OldDoor<'_> {
        OldDoor {
            app_key: self.app_key,
            site: &self.row.site,
            access: &self.kept.access.0,
        }
    }

    async fn sign_in_again(&mut self) -> Result<(), ServiceFault> {
        let account = old_system::OldAccount {
            app_key: self.app_key.clone(),
            site: self.row.site.clone(),
            user: self.kept.user.clone(),
            password: self.kept.password.0.clone(),
        };
        self.kept.access = Token(self.system.sign_in(&account).await?);
        Ok(())
    }
}

/// `None`: there is no account that we could open.
fn open<'a>(
    store: &dyn Store,
    systems: &'a dyn OldSystems,
    import: &ImportRow,
    ask: &'a Ask<'_>,
) -> Result<Option<Opened<'a>>, DbFault> {
    let row = change(store, |repos| {
        repos.connections().old_account(&import.merchant)
    })?;
    let Some(row) = row.filter(|row| row.state == LinkState::Working) else {
        return Ok(None);
    };
    let Some(kept) = unseal(&row, &ask.secrets.root) else {
        // It would not open tomorrow either. A person signs in there again.
        let after = OldAccountRow {
            state: LinkState::NeedsSignIn,
            ..row.clone()
        };
        keep_account(store, &row, &after, ask)?;
        return Ok(None);
    };
    let way = systems.of(import.source).zip(app_key(import.source, ask));
    Ok(way.map(|(system, app_key)| Opened {
        system,
        app_key,
        row,
        kept,
    }))
}

/// Keeps what the account became, unless a person connected another meanwhile.
fn keep_account(
    store: &dyn Store,
    before: &OldAccountRow,
    after: &OldAccountRow,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    change(store, |repos| {
        let now = repos.connections().old_account(&before.merchant)?;
        if now.as_ref() == Some(before) {
            repos.connections().keep_old_account(after, ask.now)?;
        }
        Ok(())
    })
}

/// Asks, and signs in again if the door is closed by now.
async fn hear(
    store: &dyn Store,
    opened: &mut Opened<'_>,
    (want, today): (&Want, jiff::civil::Date),
    ask: &Ask<'_>,
) -> Result<Heard, DbFault> {
    let mut answer = opened.system.ask(opened.door(), want, today).await;
    let is_closed = |answer: &Result<Page, ServiceFault>| {
        let fault = answer.as_ref().err();
        fault.is_some_and(|fault| fault.kind == FaultKind::SignIn)
    };
    if is_closed(&answer) {
        match opened.sign_in_again().await {
            Ok(()) => {
                let row = OldAccountRow {
                    sealed: Some(seal(&opened.row.id, &opened.kept, ask)?),
                    ..opened.row.clone()
                };
                keep_account(store, &opened.row, &row, ask)?;
                opened.row = row;
                answer = opened.system.ask(opened.door(), want, today).await;
            }
            Err(fault) if fault.kind == FaultKind::SignIn => {
                let state = LinkState::NeedsSignIn;
                let row = OldAccountRow {
                    state,
                    ..opened.row.clone()
                };
                keep_account(store, &opened.row, &row, ask)?;
                return Ok(Heard::Stop(SIGNED_OUT));
            }
            Err(fault) => answer = Err(fault),
        }
    }
    match answer {
        Ok(page) => Ok(Heard::Page(page)),
        Err(fault) => meant(&fault, want),
    }
}

fn meant(fault: &ServiceFault, want: &Want) -> Result<Heard, DbFault> {
    match fault.kind {
        // The job comes back later.
        FaultKind::RateLimited | FaultKind::Down => Err(DbFault::Unavailable),
        FaultKind::SignIn => Ok(Heard::Stop(NOT_ALLOWED)),
        // Someone was deleted there since we read the list.
        FaultKind::NotFound if matches!(want, Want::Passes { .. } | Want::Visits { .. }) => {
            Ok(Heard::Page(Page::default()))
        }
        FaultKind::NotFound | FaultKind::Refused | FaultKind::ChangedFormat => {
            Ok(Heard::Stop(NOT_UNDERSTOOD))
        }
    }
}

/// Asks the next question, and keeps what it brought together with what to ask then.
pub(super) async fn fetch(
    (store, systems): (&dyn Store, &dyn OldSystems),
    import: &ImportRow,
    fetch: &Fetch,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(Errand::Ask(want)) = fetch.next() else {
        return in_step((store, import), ask, |repos| {
            go_on(fetch.clone(), import, repos, ask)
        });
    };
    let today = change(store, |repos| {
        let round = Round::new(import, repos, ask)?;
        Ok(round.studio.time_zone.day(ask.now))
    })?;
    let opened = open(store, systems, import, ask)?;
    let (heard, writing) = match opened {
        None => (Heard::Stop(SIGNED_OUT), None),
        Some(mut opened) => {
            let heard = hear(store, &mut opened, (want, today), ask).await?;
            (heard, Some((opened.system, opened.kept.country_code)))
        }
    };
    in_step((store, import), ask, |repos| match (&heard, &writing) {
        (Heard::Page(page), Some((system, country))) => {
            let round = Round::new(import, repos, ask)?;
            keep(&page.rows, *system, country.as_deref(), &round)?;
            let after = fetch.clone().answered(page.next, page.booked.clone());
            go_on(after, import, repos, ask)
        }
        (Heard::Stop(why), _) => Ok(stopped(import, why)),
        (Heard::Page(_), None) => Ok(stopped(import, SIGNED_OUT)),
    })
}

fn stopped(import: &ImportRow, why: &str) -> Went {
    Went::from(ImportRow {
        step: None,
        fault: Some(why.to_owned()),
        ..import.clone()
    })
}

/// Finds the next question. When there is none, the rows are looked at as those of files are.
fn go_on(
    mut fetch: Fetch,
    import: &ImportRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Went, DbFault> {
    let imports = repos.imports();
    loop {
        fetch = match fetch.next() {
            Some(Errand::Ask(_)) => {
                return Ok(Went::from(ImportRow {
                    step: Some(Step::Fetch(fetch)),
                    fault: None,
                    ..import.clone()
                }));
            }
            Some(Errand::SalesSince(_)) => fetch.of_months(),
            Some(Errand::Each { whom, after, .. }) => {
                let after = after.as_deref();
                let person = match whom {
                    Whom::All => imports.next_client(&import.id, after)?,
                    Whom::Met => imports.next_met(&import.id, import.round, after)?,
                };
                fetch.of_client(person)
            }
            None => {
                return Ok(Went::from(ImportRow {
                    step: Some(Step::Sweep),
                    fault: None,
                    fetched: Some(Fetched {
                        at: ask.now,
                        round: import.round,
                        covers: fetch.covers().to_vec(),
                        goes_on: fetch.by_itself && import.state == ImportState::Applied,
                    }),
                    ..import.clone()
                }));
            }
        };
    }
}

/// The same way as the rows of a file go. A row that comes twice is the same thing seen twice,
/// because each has its own id.
fn keep(
    rows: &[ToldRow],
    system: &dyn OldSystem,
    country: Option<&str>,
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let import = round.import;
    let writing = Writing {
        days: DayOrder::MonthFirst,
        decimals: DecimalSign::Point,
        country_code: country.map(str::to_owned),
    };
    for row in rows {
        let fields = system.tells(row.part);
        let columns: Columns = fields.iter().copied().zip(0..).collect();
        let cells = fields.iter().map(|field| row.told.get(field).cloned());
        let cells: Vec<String> = cells.map(Option::unwrap_or_default).collect();
        let reading = Reading {
            part: row.part,
            columns: &columns,
            writing: &writing,
            zone: &round.studio.time_zone,
            today: round.today,
        };
        let Some(mut said) = translate(&cells, reading) else {
            continue;
        };
        if !row.part.is_history() && import.round > 1 {
            add_said_before(&mut said, (row.part, &columns), round)?;
        }
        let new = read_row(row.part, said);
        round.repos.imports().keep(&import.id, &new, import.round)?;
    }
    Ok(())
}

/// How much of each part went that was still to come. A class that is over or a pass that is used up
/// goes every day.
fn missed(round: &Round<'_>) -> Result<BTreeMap<ImportPart, u32>, DbFault> {
    let mut missed = BTreeMap::new();
    for part in ImportPart::ALL {
        let mut last: Option<StagedRow> = None;
        loop {
            let after = last.as_ref();
            let after = after.map(|row| (row.sort.as_str(), row.outside_id.as_str()));
            let imports = round.repos.imports();
            let rows = imports.rows(
                &round.import.id,
                (part, Verdict::Gone),
                after,
                LOOKED_AT_ONCE,
            )?;
            let is_missed = |row: &&StagedRow| {
                !is_over(part, &row.record, round.today) && !is_used_up(part, &row.record)
            };
            let count = u32::try_from(rows.iter().filter(is_missed).count()).unwrap_or(u32::MAX);
            let sum: &mut u32 = missed.entry(part).or_default();
            *sum = sum.saturating_add(count);
            last = rows.into_iter().next_back();
            if last.is_none() {
                break;
            }
        }
    }
    Ok(missed)
}

/// What comes after the rows were looked at. By itself it goes on only with what was brought over
/// before, and not when much is gone.
pub(super) fn after_check(round: &Round<'_>) -> Result<ImportRow, DbFault> {
    let import = round.import;
    let rests = ImportRow {
        step: None,
        fault: None,
        ..import.clone()
    };
    let last = import.fetched.as_ref();
    let goes_on = last.is_some_and(|last| last.goes_on && last.round == import.round);
    if !goes_on {
        return Ok(rests);
    }
    let counts = round.repos.imports().counts(&import.id)?;
    Ok(if loses_too_much(&counts, &missed(round)?) {
        ImportRow {
            fault: Some(GONE_MUCH.to_owned()),
            ..rests
        }
    } else {
        ImportRow {
            step: Some(Step::Prepare),
            ..rests
        }
    })
}
