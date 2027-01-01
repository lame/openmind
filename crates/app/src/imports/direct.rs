//! Reads the system that a studio leaves directly, instead of files. What it says goes the same way
//! as the rows of a file, so all that comes after is the same. We only ever read there.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::imports::{
    ConnectOldSystem, DirectWay, DisconnectOldSystem, HearOldSystem, OldAccount, OldNotices,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::import::columns::{Columns, Field};
use openmind_core::import::fetch::{
    Errand, Fetch, FetchKind, SOON, SOON_A_DAY, Want, Whom, around_today, classes_to_ask, is_due,
    is_too_old, loses_too_much,
};
use openmind_core::import::notice::{booked_at, is_quiet};
use openmind_core::import::plan::{Fetched, ImportState, Soon, Step};
use openmind_core::import::read::{DayOrder, DecimalSign, Writing};
use openmind_core::import::record::{OutsideBooking, Record};
use openmind_core::import::translate::{Reading, Translated, is_over, is_used_up, translate};
use openmind_core::import::{ImportPart, ImportSource, Verdict};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::linked::LinkState;
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_ports::database::DbFault;
use openmind_ports::old_system::{self, OldDoor, OldSystem, OldSystems, Page, ToldRow};
use openmind_ports::repos::connections::OldAccountRow;
use openmind_ports::repos::imports::{ImportRow, KeptRow, StagedRow};
use openmind_ports::repos::old_notices::OldBooking;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::{FaultKind, ServiceFault};
use serde::{Deserialize, Serialize};

use super::erased;
use super::job::{Went, change, in_step};
use super::reading::{add_said_before, read_row};
use super::round::{Not, Round};
use super::{begin, found, note, runs_it, waiting};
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
pub(super) struct Kept {
    user: String,
    password: Token,
    access: Token,
    country_code: Option<String>,
    #[serde(default)]
    pub(super) notices: Option<HearsWith>,
}

/// The key that the old system signs its notices with, and since when we have it.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct HearsWith {
    pub(super) key: Token,
    pub(super) since: Timestamp,
}

pub(super) fn seal(id: &Id<Connection>, kept: &Kept, ask: &Ask<'_>) -> Result<String, DbFault> {
    let kept = serde_json::to_string(kept).map_err(|_| DbFault::TooLarge)?;
    let kept = Secret::new(kept);
    let root = &ask.secrets.root;
    root.seal(Purpose::ServiceSecret, id.as_str(), &kept, ask.random())
        .map_err(|_| DbFault::TooLarge)
}

/// `None` for what another root key sealed, such as in a copy of the database.
pub(super) fn unseal(row: &OldAccountRow, root: &RootKey) -> Option<Kept> {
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
    ask: &Ask<'_>,
) -> Result<Option<OldAccount>, DbFault> {
    let Some(row) = repos.connections().old_account(&import.merchant)? else {
        return Ok(None);
    };
    let kept = unseal(&row, &ask.secrets.root);
    let hears = kept.as_ref().and_then(|kept| kept.notices.as_ref());
    let sums = repos.old_notices().sums(&import.id)?;
    let (compared, differed) = repos.practice().of_bookings(&import.id)?;
    let quiet = is_quiet(
        hears.map(|hears| hears.since),
        sums.last_at,
        sums.last_unheard_at,
        ask.now,
    );
    let address = format!("{}/hooks/old/{}", ask.origin, row.id);
    Ok(Some(OldAccount {
        needs_sign_in: row.state != LinkState::Working,
        site: row.site,
        notices: OldNotices {
            address,
            has_key: hears.is_some(),
            last_at: sums.last_at,
            compared,
            differed,
            unheard: sums.unheard,
            unread: sums.unknown,
            unread_fields: sums.unknown_fields,
            is_quiet: quiet,
        },
    }))
}

/// Whether the key with which the old system signs its notices is set.
pub(super) fn hears_notices(
    import: &ImportRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    let Some(row) = repos.connections().old_account(&import.merchant)? else {
        return Ok(false);
    };
    let kept = unseal(&row, &ask.secrets.root);
    Ok(kept.is_some_and(|kept| kept.notices.is_some()))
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
        let old = before
            .as_ref()
            .and_then(|row| unseal(row, &ask.secrets.root));
        let code = self
            .country_code
            .clone()
            .or_else(|| old.as_ref().and_then(|kept| kept.country_code.clone()));
        let site = self.site.trim().to_owned();
        let same_site = before.as_ref().is_some_and(|row| row.site == site);
        let notices = old.filter(|_| same_site).and_then(|kept| kept.notices);
        let id = before.map_or_else(|| ask.new_id(), |row| Ok(row.id))?;
        let kept = Kept {
            user: self.user.trim().to_owned(),
            password: self.password.clone(),
            access: Token(access.clone()),
            country_code: code.filter(|code| !code.is_empty()),
            notices,
        };
        let row = OldAccountRow {
            sealed: Some(seal(&id, &kept, ask)?),
            id,
            merchant: import.merchant.clone(),
            source: import.source,
            site,
            state: LinkState::Working,
        };
        repos.connections().keep_old_account(&row, ask.now)?;
        note(&import.id, repos, ask)?;
        Ok(Done {})
    }
}

