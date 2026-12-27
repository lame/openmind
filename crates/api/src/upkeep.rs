//! The upkeep door: what the installer asks of an instance, also when its last upgrade failed.

use openmind_app::sign_in::SHORTEST_SET_UP_CODE;
use openmind_app::upkeep;
use openmind_app::variables::live_values;
use openmind_contract::problem::ProblemCode;
use openmind_contract::upkeep::{BackupAsked, DatabaseState, InstanceState, Keys};
use openmind_core::keys::{RootKey, same, token_hash};
use openmind_core::variable::{Values, Variable};
use openmind_platform::ambient::WorkerClock;
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::Copier;
use openmind_ports::database::DbFault;
use openmind_store::migrations;
use openmind_store::repos::SqlStore;
use worker::{Env, Method, Request, Response, Result};

use crate::company_store::CompanyStore;
use crate::routes;
use crate::settings;

/// The two addresses of the door, for the installer only.
pub(crate) const STATE: &str = "/api/upkeep/state";
pub(crate) const BACKUP: &str = "/api/upkeep/backup";
/// A key of 32 random bytes in base64url.
const SHORTEST_KEY: usize = 43;

pub(crate) fn is_path(path: &str) -> bool {
    path == STATE || path == BACKUP
}

pub(crate) async fn answer(company: &CompanyStore, request: Request) -> Result<Response> {
    if !allowed(&company.env, &request)? {
        return routes::problem(ProblemCode::NotFound);
    }
    let path = request.path();
    let method = request.method();
    if path == STATE && method == Method::Get {
        return state(company);
    }
    if path == BACKUP && method == Method::Post {
        return backup(company).await;
    }
    routes::problem(ProblemCode::NotFound)
}

fn allowed(env: &Env, request: &Request) -> Result<bool> {
    let Some(expected) = settings::said(env, "UPKEEP_KEY").filter(|key| key.len() >= SHORTEST_KEY)
    else {
        return Ok(false);
    };
    let Some(sent) = request.headers().get("Authorization")? else {
        return Ok(false);
    };
    let Some(sent) = sent.strip_prefix("Bearer ") else {
        return Ok(false);
    };
    let expected = token_hash(&expected);
    let sent = token_hash(sent);
    Ok(same(expected.as_bytes(), sent.as_bytes()))
}

fn trouble(fault: &DbFault) -> Result<Response> {
    worker::console_error!("upkeep: {fault}");
    routes::problem(ProblemCode::Unavailable)
}

fn state(company: &CompanyStore) -> Result<Response> {
    let env = &company.env;
    let root = settings::root(env);
    let known = u32::try_from(migrations::ALL.len()).unwrap_or(u32::MAX);
    let (database, fault, steps_here, is_set_up, backup) = match &company.store {
        Ok(store) => {
            let steps_here = match store.schema_version() {
                Ok(version) => version,
                Err(fault) => return trouble(&fault),
            };
            let facts = match upkeep::facts(store) {
                Ok(facts) => facts,
                Err(fault) => return trouble(&fault),
            };
            (
                DatabaseState::Ready,
                None,
                Some(steps_here),
                facts.is_set_up,
                Some(facts.backup),
            )
        }
        Err(fault) => (
            DatabaseState::Refused,
            Some(fault.to_string()),
            None,
            false,
            None,
        ),
    };
    let store = company.store.as_ref().ok();
    let values = values_for(env, store, root.as_ref());
    let state = InstanceState {
        release: settings::said(env, "RELEASE"),
        database,
        fault,
        steps_here,
        steps_known: known,
        is_set_up,
        keys: Keys {
            has_root_key: root.is_some(),
            has_set_up_code: settings::set_up_code(env)
                .is_some_and(|code| code.reveal().len() >= SHORTEST_SET_UP_CODE),
        },
        has_bucket: settings::archive(env).bucket.is_some(),
        sends_email: values.get(Variable::EmailFrom).is_some(),
        backup,
    };
    routes::json(200, serde_json::to_string(&state)?)
}

fn values_for(
    env: &Env,
    store: Option<&SqlStore<DurableDatabase>>,
    root: Option<&RootKey>,
) -> Values {
    let given = settings::given(env);
    let live = match (store, root) {
        (Some(store), Some(root)) => live_values(store, root).unwrap_or_default(),
        _ => Values::default(),
    };
    live.or(&given)
}

async fn backup(company: &CompanyStore) -> Result<Response> {
    let Ok(store) = &company.store else {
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
        worker::console_error!("upkeep: variables");
        return routes::problem(ProblemCode::Unavailable);
    };
    drop(company.wake_for_next(store, &with).await?);
    let asked = BackupAsked { asked_at: now };
    routes::json(202, serde_json::to_string(&asked)?)
}
