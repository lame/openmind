//! The upkeep door: what the installer asks of an instance, also when its last upgrade failed.

use jiff::{SignedDuration, Timestamp};
use openmind_app::restore::{self, RestoreFault, kept};
use openmind_app::sign_in::SHORTEST_SET_UP_CODE;
use openmind_app::upkeep;
use openmind_app::variables::live_values;
use openmind_contract::problem::ProblemCode;
use openmind_contract::upkeep::{
    BackupAsked, DatabaseState, HeldBack, HeldKind, InstanceState, KeptBackups, Keys, LedgerFacts,
    LedgerProof, LedgerSet, MovingInfo, WayBack,
};
use openmind_core::id::{Backup, Id};
use openmind_core::keys::{RootKey, token_hash};
use openmind_core::sign_in::after;
use openmind_core::variable::{Values, Variable};
use openmind_platform::ambient::WorkerClock;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{Archive, Copier, Held, HeldGoes, Replacer};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Store;
use openmind_store::migrations;
use openmind_store::way_back;
use worker::{Env, Method, Request, Response, Result};

use crate::company_store::CompanyStore;
use crate::records::Records;
use crate::routes;
use crate::settings::{self, LedgerSetting};

/// All addresses of the door, for the installer only.
pub(crate) const FOLDER: &str = "/api/upkeep/";
/// Where the installer leaves an object named by the hash of its key, one for each visit: in the bucket, which only the owner of the account
/// can write to from outside. It is no secret of the Worker, because Cloudflare takes no new secret
/// after an older version was put back.
const DOOR: &str = "upkeep/door/";
/// Counted from when the bucket got it. An upgrade with its backup takes less.
const OPEN_FOR: SignedDuration = SignedDuration::from_hours(1);
/// A key of 32 random bytes in base64url.
const KEY_LENGTH: usize = 43;

pub(crate) async fn answer(company: &CompanyStore, request: Request) -> Result<Response> {
    if !allowed(&company.env, &request).await? {
        return routes::problem(ProblemCode::NotFound);
    }
    let path = request.path();
    let what = path.strip_prefix(FOLDER).unwrap_or_default();
    if let Some(rest) = what.strip_prefix("move/") {
        return crate::move_door::answer(company, request, rest).await;
    }
    if let Some(rest) = what.strip_prefix("ledger/") {
        return crate::ledger_door::answer(company, &request, rest).await;
    }
    goes_on(company, &request, what).await
}

async fn goes_on(company: &CompanyStore, request: &Request, what: &str) -> Result<Response> {
    match (request.method(), what) {
        (Method::Get, "state") => state(company).await,
        (Method::Post, "backup") => backup(company).await,
        (Method::Get, "backups") => backups(company).await,
        (Method::Get, "restore") => preview(company, request).await,
        (Method::Post, "restore") => restore(company, request).await,
        (Method::Post, "held") => held(company, request).await,
        _ => routes::problem(ProblemCode::NotFound),
    }
}

async fn allowed(env: &Env, request: &Request) -> Result<bool> {
    let sent = request.headers().get("Authorization")?;
    let sent = sent
        .as_deref()
        .and_then(|sent| sent.strip_prefix("Bearer "));
    let Some(sent) = sent.filter(|sent| sent.len() == KEY_LENGTH) else {
        return Ok(false);
    };
    let Some(bucket) = settings::archive(env).bucket else {
        return Ok(false);
    };
    let Some(door) = bucket.head(DOOR.to_owned() + &token_hash(sent)).await? else {
        return Ok(false);
    };
    let put_at = Timestamp::from_millisecond(door.uploaded().as_millis().cast_signed());
    Ok(put_at.is_ok_and(|at| WorkerClock.now() < after(at, OPEN_FOR)))
}

pub(crate) fn trouble(fault: &DbFault) -> Result<Response> {
    crate::trouble::log("upkeep", fault);
    routes::problem(ProblemCode::Unavailable)
}

/// Where a move stands. An hour that is over asks the other side before anything goes on.
async fn moving_of(
    company: &CompanyStore,
) -> std::result::Result<Option<MovingInfo>, openmind_ports::database::DbFault> {
    let Ok(store) = company.store() else {
        return Ok(None);
    };
    let now = WorkerClock.now();
    crate::standing::look(company, store, now).await?;
    openmind_app::moving::old::upkeep_moving(store, now)
}

