//! An empty database in which a backup is restored, to see that it works. It is a class of its
//! own, with no way to send anything, so an old backup cannot send old messages from here.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use openmind_app::backups::{Stuck, bring};
use openmind_core::backup::{Manifest, Seal};
use openmind_platform::ambient::WorkerClock;
use openmind_platform::archive::BucketArchive;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{Feed, Found, Replacer, TrialRestore};
use openmind_ports::database::DbFault;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::exchange::settle;
use openmind_store::migrations::MigrateFault;
use openmind_store::repos::SqlStore;
use worker::{
    DurableObject, Env, Method, ObjectNamespace, Request, RequestInit, Response, Result, State,
    durable_object, wasm_bindgen,
};

use crate::one_at_a_time::OneAtATime;
use crate::pause::Pause;
use crate::records::Db;
use crate::settings;

/// If a trial is cut short, what it left is wiped after this time.
const WIPE_AFTER: Duration = Duration::from_secs(3600);
/// Another trial is running.
const BUSY: u16 = 503;
const RUN: Step = Step("trial_restore.run");
/// Nothing outside reaches this object. The address is only a form.
const ADDRESS: &str = "https://trial.internal/";

#[durable_object]
pub struct TrialDatabase {
    state: State,
    env: Env,
    /// A second trial would wipe what the first one gathers.
    trying: OneAtATime,
}

impl fmt::Debug for TrialDatabase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrialDatabase").finish_non_exhaustive()
    }
}

impl DurableObject for TrialDatabase {
    fn new(state: State, env: Env) -> Self {
        Self {
            state,
            env,
            trying: OneAtATime::default(),
        }
    }

    /// Takes a manifest, and answers what the tables hold after a restore.
    async fn fetch(&self, mut request: Request) -> Result<Response> {
        let manifest: Manifest = request.json().await?;
        let Some(_inside) = self.trying.enter() else {
            return Response::error("another trial is running", BUSY);
        };
        self.wipe().await?;
        self.state.storage().set_alarm(WIPE_AFTER).await?;
        let sums = self.run(&manifest).await;
        self.wipe().await?;
        match sums {
            Ok(sums) => Response::from_json(&Some(sums)),
            Err(Trouble::Broken(why)) => {
                worker::console_error!("{} cannot be restored: {why}", manifest.backup_id);
                Response::from_json(&None::<Found>)
            }
            Err(Trouble::Unreachable(why)) => {
                worker::console_error!("trial restore of {}: {why}", manifest.backup_id);
                Response::error("the restore failed", 500)
            }
        }
    }

    async fn alarm(&self) -> Result<Response> {
        self.wipe().await?;
        Response::empty()
    }
}

/// Why a restore did not end.
enum Trouble {
    /// The platform or the bucket failed, so nothing is known about the backup.
    Unreachable(String),
    Broken(String),
}

fn trouble(fault: &DbFault) -> Trouble {
    match fault {
        DbFault::Unavailable => Trouble::Unreachable(fault.to_string()),
        DbFault::Constraint(_) | DbFault::Corrupt { .. } | DbFault::TooLarge => {
            Trouble::Broken(fault.to_string())
        }
    }
}

fn cannot_settle(fault: &MigrateFault) -> Trouble {
    match fault {
        MigrateFault::Db(fault) | MigrateFault::Failed { fault, .. } => trouble(fault),
        MigrateFault::NewerDatabase { .. }
        | MigrateFault::ChangedStep { .. }
        | MigrateFault::NeedsWayBack => Trouble::Broken(fault.to_string()),
    }
}

impl TrialDatabase {
    async fn wipe(&self) -> Result<()> {
        self.state.storage().delete_alarm().await?;
        self.state.storage().delete_all().await
    }

    async fn run(&self, manifest: &Manifest) -> std::result::Result<Found, Trouble> {
        let root = settings::root(&self.env)
            .ok_or_else(|| Trouble::Unreachable("no root key".to_owned()))?;
        let seal = Seal {
            root: &root,
            backup: &manifest.backup_id,
        };
        let archive: BucketArchive = settings::archive(&self.env);
        let store = SqlStore(Db::of(&self.state));
        let brought = {
            let mut staging = store.begin_staging().map_err(|fault| trouble(&fault))?;
            let mut take = |feed: Feed<'_>| staging.take(feed);
            bring((&archive, &Pause), seal, manifest.parts, &mut take).await
        };
        let brought = brought.map_err(|stuck| match stuck {
            Stuck::Db(fault) => trouble(&fault),
            Stuck::Service(fault) => Trouble::Unreachable(fault.to_string()),
            Stuck::Broken => Trouble::Broken(stuck.to_string()),
        })?;
        let now = || WorkerClock.now();
        let settled = settle(&store.0, manifest.schema_version, (&now, &Pause));
        let shape = settled.await.map_err(|fault| cannot_settle(&fault))?;
        let tables = brought.tally.finish();
        let tables = tables.map_err(|_| Trouble::Broken(Stuck::Broken.to_string()))?;
        Ok(Found { tables, shape })
    }
}

/// The way there, for the company's own object.
pub struct TrialRoom(Option<ObjectNamespace>);

impl fmt::Debug for TrialRoom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TrialRoom(..)")
    }
}

impl TrialRoom {
    pub fn of(env: &Env) -> Self {
        Self(env.durable_object("TRIAL_RESTORE").ok())
    }

    /// Or else the status that came instead.
    async fn ask(&self, manifest: &Manifest) -> Result<std::result::Result<Option<Found>, u16>> {
        let missing = || worker::Error::BindingError("TRIAL_RESTORE".to_owned());
        let room = self.0.as_ref().ok_or_else(missing)?;
        let body = serde_json::to_string(manifest)?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        let request = Request::new_with_init(ADDRESS, &init)?;
        let room = room.get_by_name("trial")?;
        let mut answer = room.fetch_with_request(request).await?;
        match answer.status_code() {
            200 => answer.json().await.map(Ok),
            status => Ok(Err(status)),
        }
    }
}

#[async_trait(?Send)]
impl TrialRestore for TrialRoom {
    async fn run(&self, manifest: &Manifest) -> std::result::Result<Option<Found>, ServiceFault> {
        let fault = |status| ServiceFault {
            service: Service::TrialRestore,
            step: RUN,
            kind: FaultKind::Down,
            status,
            code: None,
            retry_after: None,
        };
        match self.ask(manifest).await {
            Ok(Ok(found)) => Ok(found),
            Ok(Err(BUSY)) => Err(ServiceFault {
                kind: FaultKind::RateLimited,
                ..fault(Some(BUSY))
            }),
            Ok(Err(status)) => {
                crate::trouble::log_platform("trial restore", &"the restore failed");
                Err(fault(Some(status)))
            }
            Err(error) => {
                crate::trouble::log_platform("trial restore", &error);
                Err(fault(None))
            }
        }
    }
}
