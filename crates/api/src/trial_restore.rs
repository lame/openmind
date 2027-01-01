//! An empty database in which a backup is restored, to see that it works. It is a class of its
//! own, with no way to send anything, so an old backup cannot send old messages from here.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::{Either, select};
use jiff::Timestamp;
use openmind_adapters::amazon::storage::AmazonS3;
use openmind_app::backups::{OwnBackups, Stuck, bring};
use openmind_app::rebuild::{self, Pair, Proof, RebuildRoom, Rebuilt, prove, rebuild};
use openmind_core::backup::{Manifest, Seal};
use openmind_core::keys::RootKey;
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{Bench, Feed, Found, Replacer, StepName, TrialRestore, Workshop};
use openmind_ports::database::DbFault;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::bench::{EmptyOne, is_next, knows};
use openmind_store::exchange::settle;
use openmind_store::migrations::{ALL, MigrateFault};
use openmind_store::repos::SqlStore;
use serde::Serialize;
use serde::de::DeserializeOwned;
use worker::{
    Delay, DurableObject, Env, Method, ObjectNamespace, Request, RequestInit, Response, Result,
    State, durable_object, wasm_bindgen,
};

use crate::one_at_a_time::OneAtATime;
use crate::pause::Pause;
use crate::records::Db;
use crate::settings::{self, LedgerSetting};

/// If a trial is cut short, what it left is wiped after this time.
const WIPE_AFTER: Duration = Duration::from_secs(3600);
/// A timed task has 15 minutes for everything, and nothing else can be tried or rebuilt meanwhile.
const PROVES_FOR: Duration = Duration::from_mins(8);
/// Another trial is running.
const BUSY: u16 = 503;
const STEP: Step = Step("trial_restore.run");
/// Nothing outside reaches this object. The address is only a form.
const ADDRESS: &str = "https://trial.internal";
const RUN: &str = "/";
const REBUILD: &str = "/rebuild";
const PROVE: &str = "/prove";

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

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        let Some(_inside) = self.trying.enter() else {
            return Response::error("another trial is running", BUSY);
        };
        self.begin().await?;
        let answer = match request.path().as_str() {
            REBUILD => self.rebuilds(request.json().await?).await,
            PROVE => self.proves(&request.json().await?).await,
            _ => self.tries(&request.json().await?).await,
        };
        self.wipe().await?;
        answer
    }

    async fn alarm(&self) -> Result<Response> {
        match self.trying.enter() {
            Some(_inside) => self.wipe().await?,
            // A large one takes long. What it gathers is not wiped under its hands.
            None => self.state.storage().set_alarm(WIPE_AFTER).await?,
        }
        Response::empty()
    }
}

