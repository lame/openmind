//! What the installer asks of the copy with another company (`docs/design/31-ledger.md`).

use jiff::Timestamp;
use openmind_app::rebuild::{RebuildRoom as _, Rebuilt, adopt};
use openmind_app::upkeep;
use openmind_contract::problem::ProblemCode;
use openmind_contract::upkeep::{BegunAnew, LedgerTried, RebuildRefusal};
use openmind_platform::ambient::WorkerClock;
use openmind_ports::ambient::Clock as _;
use openmind_ports::service::FaultKind;
use worker::{Method, Request, Response, Result};

use crate::company_store::CompanyStore;
use crate::routes;
use crate::upkeep::{said, stuck, trouble};

/// The upkeep door has looked at the key.
pub(crate) async fn answer(
    company: &CompanyStore,
    request: &Request,
    what: &str,
) -> Result<Response> {
    match (request.method(), what) {
        (Method::Post, "rebuild") => rebuild_at(company, request).await,
        (Method::Post, "anew") => begin_anew(company).await,
        (Method::Post, "try") => {
            let rules = company.ledger.tries().await;
            routes::json(200, serde_json::to_string(&LedgerTried { rules })?)
        }
        _ => routes::problem(ProblemCode::NotFound),
    }
}

/// Makes a backup from the ledger that shows the moment asked for, or the last there is. Nothing of
/// today changes, and it also works when the database was refused or is empty.
async fn rebuild_at(company: &CompanyStore, request: &Request) -> Result<Response> {
    let now = WorkerClock.now();
    let moment = match said(request, "at")? {
        Some(at) => at.parse::<Timestamp>().ok(),
        None => Some(now),
    };
    let Some(moment) = moment else {
        return routes::problem(ProblemCode::NotFound);
    };
    let refused = |why| Rebuilt::refused(why).answer;
    let answer = if company.ledger.is_on() {
        match company.trial.rebuild(moment.min(now)).await {
            Ok(rebuilt) => {
                if let Ok(store) = company.store()
                    && let Err(fault) = adopt(store, &rebuilt)
                {
                    return trouble(&fault);
                }
                rebuilt.answer
            }
            Err(fault) if fault.kind == FaultKind::RateLimited => refused(RebuildRefusal::Running),
            Err(fault) => return stuck(&fault.into()),
        }
    } else {
        refused(RebuildRefusal::NoLedger)
    };
    routes::json(200, serde_json::to_string(&answer)?)
}

/// Someone knows why the last proof failed, or wants a new beginning. What is there stays until the
/// new one is proven.
async fn begin_anew(company: &CompanyStore) -> Result<Response> {
    let Ok(store) = company.store() else {
        return routes::problem(ProblemCode::Unavailable);
    };
    match upkeep::facts(store) {
        Ok(facts) if facts.is_set_up => {}
        Ok(_) => return routes::problem(ProblemCode::NotSetUp),
        Err(fault) => return trouble(&fault),
    }
    let has_begun = match company.ledger.begin_anew() {
        Ok(has_begun) => has_begun,
        Err(fault) => return trouble(&fault),
    };
    if has_begun {
        company.wake_soon().await?;
    }
    routes::json(200, serde_json::to_string(&BegunAnew { has_begun })?)
}
