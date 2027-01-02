//! The variables in use, and what is built from them. Whoever holds a [`Loaded`] keeps it to the
//! end of its work, so a change never meets half of a request.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use futures_util::lock::Mutex;
use jiff::{SignedDuration, Timestamp};
use openmind_app::action::{Ask, Secrets};
use openmind_app::sign_in::Caller;
use openmind_app::variables::live_values;
use openmind_contract::problem::ProblemCode;
use openmind_core::variable::{Deployment, Values};
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_ports::ambient::Clock;
use openmind_ports::messages::MessageSender as _;
use openmind_ports::service::FaultKind;
use openmind_store::repos::SqlStore;
use worker::{Env, Request, State, Storage};

use crate::records::{Db, Records};
use crate::settings::{self, ForTests, KeptMail, Mail};
use crate::telemetry::Telemetry;

/// How long a test deployment goes on with what it got.
const GOOD_FOR: SignedDuration = SignedDuration::from_mins(5);
/// After the live one did not answer.
const ASK_AGAIN: SignedDuration = SignedDuration::from_mins(1);
/// Where the name is kept, because an alarm comes without an address.
const NAME: &str = "deployment";

pub struct Loaded {
    pub secrets: Secrets,
    pub messages: Mail,
}

impl Loaded {
    pub fn ask<'a>(&'a self, who: &'a Caller, now: Timestamp, origin: &'a str) -> Ask<'a> {
        Ask {
            actor: &who.actor,
            page: who.page.as_ref(),
            connection: who.connection,
            network: who.network.as_deref().unwrap_or_default(),
            at_box: who.at_box.as_ref(),
            session: who.session.as_ref(),
            desk: who.desk.as_ref(),
            now,
            origin,
            ids: &IDS,
            entropy: &WorkerEntropy,
            secrets: &self.secrets,
            sends_marketing: self.messages.takes_marketing(),
            outside: None,
            pieces: None,
        }
    }
}

pub struct InUse {
    env: Env,
    storage: Storage,
    for_tests: Option<ForTests>,
    /// Where a try-out studio keeps its mail.
    kept: Option<KeptMail>,
    loaded: RefCell<Option<Rc<Loaded>>>,
    /// The name it was opened at. Only a test deployment has one.
    name: RefCell<Option<Deployment>>,
    /// What the live one said last. `None`: nothing yet. It is kept nowhere else.
    got: RefCell<Option<Values>>,
    /// Held while the live one is asked. Whoever comes then waits for the same answer.
    asking: Mutex<()>,
    ask_from: Cell<Timestamp>,
}

impl InUse {
    pub fn of(env: Env, state: &State) -> Self {
        let kept = || Rc::new(SqlStore(Db::of(state)));
        Self {
            for_tests: settings::for_tests(&env),
            kept: settings::is_try_out(&env).then(kept),
            env,
            storage: state.storage(),
            loaded: RefCell::default(),
            name: RefCell::default(),
            got: RefCell::default(),
            asking: Mutex::new(()),
            ask_from: Cell::new(Timestamp::UNIX_EPOCH),
        }
    }

    /// Reads them if that is due. A test deployment that gets no answer goes on with what it has.
    pub async fn now(&self, store: &Records) -> Result<Rc<Loaded>, ProblemCode> {
        if let Some(for_tests) = &self.for_tests {
            self.ask_live(for_tests).await;
        }
        let kept = self.loaded.borrow().clone();
        if let Some(loaded) = kept {
            return Ok(loaded);
        }
        let loaded = Rc::new(self.load(store)?);
        self.loaded.replace(Some(Rc::clone(&loaded)));
        Ok(loaded)
    }

    /// A test deployment that never got an answer. What it sends now would fail for good, though a
    /// minute later it may have what it needs.
    pub fn has_to_wait(&self) -> bool {
        let asks = self.for_tests.as_ref().is_some_and(|it| it.live.is_some());
        asks && self.got.borrow().is_none()
    }

    /// Someone may have changed one, so they are read again.
    pub fn changed(&self) {
        self.loaded.take();
    }

    /// Where a test deployment was opened says its name.
    pub async fn opened_at(&self, request: &Request) {
        let Some(for_tests) = self.for_tests.as_ref().filter(|it| it.name.is_none()) else {
            return;
        };
        let url = request.url().ok();
        let host = url.as_ref().and_then(|url| url.host_str());
        let Some(at) = host.and_then(|host| Deployment::at(host, &for_tests.of)) else {
            return;
        };
        let known = self.kept_name().await;
        let name = match &known {
            Some(known) => known.clone().also_at(at),
            None => at,
        };
        if known.as_ref() != Some(&name) {
            self.storage.put(NAME, name.as_str()).await.ok();
            self.name.replace(Some(name));
            self.ask_from.set(Timestamp::UNIX_EPOCH);
        }
    }

    async fn kept_name(&self) -> Option<Deployment> {
        let known = self.name.borrow().clone();
        if known.is_some() {
            return known;
        }
        let kept: Option<String> = self.storage.get(NAME).await.ok().flatten();
        let kept = kept.and_then(|name| name.parse().ok());
        self.name.replace(kept.clone());
        kept
    }

    async fn ask_live(&self, for_tests: &ForTests) {
        let Some((live, key)) = &for_tests.live else {
            return;
        };
        let _asking = self.asking.lock().await;
        let now = WorkerClock.now();
        if now < self.ask_from.get() {
            return;
        }
        self.ask_from.set(later(now, ASK_AGAIN));
        let name = match &for_tests.name {
            Some(name) => Some(name.clone()),
            None => self.kept_name().await,
        };
        // The client wrote down what went wrong.
        match live.read(key, name.as_ref()).await {
            Ok(values) => {
                self.got.replace(Some(values));
                // Its name can have become clear meanwhile. Then it asks again at once.
                if for_tests.name.is_some() || *self.name.borrow() == name {
                    self.ask_from.set(later(now, GOOD_FOR));
                }
            }
            // The key is not the right one, and waiting does not mend that.
            Err(fault) if fault.kind == FaultKind::SignIn => {
                self.got.borrow_mut().get_or_insert_default();
            }
            Err(_) => return,
        }
        self.loaded.take();
    }

    fn load(&self, store: &Records) -> Result<Loaded, ProblemCode> {
        let root = settings::root(&self.env).ok_or(ProblemCode::NotSetUp)?;
        let given = settings::given(&self.env);
        let is_test = self.for_tests.is_some();
        let set = if is_test {
            self.got.borrow().clone().unwrap_or_default()
        } else {
            live_values(store, &root).map_err(|fault| {
                crate::trouble::log("variables", &fault);
                ProblemCode::Unavailable
            })?
        };
        let variables = set.or(&given);
        Ok(Loaded {
            messages: settings::messages(&self.env, &variables, self.kept.as_ref()),
            secrets: Secrets {
                root,
                set_up_code: settings::set_up_code(&self.env),
                variables,
                given,
                is_test,
                is_monitored: Telemetry::of(&self.env).is_some(),
            },
        })
    }
}

fn later(at: Timestamp, time: SignedDuration) -> Timestamp {
    at.saturating_add(time).unwrap_or(Timestamp::MAX)
}
