//! The one Durable Object of the control plane: its book, its alarm and its guards.

use std::cell::Cell;
use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use openmind_cloud::book::{self, Book, MigrateFault};
use openmind_cloud::run_due;
use openmind_core::keys::{same, token_hash};
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_platform::database::DurableDatabase;
use openmind_platform::moments::DurableMoments;
use openmind_platform::waking::Waking;
use openmind_ports::ambient::Clock;
use openmind_store::migrations::Before;
use openmind_store::way_back::{self, Next, NoWayBack};
use worker::{
    DurableObject, Env, Method, Request, Response, Result, State, durable_object, wasm_bindgen,
};

use crate::asked::{self, Asked, Mistake};
use crate::calls::{self, Call};
use crate::ports::{DispatchInside, KvDirectory, ReleasePackages};
use crate::reply;
use crate::settings::{Operator, Settings};
use crate::{DIRECTORY, DISPATCH, RELEASES};

const SOONER: SignedDuration = SignedDuration::from_secs(1);
const RETRY: SignedDuration = SignedDuration::from_secs(60);
const RELEASING_RETRY: SignedDuration = SignedDuration::from_secs(10);

#[durable_object]
pub struct ControlRoom {
    state: State,
    env: Env,
    domain: String,
    /// Settled once: on waking, or by the first call if newer steps have to run first.
    store: Waking<Book<DurableDatabase>>,
    is_running: Cell<bool>,
    is_releasing: Cell<bool>,
    is_ticketing: Cell<bool>,
}

impl fmt::Debug for ControlRoom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ControlRoom").finish_non_exhaustive()
    }
}

impl DurableObject for ControlRoom {
    fn new(state: State, env: Env) -> Self {
        let domain = env
            .var("DOMAIN")
            .ok()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let room = Self {
            state,
            env,
            domain,
            store: Waking::default(),
            is_running: Cell::new(false),
            is_releasing: Cell::new(false),
            is_ticketing: Cell::new(false),
        };
        room.open(Before::Unknown);
        room
    }

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        self.make_ready().await;
        let settings = match Settings::read(&self.env) {
            Ok(settings) => settings,
            Err(name) => {
                worker::console_error!("missing setting: {name}");
                return reply::unavailable();
            }
        };
        if request.method() == Method::Post && request.path() == "/sweep" {
            return self.sweep().await;
        }
        let book = match self.store() {
            Ok(book) => book,
            Err(fault) => {
                worker::console_error!("control: {fault}");
                return reply::unavailable();
            }
        };
        let Some(operator) = operator_of(&request, &settings.operators) else {
            return reply::unauthorized();
        };
        let _releasing = match self.release_turn(&request) {
            ReleaseTurn::Held(held) => held,
            ReleaseTurn::Busy => return reply::refusal("busy"),
        };
        let is_ticket = request.method() == Method::Post
            && request.path().starts_with("/v1/instances/")
            && request.path().ends_with("/ticket");
        let _ticketing = if is_ticket {
            match Held::take(&self.is_ticketing) {
                Some(held) => Some(held),
                None => return reply::refusal("busy"),
            }
        } else {
            None
        };
        let (asked, body) = match read_asked(&mut request).await? {
            Ok(parts) => parts,
            Err(response) => return Ok(response),
        };
        let call = Call {
            book,
            settings: &settings,
            operator: &operator,
        };
        let outcome = self.answer(&call, asked, &body).await?;
        if outcome.wakes {
            self.wake_now().await;
        }
        Ok(outcome.response)
    }

    async fn alarm(&self) -> Result<Response> {
        self.make_ready().await;
        let started = WorkerClock.now().as_millisecond();
        if self.is_releasing.get() {
            self.retry_in(RELEASING_RETRY, started).await;
            return Response::empty();
        }
        let Some(_running) = Held::take(&self.is_running) else {
            return Response::empty();
        };
        let settings = match Settings::read(&self.env) {
            Ok(settings) => settings,
            Err(name) => {
                worker::console_error!("missing setting: {name}");
                self.retry_soon(started).await;
                return Response::empty();
            }
        };
        let outcome = self.run_once(&settings).await;
        match outcome {
            Ok(Some(at)) => {
                if let Err(fault) = self.after_run(at, started).await {
                    worker::console_error!("alarm: {fault}");
                }
            }
            Ok(None) => {}
            Err(reason) => {
                worker::console_error!("alarm: {reason}");
                self.retry_soon(started).await;
            }
        }
        Response::empty()
    }
}

impl ControlRoom {
    pub(crate) fn env(&self) -> &Env {
        &self.env
    }

    pub(crate) fn state(&self) -> &State {
        &self.state
    }

    pub(crate) fn store(&self) -> std::result::Result<&Book<DurableDatabase>, String> {
        self.store.get()
    }

    fn open(&self, before: Before) {
        let database = DurableDatabase::of(&self.state);
        match book::open(database, &self.domain, WorkerClock.now(), before) {
            Err(fault @ MigrateFault::NeedsWayBack) => {
                self.store.wait_for(fault.to_string());
            }
            went => self.store.settle(went.map_err(|fault| fault.to_string())),
        }
    }

    /// As each instance does it: newer steps run once the way back to before them is kept.
    async fn make_ready(&self) {
        let keep = async {
            self.keep_way_back()
                .await
                .map_err(|fault| fault.to_string())
        };
        let went = self.store.once(keep, || self.open(Before::Kept)).await;
        if let Err(fault) = went {
            worker::console_error!("before an upgrade: {fault}");
        }
    }