impl TrialDatabase {
    /// Takes a manifest, and answers what the tables hold after a restore.
    async fn tries(&self, manifest: &Manifest) -> Result<Response> {
        match self.run(manifest).await {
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

    async fn rebuilds(&self, moment: Timestamp) -> Result<Response> {
        let Some(line) = Line::of(&self.env) else {
            return no_line();
        };
        match rebuild(line.tools(self), moment).await {
            Ok(rebuilt) => Response::from_json(&rebuilt),
            Err(stuck) => failed("ledger.rebuild", &stuck),
        }
    }

    async fn proves(&self, pair: &Pair) -> Result<Response> {
        let Some(line) = Line::of(&self.env) else {
            return no_line();
        };
        let proving = Box::pin(prove(line.tools(self), pair));
        let Either::Left((proof, _)) = select(proving, Delay::from(PROVES_FOR)).await else {
            worker::console_error!("ledger.proof: it took too long, and is tried again later");
            return Response::error("it took too long", 500);
        };
        match proof {
            Ok(proof) => {
                // Names of tables or of a file. Nothing of what is in them.
                match &proof {
                    Proof::Same { .. } => {}
                    Proof::Different { tables } => {
                        let tables = tables.join(", ");
                        worker::console_error!("ledger.proof: these tables differ: {tables}");
                    }
                    Proof::Torn { file } => {
                        worker::console_error!("ledger.proof: missing or does not fit: {file}");
                    }
                    Proof::NeedsNewerRelease => {
                        worker::console_error!("ledger.proof: a newer release wrote there");
                    }
                }
                Response::from_json(&proof)
            }
            Err(stuck) => failed("ledger.proof", &stuck),
        }
    }
}

fn no_line() -> Result<Response> {
    Response::error("there is no ledger", 500)
}

fn failed(part: &str, stuck: &Stuck) -> Result<Response> {
    worker::console_error!("{part}: {stuck}");
    Response::error("it did not come to an end", 500)
}

/// The way to the other company and back.
struct Line {
    ledger: AmazonS3,
    archive: BucketArchive,
    root: RootKey,
}

impl Line {
    fn of(env: &Env) -> Option<Self> {
        let LedgerSetting::On(ledger) = settings::ledger(env) else {
            return None;
        };
        Some(Self {
            ledger,
            archive: settings::archive(env),
            root: settings::root(env)?,
        })
    }

    fn tools<'a>(&'a self, workshop: &'a TrialDatabase) -> rebuild::Tools<'a> {
        rebuild::Tools {
            ledger: &self.ledger,
            archive: &self.archive,
            root: &self.root,
            workshop,
            now: WorkerClock.now(),
            breath: &Pause,
            entropy: &WorkerEntropy,
        }
    }
}

/// The same database, emptied each time.
#[async_trait(?Send)]
impl Workshop for TrialDatabase {
    async fn empty(&self) -> std::result::Result<Box<dyn Bench>, ServiceFault> {
        self.begin().await.map_err(|error| {
            crate::trouble::log_platform("trial database", &error);
            down(None)
        })?;
        Ok(Box::new(EmptyOne {
            store: SqlStore(Db::of(&self.state)),
            now: || WorkerClock.now(),
            breath: Pause,
        }))
    }

    fn knows(&self) -> u32 {
        knows()
    }

    fn is_next(&self, seen: u32, step: StepName<'_>) -> bool {
        is_next(seen, step)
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
    async fn begin(&self) -> Result<()> {
        self.wipe().await?;
        self.state.storage().set_alarm(WIPE_AFTER).await
    }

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
            bring(
                (&OwnBackups(&archive), &Pause),
                seal,
                manifest.parts,
                &mut take,
            )
            .await
        };
        let brought = brought.map_err(|stuck| match stuck {
            Stuck::Db(fault) => trouble(&fault),
            Stuck::Service(fault) => Trouble::Unreachable(fault.to_string()),
            Stuck::Broken => Trouble::Broken(stuck.to_string()),
        })?;
        let now = || WorkerClock.now();
        let settled = settle(&store.0, (manifest.schema_version, ALL), (&now, &Pause));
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
    async fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        what: &impl Serialize,
    ) -> Result<std::result::Result<T, u16>> {
        let missing = || worker::Error::BindingError("TRIAL_RESTORE".to_owned());
        let room = self.0.as_ref().ok_or_else(missing)?;
        let body = serde_json::to_string(what)?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        let request = Request::new_with_init(&format!("{ADDRESS}{path}"), &init)?;
        let room = room.get_by_name("trial")?;
        let mut answer = room.fetch_with_request(request).await?;
        match answer.status_code() {
            200 => answer.json().await.map(Ok),
            status => Ok(Err(status)),
        }
    }
}

fn down(status: Option<u16>) -> ServiceFault {
    let kind = match status {
        Some(BUSY) => FaultKind::RateLimited,
        _ => FaultKind::Down,
    };
    ServiceFault {
        service: Service::TrialRestore,
        step: STEP,
        kind,
        status,
        code: None,
        retry_after: None,
    }
}

impl TrialRoom {
    async fn asks<T: DeserializeOwned>(
        &self,
        path: &str,
        what: &impl Serialize,
    ) -> std::result::Result<T, ServiceFault> {
        match self.ask(path, what).await {
            Ok(Ok(found)) => Ok(found),
            Ok(Err(status)) => {
                if status != BUSY {
                    crate::trouble::log_platform("trial restore", &"it did not come to an end");
                }
                Err(down(Some(status)))
            }
            Err(error) => {
                crate::trouble::log_platform("trial restore", &error);
                Err(down(None))
            }
        }
    }
}

#[async_trait(?Send)]
impl TrialRestore for TrialRoom {
    async fn run(&self, manifest: &Manifest) -> std::result::Result<Option<Found>, ServiceFault> {
        self.asks(RUN, manifest).await
    }
}

#[async_trait(?Send)]
impl RebuildRoom for TrialRoom {
    async fn rebuild(&self, moment: Timestamp) -> std::result::Result<Rebuilt, ServiceFault> {
        self.asks(REBUILD, &moment).await
    }

    async fn prove(&self, pair: &Pair) -> std::result::Result<Proof, ServiceFault> {
        self.asks(PROVE, pair).await
    }
}
