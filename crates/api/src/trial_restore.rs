//! An empty database in which a backup is restored, to see that it works. It is a class of its
//! own, with no way to send anything, so an old backup cannot send old messages from here.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use async_trait::async_trait;
use openmind_app::backups::fetch;
use openmind_core::backup::{BITE, Line, Manifest, Seal, Stopped, TableSum, Tally, Unpacker};
use openmind_platform::ambient::WorkerClock;
use openmind_platform::archive::BucketArchive;
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::TrialRestore;
use openmind_ports::database::{ConstraintName, Database, DbFault};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::backup::{Filling, Reading};
use openmind_store::migrations::MigrateFault;
use worker::{
    Delay, DurableObject, Env, Method, ObjectNamespace, Request, RequestInit, Response, Result,
    State, durable_object, wasm_bindgen,
};

use crate::settings;

/// If a trial is cut short, what it left is wiped after this time.
const WIPE_AFTER: Duration = Duration::from_secs(3600);
const PAGES_AT_ONCE: u32 = 4;
/// Between two pieces of work.
const PAUSE: Duration = Duration::from_millis(10);
const RUN: Step = Step("trial_restore.run");
/// Nothing outside reaches this object. The address is only a form.
const ADDRESS: &str = "https://trial.internal/";

#[durable_object]
pub struct TrialDatabase {
    state: State,
    env: Env,
}

impl fmt::Debug for TrialDatabase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrialDatabase").finish_non_exhaustive()
    }
}

impl DurableObject for TrialDatabase {
    fn new(state: State, env: Env) -> Self {
        Self { state, env }
    }

    /// Takes a manifest, and answers what the tables hold after a restore.
    async fn fetch(&self, mut request: Request) -> Result<Response> {
        let manifest: Manifest = request.json().await?;
        self.wipe().await?;
        self.state.storage().set_alarm(WIPE_AFTER).await?;
        let sums = self.run(&manifest).await;
        self.wipe().await?;
        match sums {
            Ok(sums) => Response::from_json(&Some(sums)),
            Err(Trouble::Broken(why)) => {
                worker::console_error!("{} cannot be restored: {why}", manifest.backup_id);
                Response::from_json(&None::<Vec<TableSum>>)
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

fn cannot_begin(fault: &MigrateFault) -> Trouble {
    match fault {
        MigrateFault::Db(fault) | MigrateFault::Failed { fault, .. } => trouble(fault),
        MigrateFault::NewerDatabase { .. } | MigrateFault::ChangedStep { .. } => {
            Trouble::Broken(fault.to_string())
        }
    }
}

/// The rows are checked against each other only when the transaction ends, which fails without a
/// fault of ours.
fn at_the_end(error: &worker::Error) -> DbFault {
    ConstraintName::read(&error.to_string()).map_or(DbFault::Unavailable, DbFault::Constraint)
}

impl TrialDatabase {
    async fn wipe(&self) -> Result<()> {
        self.state.storage().delete_alarm().await?;
        self.state.storage().delete_all().await
    }

    async fn run(&self, manifest: &Manifest) -> std::result::Result<Vec<TableSum>, Trouble> {
        let secrets = settings::secrets(&self.env)
            .ok_or_else(|| Trouble::Unreachable("no root key".to_owned()))?;
        let seal = Seal {
            root: &secrets.root,
            backup: &manifest.backup_id,
        };
        let archive: BucketArchive = settings::archive(&self.env);
        let parts = fetch(&archive, seal, manifest.parts).await;
        let parts = parts.map_err(|fault| Trouble::Unreachable(fault.to_string()))?;
        let database = DurableDatabase::of(&self.state);
        let filling = Filling::begin(&database, manifest.schema_version, WorkerClock.now());
        let filling = filling.map_err(|fault| cannot_begin(&fault))?;
        let storage = self.state.storage();
        // The transaction needs an error of the platform's kind, so ours is kept beside it.
        let why = Rc::new(RefCell::new(None));
        let kept = Rc::clone(&why);
        let filled = storage.transaction(move |_| async move {
            let filled = fill(&database, filling, &parts).await;
            filled.map_err(|fault| {
                let error = worker::Error::RustError(fault.to_string());
                kept.replace(Some(fault));
                error
            })
        });
        if let Err(error) = filled.await {
            let fault = why.take().unwrap_or_else(|| at_the_end(&error));
            return Err(trouble(&fault));
        }
        let sums = sum(&DurableDatabase::of(&self.state)).await;
        sums.map_err(|fault| trouble(&fault))
    }
}

/// Lets others go first. This object may share its one thread with the studio's own.
async fn pause() {
    Delay::from(PAUSE).await;
}

async fn fill(
    database: &DurableDatabase,
    mut filling: Filling,
    parts: &[Vec<u8>],
) -> std::result::Result<(), DbFault> {
    let mut unpacker = Unpacker::default();
    database.transact(Filling::check_later)?;
    for bite in parts.iter().flat_map(|part| part.chunks(BITE)) {
        database.transact(|tx| {
            let lines = unpacker.add(bite, &mut |line| filling.add(tx, line));
            lines.map_err(stopped)
        })?;
        pause().await;
    }
    database.transact(|tx| {
        let lines = unpacker.finish(&mut |line| filling.add(tx, line));
        lines.map_err(stopped)?;
        filling.finish(tx)
    })
}

fn stopped(stopped: Stopped<DbFault>) -> DbFault {
    match stopped {
        Stopped::Broken => DbFault::Corrupt { column: "backup" },
        Stopped::By(fault) => fault,
    }
}

async fn sum(database: &DurableDatabase) -> std::result::Result<Vec<TableSum>, DbFault> {
    let mut tally = Tally::default();
    let mut reading = database.look(Reading::begin)?;
    let mut each = |line: Line<'_>| {
        tally.add(line);
        Ok(())
    };
    let mut pages = 0_u32;
    while database.look(|tx| reading.go_on(tx, &mut each))? {
        pages = pages.wrapping_add(1);
        if pages.is_multiple_of(PAGES_AT_ONCE) {
            pause().await;
        }
    }
    Ok(tally.finish())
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

    async fn ask(&self, manifest: &Manifest) -> Result<Option<Vec<TableSum>>> {
        let missing = || worker::Error::BindingError("TRIAL_RESTORE".to_owned());
        let room = self.0.as_ref().ok_or_else(missing)?;
        let body = serde_json::to_string(manifest)?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        let request = Request::new_with_init(ADDRESS, &init)?;
        let room = room.get_by_name("trial")?;
        let mut answer = room.fetch_with_request(request).await?;
        if answer.status_code() != 200 {
            return Err("the restore failed".into());
        }
        answer.json().await
    }
}

#[async_trait(?Send)]
impl TrialRestore for TrialRoom {
    async fn run(
        &self,
        manifest: &Manifest,
    ) -> std::result::Result<Option<Vec<TableSum>>, ServiceFault> {
        self.ask(manifest).await.map_err(|error| {
            worker::console_error!("trial restore: {error}");
            ServiceFault {
                service: Service::TrialRestore,
                step: RUN,
                kind: FaultKind::Down,
                status: None,
                code: None,
                retry_after: None,
            }
        })
    }
}