    async fn keep_way_back(&self) -> std::result::Result<(), NoWayBack> {
        let database = DurableDatabase::of(&self.state);
        let moments = DurableMoments::of(&self.state);
        let archive = BucketArchive {
            bucket: self.env.bucket(RELEASES).ok(),
        };
        let next = Next {
            release: None,
            steps: book::STEPS.len(),
            newest_event: None,
        };
        let now = WorkerClock.now();
        let kept = way_back::keep((&moments, &archive), &database, next, now).await?;
        worker::console_log!("before newer steps the database was at {}", kept.bookmark);
        Ok(())
    }

    async fn run_once(
        &self,
        settings: &Settings,
    ) -> std::result::Result<Option<Timestamp>, String> {
        let book = self.store()?;
        let bucket = self.env.bucket(RELEASES).map_err(|_| RELEASES.to_owned())?;
        let kv = self.env.kv(DIRECTORY).map_err(|_| DIRECTORY.to_owned())?;
        let packages = ReleasePackages::new(bucket, settings.release_keys.clone());
        let directory = KvDirectory::new(kv);
        let inside = DispatchInside {
            env: &self.env,
            binding: DISPATCH,
        };
        let host = calls::bound_host(settings, &packages, &directory, &inside);
        run_due(
            book,
            &host,
            &settings.sealing_key,
            &WorkerEntropy,
            &WorkerClock,
        )
        .await
        .map_err(|fault| fault.to_string())
    }

    async fn after_run(&self, at: Timestamp, started: i64) -> Result<()> {
        let floor = WorkerClock
            .now()
            .checked_add(SOONER)
            .unwrap_or(Timestamp::MAX);
        let at = if at < floor { floor } else { at };
        self.set_alarm_after(at, started).await
    }

    async fn retry_soon(&self, started: i64) {
        self.retry_in(RETRY, started).await;
    }

    async fn retry_in(&self, wait: SignedDuration, started: i64) {
        let at = WorkerClock
            .now()
            .checked_add(wait)
            .unwrap_or(Timestamp::MAX);
        if let Err(fault) = self.set_alarm_after(at, started).await {
            worker::console_error!("alarm: {fault}");
        }
    }

    async fn wake_now(&self) {
        if let Err(fault) = self.set_alarm_sooner(WorkerClock.now()).await {
            worker::console_error!("alarm: {fault}");
        }
    }

    pub(crate) async fn set_alarm_sooner(&self, at: Timestamp) -> Result<()> {
        let now = WorkerClock.now().as_millisecond();
        self.set_alarm_after(at, now).await
    }

    /// Sets the alarm unless one newer than the run that began at `started` is already sooner.
    async fn set_alarm_after(&self, at: Timestamp, started: i64) -> Result<()> {
        let wanted = at.as_millisecond();
        let existing = self.state.storage().get_alarm().await?;
        if existing.is_some_and(|existing| existing > started && existing <= wanted) {
            return Ok(());
        }
        let now = WorkerClock.now().as_millisecond();
        let delay = wanted.saturating_sub(now).max(0);
        let millis = u64::try_from(delay).unwrap_or(u64::MAX);
        self.state
            .storage()
            .set_alarm(Duration::from_millis(millis))
            .await
    }
}

/// Who may write a release now: a release waits while a run is going on, and another upload waits.
enum ReleaseTurn<'a> {
    Held(Option<Held<'a>>),
    Busy,
}

impl ControlRoom {
    fn release_turn(&self, request: &Request) -> ReleaseTurn<'_> {
        let is_upload = request.method() == Method::Put && request.path() == "/v1/releases";
        if !is_upload {
            return ReleaseTurn::Held(None);
        }
        if self.is_running.get() {
            return ReleaseTurn::Busy;
        }
        let Some(held) = Held::take(&self.is_releasing) else {
            return ReleaseTurn::Busy;
        };
        ReleaseTurn::Held(Some(held))
    }
}

/// Holds a flag while it is in use and clears it on the way out, however the work ended.
struct Held<'a>(&'a Cell<bool>);

impl<'a> Held<'a> {
    fn take(cell: &'a Cell<bool>) -> Option<Self> {
        if cell.replace(true) {
            None
        } else {
            Some(Self(cell))
        }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

async fn read_asked(
    request: &mut Request,
) -> Result<std::result::Result<(Asked, Vec<u8>), Response>> {
    let method = request.method();
    let method_name = method.as_ref();
    let path = request.path();
    let limit = asked::body_limit(method_name, &path);
    let length = request
        .headers()
        .get("Content-Length")?
        .and_then(|text| text.parse::<usize>().ok());
    if length.is_some_and(|length| length > limit) {
        return Ok(Err(reply::too_large()?));
    }
    let query = request
        .url()
        .ok()
        .and_then(|url| url.query().map(str::to_owned));
    let body = if method == Method::Get {
        Vec::new()
    } else {
        let Ok(body) = request.bytes().await else {
            return Ok(Err(reply::bad_body()?));
        };
        body
    };
    if body.len() > limit {
        return Ok(Err(reply::too_large()?));
    }
    match asked::asked(method_name, &path, query.as_deref(), &body) {
        Ok(asked) => Ok(Ok((asked, body))),
        Err(Mistake::NotFound) => Ok(Err(reply::not_found()?)),
        Err(Mistake::BadBody) => Ok(Err(reply::bad_body()?)),
        Err(Mistake::TooLarge) => Ok(Err(reply::too_large()?)),
    }
}

fn operator_of(request: &Request, operators: &[Operator]) -> Option<String> {
    let sent = request.headers().get("Authorization").ok()??;
    let key = sent.strip_prefix("Bearer ")?;
    let hash = token_hash(key);
    let mut found: Option<&str> = None;
    for operator in operators {
        let is_same = same(hash.as_bytes(), operator.hash.as_bytes());
        if is_same && found.is_none() {
            found = Some(&operator.name);
        }
    }
    found.map(str::to_owned)
}
