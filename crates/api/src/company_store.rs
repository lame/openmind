//! The one Durable Object of a company. Its database is the authority for everything.

use openmind_platform::ambient::WorkerClock;
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use openmind_store::migrations::{self, MigrateFault};
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object, wasm_bindgen};

#[durable_object]
#[derive(Debug)]
pub struct CompanyStore {
    /// Whether the database has the shape this release expects. Settled once, on waking.
    ready: std::result::Result<(), MigrateFault>,
}

impl DurableObject for CompanyStore {
    fn new(state: State, _env: Env) -> Self {
        let database = DurableDatabase::of(&state);
        let ready = migrations::migrate(&database, migrations::ALL, WorkerClock.now()).map(drop);
        Self { ready }
    }

    async fn fetch(&self, _request: Request) -> Result<Response> {
        match &self.ready {
            Ok(()) => Response::ok("ok"),
            Err(fault) => {
                worker::console_error!("upgrade failed: {fault}");
                Response::error("upgrade_failed", 503)
            }
        }
    }
}
