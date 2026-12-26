//! The one Durable Object of a company. Its database is the authority for everything.

use std::fmt;

use openmind_contract::problem::ProblemCode;
use openmind_platform::ambient::WorkerClock;
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use openmind_store::migrations::{self, MigrateFault};
use openmind_store::repos::SqlStore;
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object, wasm_bindgen};

use crate::routes;

#[durable_object]
pub struct CompanyStore {
    /// Only there if the database has the shape this release expects. Settled once, on waking.
    store: std::result::Result<SqlStore<DurableDatabase>, MigrateFault>,
}

impl fmt::Debug for CompanyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompanyStore").finish_non_exhaustive()
    }
}

impl DurableObject for CompanyStore {
    fn new(state: State, _env: Env) -> Self {
        let database = DurableDatabase::of(&state);
        let store = migrations::migrate(&database, migrations::ALL, WorkerClock.now())
            .map(|_| SqlStore(database));
        Self { store }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        match &self.store {
            Ok(_) if request.path() == "/api/health" => Response::ok("ok"),
            Ok(store) if request.path() == "/mcp" => routes::agent(store, request).await,
            Ok(store) => routes::act(store, request).await,
            Err(fault) => {
                worker::console_error!("upgrade failed: {fault}");
                routes::problem(ProblemCode::Unavailable)
            }
        }
    }
}