const SHORTEST_KEY: usize = 16;
const LONGEST_KEY: usize = 200;

fn check_key(key: Option<&Token>) -> Result<Option<Token>, Refusal> {
    let Some(key) = key else {
        return Ok(None);
    };
    let mut form = Form::default();
    let trimmed = key.0.reveal().trim();
    let text = form.text("key", trimmed, LONGEST_KEY);
    // What is empty or holds a control character was refused already.
    if !text.is_empty() && !text.contains(char::is_control) {
        let is_plain = text.bytes().all(|byte| byte.is_ascii_graphic());
        form.check("key", is_plain && text.len() >= SHORTEST_KEY);
    }
    form.finish()?;
    Ok(Some(Token(Secret::new(text))))
}

fn since_for(before: Option<&HearsWith>, key: &Token, now: Timestamp) -> Timestamp {
    before
        .filter(|old| old.key == *key)
        .map_or(now, |old| old.since)
}

/// Keeps the key that the old system signs its notices with.
impl Command for HearOldSystem {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "hear_old_system",
        path: "/api/v1/imports/notices",
        title: "Hear of bookings at once",
        description: "Keeps the key that the old system signs its notices of bookings and cancels with, so that we hear of them at once. We only listen, and never write there. It is sealed and never shown again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
            key: Some(Token(Secret::new("a-made-up-signing-key".to_owned()))),
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let import = found(&self.import_id, repos)?;
        if !matches!(import.state, ImportState::Open | ImportState::Applied) {
            return Err(ProblemCode::NotOpen.into());
        }
        let missing = || Refusal::fields(&[("account", FieldCode::Missing)]);
        let row = repos
            .connections()
            .old_account(&import.merchant)?
            .ok_or_else(missing)?;
        let key = check_key(self.key.as_ref())?;
        let before = unseal(&row, &ask.secrets.root).ok_or_else(missing)?;
        let notices = key.map(|key| HearsWith {
            since: since_for(before.notices.as_ref(), &key, ask.now),
            key,
        });
        let kept = Kept { notices, ..before };
        let sealed = Some(seal(&row.id, &kept, ask)?);
        let row = OldAccountRow { sealed, ..row };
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
    let mut fetch = match &import.fetched {
        Some(last) => Fetch::news(today, zone.day(last.at)),
        None => Fetch::whole(today),
    };
    fetch.began_at = Some(ask.now);
    Ok(fetch)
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

/// Whether a reading began, and when the next class waits to be asked for.
pub(super) struct Begun {
    pub(super) began: bool,
    pub(super) due: Option<Timestamp>,
}

fn none() -> Begun {
    Begun {
        began: false,
        due: None,
    }
}

fn stopped_by_fault(import: &ImportRow) -> bool {
    let is_stopped = [NOT_ALLOWED, NOT_UNDERSTOOD, GONE_MUCH];
    import
        .fault
        .as_deref()
        .is_some_and(|it| is_stopped.contains(&it))
}

/// The account that we may read, while the way is open.
fn working_account(
    import: &ImportRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<OldAccountRow>, DbFault> {
    let account = repos.connections().old_account(&import.merchant)?;
    let is_open = account
        .as_ref()
        .is_some_and(|row| row.state == LinkState::Working);
    let is_readable = is_open && way(import.source, ask) == DirectWay::Open;
    Ok(account.filter(|_| is_readable))
}

/// Once a day it is read again by itself, and between those, soon after notices. Answers whether a
/// reading began, and when the next quick one is due.
pub(super) fn begin_due(
    all: &[ImportRow],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Begun, DbFault> {
    let mut due: Option<Timestamp> = None;
    for import in all {
        let begun = begin_one(import, repos, ask)?;
        if begun.began {
            return Ok(begun);
        }
        if let Some(at) = begun.due {
            due = Some(due.map_or(at, |earlier| earlier.min(at)));
        }
    }
    Ok(Begun { began: false, due })
}

fn begin_one(import: &ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Begun, DbFault> {
    let is_there = matches!(import.state, ImportState::Open | ImportState::Applied);
    if !is_there || stopped_by_fault(import) {
        return Ok(none());
    }
    let Some(account) = working_account(import, repos, ask)? else {
        return Ok(none());
    };
    let is_daily = import
        .fetched
        .as_ref()
        .is_some_and(|last| is_due(last.at, ask.now));
    if is_daily {
        return daily_begun(import, repos, ask);
    }
    begin_soon(import, &account, repos, ask)
}

fn daily_begun(import: &ImportRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Begun, DbFault> {
    let Ok(mut fetch) = questions(import, repos, ask) else {
        return Ok(none());
    };
    // What waits for a person already must not come over with it.
    fetch.by_itself = !waits_for_person(import, repos)?;
    repos.imports().change(&ImportRow {
        round: import.round.saturating_add(1),
        step: Some(Step::Fetch(fetch)),
        fault: None,
        ..import.clone()
    })?;
    note(&import.id, repos, ask)?;
    Ok(Begun {
        began: true,
        due: None,
    })
}

fn begin_soon(
    import: &ImportRow,
    account: &OldAccountRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Begun, DbFault> {
    let Some(kept) = unseal(account, &ask.secrets.root) else {
        return Ok(none());
    };
    if import.state != ImportState::Applied || kept.notices.is_none() {
        return Ok(none());
    }
    if waits_for_person(import, repos)? {
        return Ok(none());
    }
    let Some(fetched) = import.fetched.as_ref() else {
        return Ok(none());
    };
    let round = Round::new(import, repos, ask)?;
    let today = round.studio.time_zone.day(ask.now);
    let since = since_for_soon(fetched);
    let heard = repos
        .old_notices()
        .classes_since(&import.id, since, SOON_A_DAY)?;
    let waiting = waiting_heard(fetched, &heard);
    let waiting = known_classes(&round, waiting, today)?;
    let allowed = classes_to_ask(fetched.soon.as_ref(), today);
    if allowed == 0 {
        return Ok(none());
    }
    let Some((_, oldest)) = waiting.first() else {
        return Ok(none());
    };
    let ready_at = after(*oldest, SOON);
    if ready_at > ask.now {
        return Ok(Begun {
            began: false,
            due: Some(ready_at),
        });
    }
    start_soon(&round, (fetched, waiting, allowed), repos, ask)
}

fn since_for_soon(fetched: &Fetched) -> Timestamp {
    let base = fetched.began_at.unwrap_or(fetched.at);
    fetched
        .soon
        .as_ref()
        .map_or(base, |soon| base.max(soon.began_at))
}

/// What waits for a quick reading: the classes left out before and those heard since it began,
/// each once with the older moment, oldest first. A class that a daily reading saw is dropped.
fn waiting_heard(fetched: &Fetched, heard: &[(String, Timestamp)]) -> Vec<(String, Timestamp)> {
    let daily_from = fetched.began_at.unwrap_or(fetched.at);
    let left = fetched
        .soon
        .as_ref()
        .map_or(&[][..], |soon| soon.left.as_slice());
    let mut moments: BTreeMap<String, Timestamp> = BTreeMap::new();
    for (id, at) in left.iter().chain(heard.iter()) {
        if *at < daily_from {
            continue;
        }
        let older = moments.get(id).map_or(*at, |was| (*was).min(*at));
        moments.insert(id.clone(), older);
    }
    let mut waiting: Vec<(String, Timestamp)> = moments.into_iter().collect();
    waiting.sort_by_key(|(_, at)| *at);
    waiting
}

fn known_classes(
    round: &Round<'_>,
    heard: Vec<(String, Timestamp)>,
    today: Date,
) -> Result<Vec<(String, Timestamp)>, DbFault> {
    let mut waiting = Vec::new();
    for (id, heard_at) in heard {
        let row = round.row(ImportPart::Sessions, (Some(&id), None), Field::SessionId);
        let day = match row {
            Ok(row) => row.record.day(Field::Day),
            Err(Not::Db(fault)) => return Err(fault),
            Err(Not::Because(_) | Not::Now(_)) => None,
        };
        if day.is_some_and(|day| !is_too_old(day, today)) {
            waiting.push((id, heard_at));
        }
    }
    Ok(waiting)
}

fn start_soon(
    round: &Round<'_>,
    (fetched, waiting, allowed): (&Fetched, Vec<(String, Timestamp)>, usize),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Begun, DbFault> {
    let import = round.import;
    let today = round.studio.time_zone.day(ask.now);
    let (chosen, rest) = waiting.split_at(allowed.min(waiting.len()));
    let ids: Vec<String> = chosen.iter().map(|(id, _)| id.clone()).collect();
    let began_at = ask.now;
    let new_round = import.round.saturating_add(1);
    let asked = fetched
        .soon
        .as_ref()
        .filter(|soon| soon.day == today)
        .map_or(0, |soon| soon.asked);
    let soon = Soon {
        at: began_at,
        began_at,
        round: new_round,
        classes: ids.clone(),
        left: rest.to_vec(),
        goes_on: true,
        day: today,
        asked,
        is_over: false,
        stopped: false,
    };
    let mut fetch = Fetch::classes(ids, around_today(today));
    fetch.by_itself = true;
    fetch.began_at = Some(began_at);
    let fetched = Fetched {
        soon: Some(soon),
        ..fetched.clone()
    };
    repos.imports().change(&ImportRow {
        round: new_round,
        step: Some(Step::Fetch(fetch)),
        fault: None,
        fetched: Some(fetched),
        ..import.clone()
    })?;
    note(&import.id, repos, ask)?;
    Ok(Begun {
        began: true,
        due: None,
    })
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

/// What a page of the old system brings, and from where.
struct FromOld<'a> {
    system: &'a dyn OldSystem,
    country: Option<String>,
    since: Option<Timestamp>,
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
            let from = FromOld {
                system: opened.system,
                country: opened.kept.country_code.clone(),
                since: opened.kept.notices.as_ref().map(|hears| hears.since),
            };
            (heard, Some(from))
        }
    };
    in_step((store, import), ask, |repos| match (&heard, &writing) {
        (Heard::Page(page), Some(from)) => {
            let round = Round::new(import, repos, ask)?;
            keep(&page.rows, from, &round)?;
            let named = named_classes(&page.rows);
            let after = fetch
                .clone()
                .answered_named(page.next, &named, page.booked.clone());
            go_on(after, import, repos, ask)
        }
        (Heard::Stop(why), _) => Ok(stopped(import, why)),
        (Heard::Page(_), None) => Ok(stopped(import, SIGNED_OUT)),
    })
}

/// A quick reading that stopped leaves all its classes to the next one.
pub(super) fn stopped_soon(import: &ImportRow, fetch: &Fetch) -> Option<Fetched> {
    if fetch.kind != FetchKind::Classes {
        return None;
    }
    let mut fetched = import.fetched.clone()?;
    let soon = fetched.soon.as_mut()?;
    let began_at = soon.began_at;
    let mut left = soon.left.clone();
    for id in &soon.classes {
        left.push((id.clone(), began_at));
    }
    soon.classes.clear();
    soon.left = left;
    soon.asked = soon.asked.saturating_add(fetch.asked);
    soon.is_over = true;
    soon.stopped = true;
    Some(fetched)
}

/// The round of a quick reading that stopped, if there was one.
fn stopped_round(import: &ImportRow) -> Option<u32> {
    let soon = import.fetched.as_ref()?.soon.as_ref()?;
    soon.stopped.then_some(soon.round)
}

/// Whether a row waits for a person. The rows of a stopped quick reading do not.
fn waits_for_person(import: &ImportRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    match stopped_round(import) {
        Some(round) => repos.imports().has_waiting_apart(&import.id, round),
        None => repos.imports().has_waiting(&import.id),
    }
}

/// What a step that stopped leaves of a quick reading.
pub(super) fn stopped_fetched(import: &ImportRow) -> Option<Fetched> {
    let Some(Step::Fetch(fetch)) = import.step.as_ref() else {
        return import.fetched.clone();
    };
    stopped_soon(import, fetch).or_else(|| import.fetched.clone())
}

fn stopped(import: &ImportRow, why: &str) -> Went {
    Went::from(ImportRow {
        step: None,
        fault: Some(why.to_owned()),
        fetched: stopped_fetched(import),
        ..import.clone()
    })
}

/// The classes that a page about classes named.
fn named_classes(rows: &[ToldRow]) -> Vec<String> {
    let sessions = rows.iter().filter(|row| row.part == ImportPart::Sessions);
    sessions
        .filter_map(|row| row.told.get(&Field::SessionId).cloned())
        .collect()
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
            None => return Ok(Went::from(finished(&fetch, import, ask))),
        };
    }
}

/// Keeps what the reading came to, and moves on to look at its rows.
fn finished(fetch: &Fetch, import: &ImportRow, ask: &Ask<'_>) -> ImportRow {
    let goes_on = fetch.by_itself && import.state == ImportState::Applied;
    let fetched = match fetch.kind {
        FetchKind::Classes => finished_soon(fetch, import, goes_on, ask.now),
        FetchKind::Whole | FetchKind::News => Fetched {
            at: ask.now,
            round: import.round,
            covers: fetch.covers().to_vec(),
            began_at: fetch.began_at,
            goes_on,
            soon: import.fetched.as_ref().and_then(|last| last.soon.clone()),
        },
    };
    ImportRow {
        step: Some(Step::Sweep),
        fault: None,
        fetched: Some(fetched),
        ..import.clone()
    }
}

/// A quick reading leaves the daily one as it was, and only notes what it read.
fn finished_soon(fetch: &Fetch, import: &ImportRow, goes_on: bool, now: Timestamp) -> Fetched {
    let mut fetched = import.fetched.clone().unwrap_or(Fetched {
        at: now,
        round: import.round,
        covers: Vec::new(),
        began_at: fetch.began_at,
        goes_on,
        soon: None,
    });
    if let Some(soon) = fetched.soon.as_mut() {
        soon.at = now;
        soon.goes_on = goes_on;
        soon.classes.clone_from(&fetch.read);
        soon.asked = soon.asked.saturating_add(fetch.asked);
    }
    fetched
}

/// The same way as the rows of a file go. A row that comes twice is the same thing seen twice,
/// because each has its own id.
fn keep(rows: &[ToldRow], from: &FromOld<'_>, round: &Round<'_>) -> Result<(), DbFault> {
    let import = round.import;
    let writing = Writing {
        days: DayOrder::MonthFirst,
        decimals: DecimalSign::Point,
        country_code: from.country.clone(),
    };
    for row in rows {
        let fields = from.system.tells(row.part);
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
        if erased::is_erased(row.part, &said.record, round)? {
            continue;
        }
        if !row.part.is_history() && import.round > 1 {
            add_said_before(&mut said, (row.part, &columns), round)?;
        }
        let notice = notice_booked_at(&mut said, row.part, round)?;
        let new = read_row(row.part, said, &round.ask.secrets.root);
        let outside_id = new.outside_id.clone();
        let kept = round.repos.imports().keep(&import.id, &new, import.round)?;
        keep_notice_time(
            round,
            (notice, from.since),
            (&outside_id, kept),
            &new.record,
        )?;
    }
    Ok(())
}

/// Sets `BookedAt` from the notices when a booking has none. `Some(true)` means a time was found.
fn notice_booked_at(
    said: &mut Translated,
    part: ImportPart,
    round: &Round<'_>,
) -> Result<Option<bool>, DbFault> {
    if part != ImportPart::Bookings {
        return Ok(None);
    }
    let is_cancelled = matches!(
        said.record.booking_state(),
        Some(OutsideBooking::Cancelled | OutsideBooking::LateCancelled)
    );
    if is_cancelled || said.record.text(Field::BookedAt).is_some() {
        return Ok(None);
    }
    let id = said.record.outside_id(part);
    let booking = OldBooking {
        id: &id,
        class: said.record.text(Field::SessionId),
        person: said.record.text(Field::PersonId),
    };
    let notices = round.repos.old_notices().of(&round.import.id, &booking)?;
    let Some(at) = booked_at(&notices) else {
        return Ok(Some(false));
    };
    said.record.set(Field::BookedAt, at.to_string());
    Ok(Some(true))
}

fn keep_notice_time(
    round: &Round<'_>,
    (notice, since): (Option<bool>, Option<Timestamp>),
    (outside_id, kept): (&str, KeptRow),
    record: &Record,
) -> Result<(), DbFault> {
    match notice {
        Some(true) => round
            .repos
            .old_notices()
            .found(&round.import.id, outside_id),
        Some(false) => miss_notice(round, since, (outside_id, kept), record),
        None => Ok(()),
    }
}

fn miss_notice(
    round: &Round<'_>,
    since: Option<Timestamp>,
    (outside_id, kept): (&str, KeptRow),
    record: &Record,
) -> Result<(), DbFault> {
    let Some(since) = since.filter(|_| matches!(kept, KeptRow::New)) else {
        return Ok(());
    };
    if is_over(ImportPart::Bookings, record, round.today) {
        return Ok(());
    }
    let last = round
        .repos
        .practice()
        .last_read(&round.import.id, ImportPart::Bookings)?;
    let is_heard = last.is_some_and(|last| last >= since);
    if !is_heard {
        return Ok(());
    }
    round
        .repos
        .old_notices()
        .miss(&round.import.id, outside_id, round.ask.now)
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
    let goes_on = round.soon().is_some_and(|soon| soon.goes_on)
        || import
            .fetched
            .as_ref()
            .is_some_and(|last| last.goes_on && last.round == import.round);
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
