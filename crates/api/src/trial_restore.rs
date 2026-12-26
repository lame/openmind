//! An empty database in which a backup is restored, to see that it works. It is a class of its
//! own, with no way to send anything, so an old backup cannot send old messages from here.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use openmind_app::backups::fetch;
use openmind_core::backup::{Manifest, Seal, Stopped, TableSum, Tally, Unpacker};
use openmind_platform::ambient::WorkerClock;
use openmind_platform::archive::BucketArchive;
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{Copier, TrialRestore};
use openmind_ports::database::DbFault;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::backup::restore;
use openmind_store::repos::SqlStore;
use worker::{
    DurableObject, Env, Method, ObjectNamespace, Request, RequestInit, Response, Result, State,
    durable_object, wasm_bindgen,
};

use crate::settings;

/// If a trial is cut short, what it left is wiped after this time.
const WIPE_AFTER: Duration = Duration::from_secs(3600);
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
            Ok(sums) => Response::from_json(&sums),
            Err(why) => {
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

impl TrialDatabase {
    async fn wipe(&self) -> Result<()> {
        self.state.storage().delete_alarm().await?;
        self.state.storage().delete_all().await
    }

    async fn run(&self, manifest: &Manifest) -> std::result::Result<Vec<TableSum>, String> {
        let secrets = settings::secrets(&self.env).ok_or("no root key")?;
        let seal = Seal {
            root: &secrets.root,
            backup: &manifest.backup_id,
        };
        let archive: BucketArchive = settings::archive(&self.env);
        let parts = fetch(&archive, seal, manifest.parts).await;
        let parts = parts.map_err(|fault| fault.to_string())?;
        let database = DurableDatabase::of(&self.state);
        let when = (manifest.schema_version, WorkerClock.now());
        let unreadable = DbFault::Corrupt { column: "backup" };
        let restored = restore(&database, when, |each| {
            let mut unpacker = Unpacker::default();
            let lines = parts
                .iter()
                .try_for_each(|part| unpacker.add(part, each))
                .and_then(|()| unpacker.finish(each));
            lines.map_err(|stopped| match stopped {
                Stopped::Broken => unreadable,
                Stopped::By(fault) => fault,
            })
        });
        restored.map_err(|fault| fault.to_string())?;
        let mut tally = Tally::default();
        let copied = SqlStore(database).copy_out(&mut |line| {
            tally.add(line);
            Ok(())
        });
        copied.map_err(|fault| fault.to_string())?;
        Ok(tally.finish())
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

    async fn ask(&self, manifest: &Manifest) -> Result<Vec<TableSum>> {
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
    async fn run(&self, manifest: &Manifest) -> std::result::Result<Vec<TableSum>, ServiceFault> {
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