async fn state(company: &CompanyStore) -> Result<Response> {
    let env = &company.env;
    let root = settings::root(env);
    let (database, fault, steps_here, is_set_up, backup, held) = match company.store() {
        Ok(store) => {
            let steps_here = match store.schema_version() {
                Ok(version) => version,
                Err(fault) => return trouble(&fault),
            };
            let facts = match upkeep::facts(store) {
                Ok(facts) => facts,
                Err(fault) => return trouble(&fault),
            };
            let held = match store.held() {
                Ok(held) => held,
                Err(fault) => return trouble(&fault),
            };
            (
                DatabaseState::Ready,
                None,
                Some(steps_here),
                Some(facts.is_set_up),
                Some(facts.backup),
                shown(held),
            )
        }
        Err(fault) => (DatabaseState::Refused, Some(fault), None, None, None, None),
    };
    let store = company.store().ok();
    let values = values_for(env, store, root.as_ref());
    let moving = match moving_of(company).await {
        Ok(moving) => moving,
        Err(fault) => return trouble(&fault),
    };
    let ledger = match ledger_of(env, store) {
        Ok(ledger) => ledger,
        Err(fault) => return trouble(&fault),
    };
    let state = InstanceState {
        ledger,
        release: settings::said(env, "RELEASE"),
        database,
        fault,
        steps_here,
        steps_known: steps_known(),
        is_set_up,
        keys: keys_of(env, root.as_ref()),
        has_bucket: settings::archive(env).bucket.is_some(),
        sends_email: values.get(Variable::EmailFrom).is_some(),
        backup,
        held,
        moving,
        ledger_to: settings::ledger_to(env),
        way_back: way_back_of(company).await,
    };
    routes::json(200, serde_json::to_string(&state)?)
}

fn ledger_of(env: &Env, store: Option<&Records>) -> std::result::Result<LedgerFacts, DbFault> {
    let is_set = match settings::ledger(env) {
        LedgerSetting::Off => LedgerSet::Off,
        LedgerSetting::Wrong => LedgerSet::Wrong,
        LedgerSetting::On(_) => LedgerSet::On,
    };
    match store {
        Some(store) => upkeep::ledger(store, is_set, WorkerClock.now()),
        None => Ok(LedgerFacts {
            is_set,
            is_late: false,
            is_off: false,
            is_copy_late: false,
            proof: LedgerProof::Good,
            arrived_at: None,
            copied_at: None,
            proven_at: None,
        }),
    }
}

/// Whoever asks can do without it, so a bucket that does not answer stops nothing here.
async fn way_back_of(company: &CompanyStore) -> Option<WayBack> {
    let seen = migrations::seen(&company.database()).ok()?;
    let last = way_back::of_last_change(company.archive(), seen).await;
    last.unwrap_or_else(|fault| {
        crate::trouble::log_platform("upkeep", &fault);
        None
    })
}

fn keys_of(env: &Env, root: Option<&RootKey>) -> Keys {
    Keys {
        has_root_key: root.is_some(),
        root_key: root.map(RootKey::name),
        has_set_up_code: settings::set_up_code(env)
            .is_some_and(|code| code.reveal().len() >= SHORTEST_SET_UP_CODE),
    }
}

fn values_for(env: &Env, store: Option<&Records>, root: Option<&RootKey>) -> Values {
    let given = settings::given(env);
    let live = match (store, root) {
        (Some(store), Some(root)) => live_values(store, root).unwrap_or_default(),
        _ => Values::default(),
    };
    live.or(&given)
}

async fn backup(company: &CompanyStore) -> Result<Response> {
    let Ok(store) = company.store() else {
        return routes::problem(ProblemCode::Unavailable);
    };
    if settings::root(&company.env).is_none() {
        return routes::problem(ProblemCode::NotSetUp);
    }
    let is_set_up = match upkeep::facts(store) {
        Ok(facts) => facts.is_set_up,
        Err(fault) => return trouble(&fault),
    };
    if !is_set_up {
        return routes::problem(ProblemCode::NotSetUp);
    }
    let now = WorkerClock.now();
    if let Err(fault) = upkeep::ask_for_backup(store, now) {
        return trouble(&fault);
    }
    let Ok(with) = company.in_use.now(store).await else {
        crate::trouble::log("upkeep", &"the variables could not be read");
        return routes::problem(ProblemCode::Unavailable);
    };
    drop(company.wake_for_next(store, &with).await?);
    let asked = BackupAsked { asked_at: now };
    routes::json(202, serde_json::to_string(&asked)?)
}

