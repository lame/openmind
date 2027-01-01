//! Sends every change to another company while the object is awake, and wakes it again when
//! something is left to send (`docs/design/31-ledger.md`).

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use futures_util::future::join;
use jiff::{SignedDuration, Timestamp};
use openmind_adapters::amazon::storage::AmazonS3;
use openmind_app::backups::Stuck;
use openmind_app::ledger::{CareTools, CopyTools, Tools, begin_anew, copy, send, tend};
use openmind_app::{upkeep, watch};
use openmind_core::keys::RootKey;
use openmind_core::ledger::TriedRule;
use openmind_core::sign_in::after;
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_ports::ambient::Clock as _;
use openmind_ports::database::DbFault;
use openmind_ports::ledger::LedgerBook as _;
use openmind_store::repos::SqlStore;
use worker::{Env, State, Storage};

use crate::one_at_a_time::OneAtATime;
use crate::pause::Pause;
use crate::records::{Db, Records};
use crate::settings::{self, LedgerSetting};
use crate::trial_restore::TrialRoom;

/// While something is on its way, and after a fault of our own.
const LATER: SignedDuration = SignedDuration::from_secs(60);
/// Before the set-up. Each change looks again anyway.
const MUCH_LATER: SignedDuration = SignedDuration::from_hours(1);

/// The one that sends. It lives on while an answer is on its way, also when the request that
/// started it is over.
pub(crate) struct LedgerDesk(Rc<Desk>);

struct Desk {
    store: Records,
    storage: Storage,
    setting: LedgerSetting<AmazonS3>,
    root: Option<RootKey>,
    busy: OneAtATime,
    is_compared: Cell<bool>,
    is_settled: Cell<bool>,
    /// When it wants to be woken. `None` before the first look.
    next: Cell<Option<Timestamp>>,
}

impl fmt::Debug for LedgerDesk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LedgerDesk").finish_non_exhaustive()
    }
}

impl LedgerDesk {
    pub(crate) fn of(state: &State, env: &Env) -> Self {
        Self(Rc::new(Desk {
            store: SqlStore(Db::of(state)),
            storage: state.storage(),
            setting: settings::ledger(env),
            root: settings::root(env),
            busy: OneAtATime::default(),
            is_compared: Cell::new(false),
            is_settled: Cell::new(false),
            next: Cell::new(None),
        }))
    }

    /// Sends what was just changed. Nobody waits for it, and one that runs already takes it along.
    pub(crate) fn go(&self, state: &State) {
        match &self.0.setting {
            LedgerSetting::On(_) => {
                let desk = Rc::clone(&self.0);
                state.wait_until(async move { desk.sends().await });
            }
            LedgerSetting::Off | LedgerSetting::Wrong => self.0.settle(),
        }
    }

    /// When the object has to be awake for this. `None` if there is nothing to send to.
    pub(crate) fn next(&self, now: Timestamp) -> Option<Timestamp> {
        if !matches!(self.0.setting, LedgerSetting::On(_)) {
            return None;
        }
        // One that is under way sets its own time when it is over.
        let is_busy = self.0.busy.enter().is_none();
        let next = self.0.next.get().filter(|_| !is_busy);
        Some(next.unwrap_or_else(|| after(now, LATER)))
    }

    /// A full copy, and what is done for the files that are there, each if it is time for it.
    pub(crate) async fn looks_after(
        &self,
        archive: &BucketArchive,
        trial: &TrialRoom,
    ) -> Result<Timestamp, DbFault> {
        let (copied, tended) = join(self.copies(archive), self.tends(archive, trial)).await;
        Ok(copied?.min(tended?))
    }

    async fn copies(&self, archive: &BucketArchive) -> Result<Timestamp, DbFault> {
        let Some((ledger, root)) = self.0.line() else {
            return Ok(Timestamp::MAX);
        };
        let with = CopyTools {
            store: &self.0.store,
            archive,
            breath: &Pause,
        };
        match copy(self.0.tools(ledger, root), with).await {
            Ok(next) => Ok(next),
            Err(Stuck::Db(fault)) => Err(fault),
            // It is written down when to try again, and the health page tells if that does not help.
            Err(stuck) => {
                let why = match &stuck {
                    Stuck::Service(fault) => fault.to_string(),
                    Stuck::Broken | Stuck::Db(_) => "the backup could not be read".to_owned(),
                };
                crate::trouble::log_platform("full copy for the ledger", &why);
                Ok(after(WorkerClock.now(), LATER))
            }
        }
    }

