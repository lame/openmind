//! The one Durable Object of a company. Its database is the authority for everything.

use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use jiff::Timestamp;
use openmind_adapters::outside_sign_in::OpenIdConnect;
use openmind_adapters::programs::DescribedPrograms;
use openmind_app::action::{Ask, Secrets};
use openmind_app::before::Services;
use openmind_app::effects::{self, Outside};
use openmind_app::jobs;
use openmind_app::marketing::links::FOLDER;
use openmind_app::sign_in::{Caller, caller};
use openmind_contract::problem::ProblemCode;
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::database::DurableDatabase;
use openmind_platform::files::BucketFiles;
use openmind_platform::messages::CloudflareEmail;
use openmind_ports::ambient::Clock;
use openmind_ports::database::DbFault;
use openmind_store::migrations;
use openmind_store::repos::SqlStore;
use worker::{
    DurableObject, Env, Method, Request, Response, Result, State, durable_object, wasm_bindgen,
};

use crate::caller::{Brought, read};
use crate::files;
use crate::{routes, settings};

/// After a failure that has no better time.
const TRY_AGAIN: Duration = Duration::from_secs(60);

#[durable_object]
pub struct CompanyStore {
    state: State,
    /// Only there if the database has the shape this release expects. Settled once, on waking.
    store: std::result::Result<SqlStore<DurableDatabase>, migrations::MigrateFault>,
    secrets: Option<Secrets>,
    messages: CloudflareEmail,
    files: Rc<BucketFiles>,
    outside_sign_in: OpenIdConnect,
    programs: DescribedPrograms,
}

impl fmt::Debug for CompanyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompanyStore").finish_non_exhaustive()
    }
}

impl DurableObject for CompanyStore {
    fn new(state: State, env: Env) -> Self {
        let database = DurableDatabase::of(&state);
        let store = migrations::migrate(&database, migrations::ALL, WorkerClock.now())
            .map(|_| SqlStore(database));
        Self {
            state,
            store,
            secrets: settings::secrets(&env),
            messages: settings::messages(&env),
            files: Rc::new(settings::files(&env)),
            outside_sign_in: settings::outside_sign_in(),
            programs: settings::programs(),
        }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        let store = match &self.store {
            Ok(store) => store,
            Err(fault) => {
                worker::console_error!("upgrade failed: {fault}");
                return routes::problem(ProblemCode::Unavailable);
            }
        };
        if request.path() == "/api/health" {
            return Response::ok("ok");
        }
        if let Some(code) = request.path().strip_prefix(FOLDER) {
            return routes::follow(store, code, &request);
        }
        match &self.secrets {
            Some(secrets) => self.answer(store, secrets, request).await,
            None => routes::problem(ProblemCode::NotSetUp),
        }
    }

    /// Never fails, because the platform gives up on an alarm that fails six times.
    async fn alarm(&self) -> Result<Response> {
        let (Ok(store), Some(secrets)) = (&self.store, &self.secrets) else {
            return self.wake_in(TRY_AGAIN).await;
        };
        // Jobs first, because what they wish for can then go out at once.
        let later = jobs::run_due(store, &ask(&Caller::JOB, WorkerClock.now(), "", secrets));
        let next = effects::run_due(self.outside(store, secrets)).await;
        for (part, went) in [("jobs", &later), ("effects", &next)] {
            if let Err(fault) = went {
                worker::console_error!("{part}: {fault}");
            }
        }
        self.wake_at(later.and_then(|later| Ok(next?.min(later))))
            .await
    }
}

impl CompanyStore {
    async fn answer(
        &self,
        store: &SqlStore<DurableDatabase>,
        secrets: &Secrets,
        request: Request,
    ) -> Result<Response> {
        let token = match read(&request)? {
            Brought::FromElsewhere => return routes::problem(ProblemCode::NotAllowed),
            Brought::Nothing => None,
            Brought::Token(token) => Some(token),
        };
        let origin = request.url()?.origin().ascii_serialization();
        let now = WorkerClock.now();
        if request.path().starts_with("/oauth/") {
            // The program shows what it holds in the form. Nobody is signed in.
            let ask = ask(&Caller::VISITOR, now, &origin, secrets);
            return routes::oauth(store, &ask, request).await;
        }
        let who = match caller(store, token.as_deref(), (now, &origin)) {
            Ok(who) => who,
            Err(fault) => {
                worker::console_error!("sign-in: {fault}");
                return routes::problem(ProblemCode::Unavailable);
            }
        };
        let ask = ask(&who, now, &origin, secrets);
        let changes = request.method() == Method::Post;
        let response = if request.path() == "/mcp" {
            routes::agent(store, &ask, request).await
        } else if files::is_about_bytes(&request.path()) {
            files::answer(store, &self.files, &ask, request).await
        } else {
            let services = Services {
                sign_in: &self.outside_sign_in,
                programs: &self.programs,
            };
            routes::act(store, services, &ask, request).await
        };
        if changes {
            let next = effects::due(self.outside(store, secrets));
            let own = jobs::next(store, WorkerClock.now());
            self.wake_at(next.and_then(|next| Ok(own?.min(next))))
                .await?;
        }
        response
    }

    fn outside<'a>(
        &'a self,
        store: &'a SqlStore<DurableDatabase>,
        secrets: &'a Secrets,
    ) -> Outside<'a> {
        Outside {
            store,
            clock: &WorkerClock,
            root: &secrets.root,
            messages: &self.messages,
            files: &*self.files,
        }
    }

    async fn wake_at(&self, next: std::result::Result<Timestamp, DbFault>) -> Result<Response> {
        let wait = next.map(|next| next.duration_since(WorkerClock.now()));
        // A time that is already here makes a negative wait, so it is now.
        let wait = wait.map(|wait| Duration::try_from(wait).unwrap_or_default());
        self.wake_in(wait.unwrap_or(TRY_AGAIN)).await
    }

    async fn wake_in(&self, wait: Duration) -> Result<Response> {
        self.state.storage().set_alarm(wait).await?;
        Response::empty()
    }
}

fn ask<'a>(who: &'a Caller, now: Timestamp, origin: &'a str, secrets: &'a Secrets) -> Ask<'a> {
    Ask {
        actor: &who.actor,
        session: who.session.as_ref(),
        now,
        origin,
        ids: &IDS,
        entropy: &WorkerEntropy,
        secrets,
        outside: None,
    }
}