/// `None` if nothing waits for a person.
fn shown(held: Held) -> Option<HeldBack> {
    if held.messages.is_empty() && !held.jobs_stand_still {
        return None;
    }
    let messages = held.messages.into_iter();
    let messages = messages.map(|(kind, count)| HeldKind { kind, count });
    Some(HeldBack {
        messages: messages.collect(),
    })
}

pub(crate) fn stuck(fault: &RestoreFault) -> Result<Response> {
    crate::trouble::log("restore", fault);
    routes::problem(ProblemCode::Unavailable)
}

/// What the address says of this.
pub(crate) fn said(request: &Request, name: &str) -> Result<Option<String>> {
    let url = request.url()?;
    let mut pairs = url.query_pairs();
    let found = pairs.find(|(key, _)| key == name);
    Ok(found.map(|(_, value)| value.into_owned()))
}

fn backup_of(request: &Request) -> Result<Option<Id<Backup>>> {
    Ok(said(request, "backup")?.and_then(|id| id.parse().ok()))
}

fn steps_known() -> u32 {
    u32::try_from(migrations::ALL.len()).unwrap_or(u32::MAX)
}

async fn backups(company: &CompanyStore) -> Result<Response> {
    let root = settings::root(&company.env);
    match kept(company.archive(), root.as_ref(), steps_known()).await {
        Ok(items) => routes::json(200, serde_json::to_string(&KeptBackups { items })?),
        Err(fault) => stuck(&fault.into()),
    }
}

async fn preview(company: &CompanyStore, request: &Request) -> Result<Response> {
    let Some(root) = settings::root(&company.env) else {
        return routes::problem(ProblemCode::NotSetUp);
    };
    let Some(id) = backup_of(request)? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let archive: &dyn Archive = company.archive();
    let store: Option<&dyn Store> = match company.store() {
        Ok(store) => Some(store),
        Err(_) => None,
    };
    match restore::preview((archive, store), &root, &id, steps_known()).await {
        Ok(preview) => routes::json(200, serde_json::to_string(&preview)?),
        Err(fault) => stuck(&fault),
    }
}

/// Also when the database was refused, because then an old backup may be the only way on.
async fn restore(company: &CompanyStore, request: &Request) -> Result<Response> {
    let Some(root) = settings::root(&company.env) else {
        return routes::problem(ProblemCode::NotSetUp);
    };
    let Some(id) = backup_of(request)? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let needs_fresh = said(request, "without_backup")?.as_deref() != Some("yes");
    let other_side_is_gone = said(request, "other_side")?.as_deref() == Some("gone");
    let origin = request.url()?.origin().ascii_serialization();
    let answer = company
        .restore((&root, &id, origin), needs_fresh, other_side_is_gone)
        .await;
    match answer {
        Ok(answer) => routes::json(200, serde_json::to_string(&answer)?),
        Err(fault) => stuck(&fault),
    }
}

/// A person has seen what was held, and says what becomes of it.
async fn held(company: &CompanyStore, request: &Request) -> Result<Response> {
    let Ok(store) = company.store() else {
        return routes::problem(ProblemCode::Unavailable);
    };
    match openmind_app::moving::old::is_shut_store(store) {
        Ok(true) => return routes::problem(ProblemCode::Moving),
        Ok(false) => {}
        Err(fault) => return trouble(&fault),
    }
    let goes = match said(request, "then")?.as_deref() {
        Some("send") => HeldGoes::Out,
        Some("drop") => HeldGoes::Away,
        _ => return routes::problem(ProblemCode::NotFound),
    };
    if let Err(fault) = store.let_go(goes, WorkerClock.now()) {
        return trouble(&fault);
    }
    company.wake_soon().await?;
    routes::json(200, "{}".to_owned())
}