    /// The weekly proof and what follows from it.
    async fn tends(
        &self,
        archive: &BucketArchive,
        trial: &TrialRoom,
    ) -> Result<Timestamp, DbFault> {
        let Some((ledger, root)) = self.0.line() else {
            return Ok(Timestamp::MAX);
        };
        let with = CareTools {
            store: &self.0.store,
            archive,
            room: trial,
        };
        match tend(self.0.tools(ledger, root), with).await {
            Ok(tended) => {
                for fault in &tended.faults {
                    crate::trouble::log_platform("care for the ledger", fault);
                }
                Ok(tended.next_at)
            }
            Err(Stuck::Db(fault)) => Err(fault),
            // It is written down when to try again. If nothing is proven for long, the health page
            // tells.
            Err(stuck) => {
                crate::trouble::log_platform("care for the ledger", &stuck);
                Ok(after(WorkerClock.now(), LATER))
            }
        }
    }

    /// A person wants a new generation. `false` if there is no ledger.
    pub(crate) fn begin_anew(&self) -> Result<bool, DbFault> {
        let Some((ledger, root)) = self.0.line() else {
            return Ok(false);
        };
        begin_anew(self.0.tools(ledger, root), &self.0.store).map(|()| true)
    }

    /// Tries each rule of the bucket. Nothing where there is no ledger.
    pub(crate) async fn tries(&self) -> Vec<TriedRule> {
        let Some((ledger, _)) = self.0.line() else {
            return Vec::new();
        };
        let now = WorkerClock.now().as_millisecond();
        ledger.tries(&format!("{now:015}")).await
    }

    pub(crate) fn is_on(&self) -> bool {
        self.0.line().is_some()
    }
}

impl Desk {
    fn line(&self) -> Option<(&AmazonS3, &RootKey)> {
        let LedgerSetting::On(ledger) = &self.setting else {
            return None;
        };
        Some((ledger, self.root.as_ref()?))
    }

    fn tools<'a>(&'a self, ledger: &'a AmazonS3, root: &'a RootKey) -> Tools<'a> {
        Tools {
            book: &self.store,
            ledger,
            root,
            clock: &WorkerClock,
            ids: &IDS,
            entropy: &WorkerEntropy,
            is_compared: &self.is_compared,
        }
    }

    async fn sends(&self) {
        let Some((ledger, root)) = self.line() else {
            return;
        };
        let next = {
            let Some(_inside) = self.busy.enter() else {
                return;
            };
            self.settle();
            let went = match self.may_send() {
                Ok(true) => {
                    self.wake_if_cut_short().await;
                    send(self.tools(ledger, root)).await
                }
                Ok(false) => Ok(after(WorkerClock.now(), MUCH_LATER)),
                Err(fault) => Err(fault),
            };
            went.unwrap_or_else(|fault| {
                crate::trouble::log("ledger", &fault);
                after(WorkerClock.now(), LATER)
            })
        };
        self.next.set(Some(next));
        if let Err(fault) = self.wake_by(next).await {
            crate::trouble::log_platform("ledger", &fault);
        }
    }

    /// A new installation that gets everything back from there has nothing to add before. Its empty
    /// copy would be the newest one, and the next rebuild would take it.
    fn may_send(&self) -> Result<bool, DbFault> {
        Ok(self.store.sending()?.is_some() || upkeep::facts(&self.store)?.is_set_up)
    }

    /// If this object ends while something is on its way, another one goes on with it soon.
    async fn wake_if_cut_short(&self) {
        let waits = watch::ledger_waits(&self.store).unwrap_or(true);
        if waits && let Err(fault) = self.wake_by(after(WorkerClock.now(), LATER)).await {
            crate::trouble::log_platform("ledger", &fault);
        }
    }

    /// Leaves an alarm that comes sooner as it is.
    async fn wake_by(&self, next: Timestamp) -> worker::Result<()> {
        let set = self.storage.get_alarm().await?;
        if set.is_some_and(|set| set <= next.as_millisecond()) {
            return Ok(());
        }
        let wait = Duration::try_from(next.duration_since(WorkerClock.now()));
        self.storage.set_alarm(wait.unwrap_or_default()).await
    }

    /// What the settings say, written down once while this object lives.
    fn settle(&self) {
        if self.is_settled.replace(true) {
            return;
        }
        let now = WorkerClock.now();
        let settled = match self.setting {
            LedgerSetting::On(_) => self.store.settings_are(None),
            // What waits stays, because someone is about to mend them.
            LedgerSetting::Wrong => self.store.settings_are(Some(now)),
            LedgerSetting::Off => self.turn_off(now),
        };
        if let Err(fault) = settled {
            self.is_settled.set(false);
            crate::trouble::log("ledger", &fault);
        }
    }

    /// Someone took the settings away. Without this, the database would keep every change for ever.
    fn turn_off(&self, now: Timestamp) -> Result<(), DbFault> {
        self.store.settings_are(None)?;
        match self.store.sending()? {
            Some(_) => self.store.turn_off(now),
            None => Ok(()),
        }
    }
}
