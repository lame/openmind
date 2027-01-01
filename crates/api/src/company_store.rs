//! The one Durable Object of a company. Its database is the authority for everything.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::{join3, join4};
use futures_util::lock::Mutex;
use jiff::{SignedDuration, Timestamp};
use openmind_adapters::linked::AllApps;
use openmind_adapters::move_side::MoveSide;
use openmind_adapters::old_systems::AllOldSystems;
use openmind_adapters::outside_sign_in::OpenIdConnect;
use openmind_adapters::programs::DescribedPrograms;
use openmind_adapters::realtime::RealtimeHosts;
use openmind_adapters::stream::StreamHosts;
use openmind_adapters::stripe::StripeAccounts;
use openmind_adapters::twilio::TwilioAccounts;
use openmind_adapters::websites::CalledWebsites;
use openmind_app::action::{Ask, Secrets};
use openmind_app::backups::clear;
use openmind_app::backups::{self, Tools};
use openmind_app::before::Services;
use openmind_app::checkout::{box_page, news};
use openmind_app::effects::{self, Outside};
use openmind_app::flags::triggers::PULLED_AT;
use openmind_app::imports::answers;
use openmind_app::imports::heard;
use openmind_app::imports::job as imports;
use openmind_app::jobs;
use openmind_app::live;
use openmind_app::marketing::links::FOLDER;
use openmind_app::marketing::returned;
use openmind_app::marketing::sending::STOP_AT_ONCE;
use openmind_app::older_browsers;
use openmind_app::restore::{RestoreFault, Restoring, restore};
use openmind_app::sign_in::on_site::{self, caller_from};
use openmind_app::sign_in::{Caller, caller};
use openmind_app::sites::serves;
use openmind_app::texts::accounts::ANSWERS;
use openmind_app::watch::{self, Looked};
use openmind_app::{try_out, variables};
use openmind_contract::problem::ProblemCode;
use openmind_contract::upkeep::{RestoreAnswer, RestoreRefusal};
use openmind_core::id::{Backup, Id};
use openmind_core::keys::RootKey;
use openmind_core::sign_in::after;
use openmind_core::telemetry::Kind;
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::archive::BucketArchive;
use openmind_platform::files::BucketFiles;
use openmind_platform::http::WorkerPause;
use openmind_platform::moments::DurableMoments;
use openmind_platform::recording::recorded;
use openmind_platform::waking::Waking;
use openmind_ports::ambient::Clock;
use openmind_ports::apart::{AsksCopy, Question, Said};
use openmind_ports::backups::{Archive, Breath};
use openmind_ports::database::DbFault;
use openmind_ports::files::Files;
use openmind_ports::moments::Moments;
use openmind_ports::old_system::OldSystems;
use openmind_ports::repos::Store;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::robots::RobotChecks;
use openmind_store::backup::sign_off;
use openmind_store::exchange;
use openmind_store::migrations::{self, Before, MigrateFault};
use openmind_store::repos::SqlStore;
use openmind_store::way_back::{self, Next, NoWayBack};
use worker::js_sys::{self, Function, Reflect};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::{
    Delay, DurableObject, Env, Method, Request, Response, Result, State, WebSocket,
    WebSocketIncomingMessage, WebSocketPair, durable_object, wasm_bindgen,
};

use crate::breath;
use crate::caller::{self, Brought, read};
use crate::connection;
use crate::files;
use crate::ledger::LedgerDesk;
use crate::made_up_cards::{MadeUpCards, NowOrLater};
use crate::one_at_a_time::OneAtATime;
use crate::pause::Pause;
use crate::public;
use crate::records::{Db, Records};
use crate::reports_copy::Reports;
use crate::telemetry::{self, Telemetry, handing_over, next_beat, slot};
use crate::trial_restore::TrialRoom;
use crate::variables::{InUse, Loaded};
use crate::{routes, settings};

/// After a failure that has no better time.
pub(crate) const TRY_AGAIN: Duration = Duration::from_secs(60);
/// How long things are sent between two jobs, before the jobs go on without that.
const SENT_BETWEEN_JOBS: SignedDuration = SignedDuration::from_secs(10);
/// Between two looks for something to send, while longer work runs.
const BETWEEN: Duration = Duration::from_secs(1);
/// Before an object ends that has an answer on its way.
const TO_ANSWER_MS: u32 = 200;
/// How long an import goes on without starting anew.
const IMPORTS_FOR: SignedDuration = SignedDuration::from_secs(60);
/// A code of our own for a closed WebSocket: what this page may hear of has changed.
pub(crate) const COME_AGAIN: u16 = 4000;

/// When to come back.
type Went = std::result::Result<Timestamp, DbFault>;

#[durable_object]
pub struct CompanyStore {
    state: State,
    pub(crate) env: Env,
    /// Only there if the database has the shape this release expects. Settled once: on waking, or
    /// by the first request if steps of a newer release have to run first.
    store: Waking<Records>,
    is_try_out: bool,
    pub(crate) in_use: InUse,
    files: Rc<BucketFiles>,
    outside_sign_in: OpenIdConnect,
    programs: DescribedPrograms,
    accounts: StripeAccounts,
    /// Only in a try-out studio.
    made_up_cards: Rc<NowOrLater>,
    websites: CalledWebsites,
    apps: AllApps,
    old_systems: AllOldSystems,
    texting: TwilioAccounts,
    videos: StreamHosts,
    rooms: RealtimeHosts,
    robots: Rc<dyn RobotChecks>,
    archive: BucketArchive,
    pub(crate) old_sides: MoveSide,
    pub(crate) trial: TrialRoom,
    reports: Reports,
    /// A second restore would throw away what the first one gathers.
    restoring: OneAtATime,
    /// Whoever wants to clear or to restore while someone clears waits for that.
    clearing: Mutex<()>,
    /// What this copy of the object has begun and not finished.
    pub(crate) running: Cell<u32>,
    /// The last event that the listeners know of. Every change goes through this object, so what
    /// is there when it wakes was told before it slept.
    told: Cell<i64>,
    telemetry: Option<Telemetry>,
    pub(crate) ledger: LedgerDesk,
    /// The last look that was sent.
    beat: Cell<i64>,
}

impl fmt::Debug for CompanyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompanyStore").finish_non_exhaustive()
    }
}

impl DurableObject for CompanyStore {
    fn new(state: State, env: Env) -> Self {
        let is_try_out = settings::is_try_out(&env);
        let made_up_cards = Rc::new(NowOrLater::default());
        let company = Self {
            told: Cell::new(0),
            telemetry: Telemetry::of(&env),
            ledger: LedgerDesk::of(&state, &env),
            beat: Cell::new(0),
            running: Cell::new(0),
            is_try_out,
            in_use: InUse::of(env.clone(), &state),
            state,
            store: Waking::default(),
            files: Rc::new(settings::files(&env)),
            outside_sign_in: settings::outside_sign_in(&env),
            programs: settings::programs(&env),
            accounts: settings::card_accounts(&env, is_try_out.then(|| Rc::clone(&made_up_cards))),
            made_up_cards,
            websites: settings::websites(&env),
            apps: settings::apps(&env),
            old_systems: settings::old_systems(&env),
            texting: settings::text_accounts(&env),
            videos: settings::videos(&env),
            rooms: settings::rooms(&env),
            robots: settings::robots(&env),
            archive: settings::archive(&env),
            old_sides: settings::move_side(&env),
            trial: TrialRoom::of(&env),
            reports: Reports::of(&env),
            restoring: OneAtATime::default(),
            clearing: Mutex::new(()),
            env,
        };
        company.open(Before::Unknown);
        company
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        let answered = if self.telemetry.is_some() {
            handing_over(self.hears(request)).await
        } else {
            self.hears(request).await
        };
        self.send_changes();
        answered
    }

    /// Never fails, because the platform gives up on an alarm that fails six times.
    async fn alarm(&self) -> Result<Response> {
        let Some(telemetry) = self.telemetry.clone() else {
            return self.wakes().await;
        };
        let began_at = WorkerClock.now();
        let (went, work) = recorded(self.wakes()).await;
        let went_well = went.is_ok() && work.faults.is_empty();
        let times = (began_at, WorkerClock.now());
        let seen = telemetry::seen(Kind::Alarm { went_well }, times, work);
        self.state.wait_until(telemetry.keep(seen));
        went
    }

    /// Nobody has anything to say here. Without this, the platform would log a fault.
    async fn websocket_message(
        &self,
        _socket: WebSocket,
        _message: WebSocketIncomingMessage,
    ) -> Result<()> {
        Ok(())
    }

    async fn websocket_close(
        &self,
        _socket: WebSocket,
        _code: usize,
        _reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        Ok(())
    }
}

#[async_trait(?Send)]
impl AsksCopy for CompanyStore {
    async fn ask(&self, question: &Question) -> Option<Said> {
        self.reports.ask(self.store().ok()?, question).await
    }
}

impl CompanyStore {
    /// The records, or why there are none.
    pub(crate) fn store(&self) -> std::result::Result<&Records, String> {
        self.store.get()
    }

    /// Every change goes to another company at once. Only once the steps of a newer release are over,
    /// because they write without being seen.
    fn send_changes(&self) {
        if self.store().is_ok() {
            self.ledger.go(&self.state);
        }
    }

    /// Brings the database to the shape of this release, unless a way back has to be kept first.
    fn open(&self, before: Before) {
        let now = WorkerClock.now();
        let database = Db::of(&self.state);
        let went = match migrations::upgrade(&database, now, before) {
            Err(MigrateFault::NeedsWayBack) => {
                return self.store.wait_for(MigrateFault::NeedsWayBack.to_string());
            }
            went => went.map_err(|fault| fault.to_string()),
        };
        let store = went.and_then(|_| {
            let store = SqlStore(database);
            let fits = try_out::settle(&store, self.is_try_out, now);
            fits.map_err(|fault| fault.to_string())?;
            sign_off(&store.0).map_err(|fault| fault.to_string())?;
            if self.is_try_out {
                let cards = MadeUpCards::of(&self.state);
                let cards = cards.map_err(|fault| format!("made-up cards: {fault}"))?;
                self.made_up_cards.come(cards);
            }
            self.told.set(live::newest(&store).unwrap_or(0));
            Ok(store)
        });
        self.store.settle(store);
    }

    /// Runs the steps of a newer release, once the way back to before them is in the bucket. If it
    /// cannot be kept, nothing has changed, and the next request tries again.
    async fn make_ready(&self) {
        if self.store.is_settled() {
            return;
        }
        // A step finds an index by its true name only. How long this takes has no limit, because it
        // waits for nothing outside.
        let cleared = match self.clear_after_restore(&Pause).await {
            Ok(true) => Ok(()),
            Ok(false) => Err("a restore is running".to_owned()),
            Err(fault) => Err(fault.to_string()),
        };
        if let Err(why) = cleared {
            crate::trouble::log_platform("before an upgrade", &why);
            self.store.wait_for(why);
            return;
        }
        let keep = async {
            let kept = self.keep_way_back().await;
            kept.map_err(|fault| fault.to_string())
        };
        let went = self.store.once(keep, || self.open(Before::Kept)).await;
        if let Err(fault) = went {
            crate::trouble::log_platform("before an upgrade", &fault);
        }
    }

    /// Throws away, a little at a time, what the last restore put away or left.
    /// `false` while a restore is running.
    async fn clear_after_restore(&self, breath: &dyn Breath) -> std::result::Result<bool, DbFault> {
        let store = SqlStore(Db::of(&self.state));
        if exchange::is_cleared(&store.0)? {
            return Ok(true);
        }
        let _turn = self.clearing.lock().await;
        match self.restoring.enter() {
            Some(_inside) => clear(&store, breath).await.map(|()| true),
            None => Ok(false),
        }
    }

    async fn keep_way_back(&self) -> std::result::Result<(), NoWayBack> {
        let database = Db::of(&self.state);
        let release = settings::said(&self.env, "RELEASE");
        let next = Next {
            release: release.as_deref(),
            steps: migrations::ALL.len(),
            newest_event: way_back::newest_event(&database)?,
        };
        let moments = DurableMoments::of(&self.state);
        let ports: (&dyn Moments, &dyn Archive) = (&moments, &self.archive);
        let kept = way_back::keep(ports, &database, next, WorkerClock.now()).await?;
        // The bucket can get lost too.
        worker::console_log!(
            "before the steps {} to {} the database was at {}",
            kept.steps_before.saturating_add(1),
            kept.steps_after,
            kept.bookmark
        );
        Ok(())
    }

    async fn hears(&self, request: Request) -> Result<Response> {
        self.make_ready().await;
        if request.path().starts_with(crate::upkeep::FOLDER) {
            return crate::upkeep::answer(self, request).await;
        }
        if request.path().starts_with(crate::moving::FOLDER) {
            return crate::moving::answer(self, request).await;
        }
        let store = match self.store() {
            Ok(store) => store,
            Err(fault) => {
                crate::trouble::log_platform("cannot start", &fault);
                return routes::problem(ProblemCode::Unavailable);
            }
        };
        if request.path() == "/api/health" {
            return Response::ok("ok");
        }
        let now = WorkerClock.now();
        let stance = match crate::standing::look(self, store, now).await {
            Ok(stance) => stance,
            Err(fault) => {
                crate::trouble::log("moving", &fault);
                return routes::problem(ProblemCode::Unavailable);
            }
        };
        match stance {
            crate::standing::Standing::New => {
                return crate::standing::moving_response(&request);
            }
            crate::standing::Standing::Shut(_) => {
                return self.shutting(store, request, now).await;
            }
            crate::standing::Standing::Moved(old) => {
                return self.passing_on(store, &old, request, now).await;
            }
            crate::standing::Standing::Run => {}
        }
        self.carry_on(store, request, now).await
    }

    async fn wakes(&self) -> Result<Response> {
        self.make_ready().await;
        // First, so that it says how late this is.
        self.look_around();
        let store = match self.store() {
            Ok(store) => store,
            Err(fault) => {
                crate::trouble::log_platform("cannot start", &fault);
                return self.wake_in(TRY_AGAIN).await;
            }
        };
        self.send_changes();
        let sending = SendsMail {
            studio: self,
            store,
            is_quick: Cell::new(true),
        };
        if let Err(fault) = self.clear_after_restore(&sending).await {
            crate::trouble::log("clearing after a restore", &fault);
        }
        let went = self.wakes_as_it_stands(store).await;
        // What was changed while it stands still or moves, too.
        self.send_changes();
        went
    }

    async fn wakes_as_it_stands(&self, store: &Records) -> Result<Response> {
        let now = WorkerClock.now();
        match crate::standing::look(self, store, now).await {
            Ok(crate::standing::Standing::New) => self.alarm_new_side(store, now).await,
            Ok(crate::standing::Standing::Moved(old)) => {
                crate::standing::alarm_moved(self, store, &old, now).await
            }
            Ok(crate::standing::Standing::Shut(old)) => {
                crate::standing::alarm_shut(self, store, &old, now).await
            }
            Ok(crate::standing::Standing::Run) => self.alarm_running(store, now).await,
            Err(fault) => {
                crate::trouble::log("moving", &fault);
                self.wake_in(TRY_AGAIN).await
            }
        }
    }

    /// Every five minutes it tells the operator's monitoring how things stand. What it hears nothing
    /// from has stopped, so this runs wherever the alarm does.
    fn look_around(&self) {
        let Some(telemetry) = self.telemetry.clone() else {
            return;
        };
        let now = WorkerClock.now();
        if self.beat.replace(slot(now)) == slot(now) {
            return;
        }
        let looked = self.store().ok().map(|store| {
            let mut found = None;
            let read = store.look(&mut |repos| {
                found = watch::look(repos, now)?;
                Ok(())
            });
            // While it stands still or has moved, nothing is late that should have been done here.
            read.map(|()| found.filter(|_| !stopped(store)))
        });
        let (is_read, looked) = match looked {
            None => (false, None),
            Some(Ok(found)) => (true, found),
            Some(Err(fault)) => {
                crate::trouble::log("looking around", &fault);
                (false, None)
            }
        };
        for job in looked.iter().flat_map(Looked::failed_jobs) {
            crate::trouble::log("job", &job);
        }
        let numbers = telemetry::numbers(is_read, looked.as_ref(), now);
        self.state.wait_until(telemetry.count(numbers, now));
    }

    async fn carry_on(
        &self,
        store: &Records,
        request: Request,
        now: Timestamp,
    ) -> Result<Response> {
        let _running = crate::standing::guard(self);
        if let Some(code) = request.path().strip_prefix(FOLDER) {
            return routes::follow(store, code, now, &request);
        }
        if request.path() == box_page::PAGE {
            return routes::box_rules(store);
        }
        if let Some(page) = request.headers().get("Origin")?.filter(|_| self.is_try_out)
            && let Err(fault) = try_out::let_in(store, &page, &IDS, now)
        {
            crate::trouble::log("a page of a try-out", &fault);
        }
        self.in_use.opened_at(&request).await;
        let with = match self.in_use.now(store).await {
            Ok(with) => with,
            Err(code) => return routes::problem(code),
        };
        self.serve(store, &with, request).await
    }

    async fn alarm_new_side(&self, store: &Records, now: Timestamp) -> Result<Response> {
        let _running = crate::standing::guard(self);
        let Ok(with) = self.in_use.now(store).await else {
            return self.wake_in(TRY_AGAIN).await;
        };
        match crate::move_door::run_engine(self, store, &with, now).await {
            Err(fault) => {
                crate::trouble::log("move", &fault);
                self.wake_in(TRY_AGAIN).await
            }
            Ok(Some(next)) => self.wake_at(Ok(next)).await,
            Ok(None) => {
                if crate::move_door::has_move(store).unwrap_or(true) {
                    return self.rest().await;
                }
                self.in_use.changed();
                self.alarm_running(store, WorkerClock.now()).await
            }
        }
    }

    async fn alarm_running(&self, store: &Records, now: Timestamp) -> Result<Response> {
        let Ok(with) = self.in_use.now(store).await else {
            return self.wake_in(TRY_AGAIN).await;
        };
        if self.in_use.has_to_wait() {
            return self.wake_in(TRY_AGAIN).await;
        }
        let _running = crate::standing::guard(self);
        if let Err(fault) = crate::standing::carry_kept_noes(store, now) {
            crate::trouble::log("kept noes", &fault);
        }
        let ask = with.ask(&Caller::JOB, now, "");
        let tools = Tools {
            store,
            copier: store,
            archive: &self.archive,
            trial: &self.trial,
            breath: &Pause,
        };
        // Backups, imports and connected apps can take long. A code to sign in with must not wait
        // for them, nor a free place.
        let still = Cell::new(3_u8);
        let ends = || still.set(still.get().saturating_sub(1));
        let longer = async {
            let kept: (&dyn Store, &dyn Files) = (store, &*self.files);
            let went = join3(
                backups::run_due(tools, &ask),
                import(kept, &self.old_systems, &with),
                self.ledger.looks_after(&self.archive, &self.trial),
            )
            .await;
            ends();
            went
        };
        let apps = async {
            let went = effects::run_apps(self.outside(store, &with)).await;
            ends();
            went
        };
        // The jobs say which app is behind, so they come before the apps.
        if let Err(fault) = self.jobs(store, &with, &ask).await {
            crate::trouble::log("jobs", &fault);
        }
        // With nothing to do, the first three are over before the work looks whether they are.
        let work = self.work(store, &with, &still);
        let all = join4(longer, apps, self.tend_reports(store, &with, &still), work).await;
        let ((backups, imports, ledger), apps, reports, (jobs, effects)) = all;
        self.tell(store);
        // Someone may have asked for something meanwhile.
        let jobs = jobs.and_then(|_| jobs::next(store, &JobName::ALL, WorkerClock.now()));
        let parts = [
            ("jobs", jobs),
            ("effects", effects),
            ("backups", backups),
            ("imports", imports),
            ("ledger", ledger),
            ("the copy for reports", reports),
            ("connected apps", apps),
        ];
        self.wake_at(soonest(parts)).await
    }

    async fn passing_on(
        &self,
        store: &Records,
        old: &openmind_core::moving::OldSide,
        request: Request,
        now: Timestamp,
    ) -> Result<Response> {
        let Some(root) = settings::root(&self.env) else {
            return routes::problem(ProblemCode::Unavailable);
        };
        let answered = crate::standing::moved(store, &root, old, request, now).await;
        // What could not be passed on is tried again. A time that is set stays, or steady visitors
        // would put it off for ever.
        if crate::standing::has_kept(store, old.noes_given_at)
            && self.state.storage().get_alarm().await?.is_none()
        {
            self.wake_in(TRY_AGAIN).await?;
        }
        answered
    }

    async fn shutting(
        &self,
        store: &Records,
        request: Request,
        now: Timestamp,
    ) -> Result<Response> {
        let Some(root) = settings::root(&self.env) else {
            return routes::problem(ProblemCode::Unavailable);
        };
        let is_no = crate::standing::might_keep_no(request.method().as_ref(), &request.path());
        if !is_no {
            return crate::standing::moving_response(&request);
        }
        let _running = crate::standing::guard(self);
        match crate::standing::keep_stopped_no(store, &root, request, now).await? {
            Some(response) => Ok(response),
            None => routes::problem(ProblemCode::NotFound),
        }
    }

    async fn serve(&self, store: &Records, with: &Loaded, request: Request) -> Result<Response> {
        let path = request.path();
        if path.starts_with(try_out::FOLDER) {
            let ask = with.ask(&Caller::JOB, WorkerClock.now(), "");
            let cards = self.made_up_cards.get();
            let is_post = request.method() == Method::Post;
            let answered = routes::of_try_out(store, cards, &ask, request).await;
            self.tell(store);
            if is_post
                && answered
                    .as_ref()
                    .is_ok_and(|answer| answer.status_code() < 300)
            {
                self.wake_for_next(store, with).await?;
            }
            return answered;
        }
        if let Some(secret) = path.strip_prefix(PULLED_AT) {
            return self.pull(store, with, (secret, &request.method()));
        }
        if let Some(token) = path.strip_prefix(STOP_AT_ONCE) {
            return self.stop_marketing(store, with, token);
        }
        if let Some(name) = path.strip_prefix(ANSWERS) {
            let ask = with.ask(&Caller::VISITOR, WorkerClock.now(), "");
            let heard = routes::answered(store, &ask, (name, request)).await;
            self.tell(store);
            return heard;
        }
        match path.strip_prefix(news::FOLDER) {
            Some(name) => self.hear(store, with, (name, request)).await,
            None => self.answer(store, with, request).await,
        }
    }

    /// Sends what waits, and answers whether that went quickly.
    async fn sends_some(&self, store: &Records, with: &Rc<Loaded>) -> bool {
        let went = effects::run_some(self.outside(store, with), SENT_BETWEEN_JOBS).await;
        went.unwrap_or_else(|fault| {
            crate::trouble::log("effects between jobs", &fault);
            false
        })
    }

    /// Does the jobs that are due. The emails that wait are sent after each, so that a code to sign in
    /// with waits for one job at most and not for all of them. If that takes long, the jobs go on
    /// without it, and the rest is sent after them.
    async fn jobs(&self, store: &Records, with: &Rc<Loaded>, ask: &Ask<'_>) -> Went {
        let is_quick = Cell::new(true);
        let breathe = async |since| {
            self.look_around();
            if is_quick.get() {
                is_quick.set(self.sends_some(store, with).await);
            }
            breath::take(since).await
        };
        jobs::run_due(store, ask, &JobName::short(), None, breathe).await
    }

    /// Keeps the copy for reports current, and has it count the books. A backup can take minutes, and
    /// filling the copy does not wait for it. Nor does anything else wait for the copy.
    async fn tend_reports(&self, store: &Records, with: &Loaded, still: &Cell<u8>) -> Went {
        loop {
            let tended = self.reports.tend(store).await;
            let ask = with.ask(&Caller::JOB, WorkerClock.now(), "");
            let books = [JobName::CheckBooks];
            let checked = jobs::run_due(store, &ask, &books, self.copy(), async |now| now).await;
            let went = tended.and_then(|next| Ok(checked?.min(next)));
            let is_alone = still.get() <= 1;
            if is_alone || went.is_err() || stopped(store) {
                still.set(still.get().saturating_sub(1));
                return went;
            }
            Delay::from(BETWEEN).await;
        }
    }

    /// Does the short jobs and sends what waits, and again until the longer work is over.
    async fn work(&self, store: &Records, with: &Rc<Loaded>, still: &Cell<u8>) -> (Went, Went) {
        let mut with = Rc::clone(with);
        loop {
            if stopped(store) {
                let at = after(WorkerClock.now(), SignedDuration::from_mins(1));
                return (Ok(at), Ok(at));
            }
            self.look_around();
            let is_last = still.get() == 0;
            // Jobs first, because what they wish for can then go out at once.
            let ask = with.ask(&Caller::JOB, WorkerClock.now(), "");
            let jobs = self.jobs(store, &with, &ask).await;
            let effects = effects::run_due(self.outside(store, &with)).await;
            self.tell(store);
            if is_last {
                return (jobs, effects);
            }
            for fault in [jobs.err(), effects.err()].into_iter().flatten() {
                crate::trouble::log("while longer work runs", &fault);
            }
            Delay::from(BETWEEN).await;
            // A variable may have changed meanwhile.
            if let Ok(newest) = self.in_use.now(store).await {
                with = newest;
            }
        }
    }

    /// Tells whoever listens that something changed, and the ledger too. A listener that is gone hears nothing, and
    /// reads again when it comes back.
    fn tell(&self, store: &Records) {
        self.send_changes();
        let news = match live::news(store, self.told.get()) {
            Ok(news) => news,
            Err(fault) => {
                crate::trouble::log("live updates", &fault);
                return;
            }
        };
        self.told.set(news.seq);
        for socket in self.state.get_websockets() {
            let tags = self.state.get_tags(&socket);
            if tags.iter().any(|tag| news.close.contains(tag)) {
                socket.close(Some(COME_AGAIN), Some("come in again")).ok();
            } else if tags.iter().any(|tag| news.tell.contains(tag)) {
                socket.send_with_str(news.seq.to_string()).ok();
            }
        }
    }

    /// Lets a page of ours listen. Its first message is where things stand, so a page that comes
    /// back knows whether it missed something.
    fn listen(&self, ask: &Ask<'_>, request: &Request, origin: &str) -> Result<Response> {
        let headers = request.headers();
        // A page of another site could open this with the reader's cookie.
        if headers.get("Origin")?.as_deref() != Some(origin) {
            return routes::problem(ProblemCode::NotAllowed);
        }
        let Some(topics) = live::topics(ask.actor, ask.session) else {
            return routes::problem(ProblemCode::NeedsSignIn);
        };
        if headers.get("Upgrade")?.as_deref() != Some("websocket") {
            return routes::problem(ProblemCode::UnreadableRequest);
        }
        let pair = WebSocketPair::new()?;
        let topics: Vec<_> = topics.iter().map(String::as_str).collect();
        self.state.accept_websocket_with_tags(&pair.server, &topics);
        pair.server.send_with_str(self.told.get().to_string())?;
        Response::from_websocket(pair.client)
    }

    /// An email program asks to stop the emails it showed. The link says for whom.
    fn stop_marketing(&self, store: &Records, with: &Loaded, token: &str) -> Result<Response> {
        let ask = with.ask(&Caller::VISITOR, WorkerClock.now(), "");
        let response = routes::stop_marketing(store, &ask, token);
        self.tell(store);
        response
    }

    /// Another service turns a flag on or off. It is known by the secret in the address.
    fn pull(
        &self,
        store: &Records,
        with: &Loaded,
        (secret, method): (&str, &Method),
    ) -> Result<Response> {
        // Some services open an address to look at it, and that must change nothing.
        if *method != Method::Post {
            return routes::problem(ProblemCode::NotFound);
        }
        let ask = with.ask(&Caller::TRIGGER, WorkerClock.now(), "");
        let response = routes::pull(store, &ask, secret);
        self.tell(store);
        response
    }

    /// Another service has news. It is known by its signature, so nobody signs in.
    async fn hear(
        &self,
        store: &Records,
        with: &Loaded,
        news: (&str, Request),
    ) -> Result<Response> {
        if let Some(name) = news.0.strip_prefix(answers::ADDRESS) {
            let ask = with.ask(&Caller::VISITOR, WorkerClock.now(), "");
            return routes::old_answers(store, &ask, (name, news.1)).await;
        }
        if let Some(name) = news.0.strip_prefix(heard::OLD) {
            let ask = with.ask(&Caller::VISITOR, WorkerClock.now(), "");
            let heard = routes::old_news(store, &self.old_systems, &ask, (name, news.1)).await;
            if heard.as_ref().is_ok_and(|heard| heard.status_code() < 300) {
                self.wake_for_next(store, with).await?;
            }
            return heard;
        }
        if returned::is_of_mail(news.0) {
            let ask = with.ask(&Caller::MAIL, WorkerClock.now(), "");
            let heard = routes::mail_news((store, &self.env), &ask, news).await;
            self.tell(store);
            return heard;
        }
        let ask = with.ask(&Caller::VISITOR, WorkerClock.now(), "");
        let heard = routes::news(store, &self.accounts, &ask, news).await;
        // Anyone can send something here. Only what was signed gives us work.
        if heard.as_ref().is_ok_and(|heard| heard.status_code() < 300) {
            self.wake_for_next(store, with).await?;
        }
        heard
    }

    /// Comes back when a job or an effect is due, whichever is first.
    pub(crate) async fn wake_for_next(&self, store: &Records, with: &Loaded) -> Result<Response> {
        let next = effects::due(self.outside(store, with));
        let own = jobs::next(store, &JobName::ALL, WorkerClock.now());
        self.wake_at(next.and_then(|next| Ok(own?.min(next)))).await
    }

    /// After a request that may have changed something.
    async fn changed(&self, store: &Records, with: &Loaded, path: &str) -> Result<()> {
        if path.starts_with(variables::FOLDER) && path != variables::FOR_TEST {
            self.in_use.changed();
        }
        self.tell(store);
        self.wake_for_next(store, with).await.map(|_| ())
    }

    async fn answer(&self, store: &Records, with: &Loaded, request: Request) -> Result<Response> {
        let origin = request.url()?.origin().ascii_serialization();
        let now = WorkerClock.now();
        if let Some(by) = routes::by_form(&request.path()) {
            // The program, or the server of a website, shows what it holds. Nobody is signed in.
            let ask = with.ask(&Caller::VISITOR, now, &origin);
            return routes::with_form(by, store, &ask, request).await;
        }
        let who = match who_asks(store, &request, (now, &origin), &with.secrets)? {
            Ok(who) => who,
            Err(code) => return public::refused(&request, routes::problem(code)?),
        };
        let ask = with.ask(&who, now, &origin);
        if connection::matters(&request)
            && let Err(code) = older_browsers::check(store, &ask)
        {
            return connection::refuse(&request, code);
        }
        let readers = public::readers_of(&request)?;
        if request.method() == Method::Options {
            return public::may_call(readers, &ask);
        }
        if request.path() == "/api/v1/live-updates" {
            return self.listen(&ask, &request, &origin);
        }
        let changes = request.method() == Method::Post;
        let path = request.path();
        let is_public = request.path().starts_with(crate::PUBLIC);
        let response = if request.path() == "/mcp" {
            routes::agent(store, (&ask, self.copy()), request).await
        } else if files::is_about_bytes(&request.path()) {
            files::answer(store, &self.files, &ask, request).await
        } else {
            let services = Services {
                sign_in: &self.outside_sign_in,
                programs: &self.programs,
                accounts: &self.accounts,
                apps: &self.apps,
                old_systems: &self.old_systems,
                texting: &self.texting,
                videos: &self.videos,
                rooms: &self.rooms,
                robots: self.robots.as_ref(),
            };
            routes::act(store, services, (&ask, self.copy()), request).await
        };
        if changes {
            self.changed(store, with, &path).await?;
        }
        let response = response?;
        // The public ones say for themselves that anyone may read them.
        if !is_public {
            public::let_read(response.headers(), readers, &ask)?;
        }
        Ok(response)
    }

    /// Whoever asks the copy for reports, where there is one.
    fn copy(&self) -> Option<&dyn AsksCopy> {
        self.reports.is_there().then_some(self)
    }

    fn outside<'a>(&'a self, store: &'a Records, with: &'a Loaded) -> Outside<'a> {
        Outside {
            store,
            clock: &WorkerClock,
            pause: &WorkerPause,
            secrets: &with.secrets,
            ids: &IDS,
            messages: &with.messages,
            files: &*self.files,
            accounts: &self.accounts,
            apps: &self.apps,
            texting: &self.texting,
            videos: &self.videos,
            rooms: &self.rooms,
            entropy: &WorkerEntropy,
            websites: &self.websites,
            old_sides: &self.old_sides,
            copy: self.copy(),
        }
    }

    pub(crate) fn database(&self) -> Db {
        Db::of(&self.state)
    }

    pub(crate) fn archive(&self) -> &BucketArchive {
        &self.archive
    }

    /// Puts a backup in the place of what is here, also of a database that was refused.
    pub(crate) async fn restore(
        &self,
        (root, id, origin): (&RootKey, &Id<Backup>, String),
        needs_fresh: bool,
        other_side_is_gone: bool,
    ) -> std::result::Result<RestoreAnswer, RestoreFault> {
        let turn = self.clearing.lock().await;
        let inside = self.restoring.enter();
        drop(turn);
        let Some(_inside) = inside else {
            let why = RestoreRefusal::Running;
            return Ok(RestoreAnswer::Refused { why });
        };
        let store = SqlStore(Db::of(&self.state));
        let moment = openmind_app::moving::old::restore_moment(&store).map_err(RestoreFault::Db)?;
        let other_answers = match &moment.place {
            openmind_app::moving::old::RestorePlace::OtherSide { own, other }
                if other_side_is_gone =>
            {
                crate::standing::other_answers(self, root, own, other).await
            }
            openmind_app::moving::old::RestorePlace::Allowed
            | openmind_app::moving::old::RestorePlace::Moving
            | openmind_app::moving::old::RestorePlace::OtherSide { .. } => false,
        };
        let after_move = match openmind_app::restore::other_side_gone(
            &moment.place,
            other_side_is_gone,
            other_answers,
            moment.stood,
        ) {
            Ok(after) => after,
            Err(why) => {
                return Ok(RestoreAnswer::Refused { why });
            }
        };
        let tools = Tools {
            store: &store,
            copier: &store,
            archive: &self.archive,
            trial: &self.trial,
            breath: &Pause,
        };
        let answer = restore(
            (tools, &store),
            (root, &WorkerClock),
            id,
            Restoring {
                needs_fresh,
                after_move,
                origin,
            },
        )
        .await?;
        if matches!(answer, RestoreAnswer::Restored { .. }) {
            self.start_anew().await;
        }
        Ok(answer)
    }

    /// Everything here still knows the data from before. So this object ends once its answer is on
    /// its way, and the next request finds a new one.
    async fn start_anew(&self) {
        // Ending it too early could lose what is not yet stored for good.
        if let Err(fault) = self.state.storage().sync().await {
            crate::trouble::log_platform("after a restore", &fault);
        }
        if let Err(fault) = self.wake_soon().await {
            crate::trouble::log_platform("after a restore", &fault);
        }
        if let Err(fault) = end_after(self.state.as_raw(), TO_ANSWER_MS) {
            crate::trouble::log_platform("after a restore", &format!("{fault:?}"));
        }
    }

    pub(crate) async fn wake_soon(&self) -> Result<()> {
        self.wake_in(BETWEEN).await.map(drop)
    }

    /// Closes all live connections, so that pages come in again.
    pub(crate) fn close_sockets(&self) {
        for socket in self.state.get_websockets() {
            socket.close(Some(COME_AGAIN), Some("come in again")).ok();
        }
    }

    /// The alarm of a stopping instance comes back for a backup or for the hour.
    pub(crate) async fn wake_for_stop(&self, store: &Records, until: Timestamp) -> Result<()> {
        let now = WorkerClock.now();
        let next = jobs::next(store, &JobName::BACKUPS, now);
        self.wake_at(next.map(|at| at.min(until))).await.map(drop)
    }

    pub(crate) async fn wake_at(
        &self,
        next: std::result::Result<Timestamp, DbFault>,
    ) -> Result<Response> {
        // A stop that came meanwhile still ends after its hour, whatever else was to be done.
        let until = self.store().ok().and_then(stop_ends);
        let next = next.map(|next| until.map_or(next, |until| next.min(until)));
        let own = self.wakes_by(WorkerClock.now());
        let next = next.map(|next| own.map_or(next, |own| next.min(own)));
        let wait = next.map(|next| next.duration_since(WorkerClock.now()));
        // A time that is already here makes a negative wait, so it is now.
        let wait = wait.map(|wait| Duration::try_from(wait).unwrap_or_default());
        self.wake_in(wait.unwrap_or(TRY_AGAIN)).await
    }

    /// When it has to say that it is there, whatever else there is to do.
    fn wakes_by(&self, now: Timestamp) -> Option<Timestamp> {
        let beat = self.telemetry.as_ref().map(|_| next_beat(now));
        beat.into_iter().chain(self.ledger.next(now)).min()
    }

    /// Nothing is to be done until someone asks. Whoever watches still hears that it is there.
    pub(crate) async fn rest(&self) -> Result<Response> {
        match self.wakes_by(WorkerClock.now()) {
            Some(next) => self.wake_at(Ok(next)).await,
            None => Response::empty(),
        }
    }

    pub(crate) async fn wake_in(&self, wait: Duration) -> Result<Response> {
        self.state.storage().set_alarm(wait).await?;
        Response::empty()
    }
}

/// Everyone was signed out by the restore, so codes go out while it is cleared away. Once that takes
/// long, the clearing goes on without it.
struct SendsMail<'a> {
    studio: &'a CompanyStore,
    store: &'a Records,
    is_quick: Cell<bool>,
}

#[async_trait(?Send)]
impl Breath for SendsMail<'_> {
    async fn take(&self) {
        if self.is_quick.get()
            && let Ok(with) = self.studio.in_use.now(self.store).await
        {
            self.is_quick
                .set(self.studio.sends_some(self.store, &with).await);
        }
        Pause.take().await;
    }
}

/// Whether the studio is stopping or has moved, for long work to leave off.
fn stopped(store: &Records) -> bool {
    match openmind_app::moving::old::is_shut_store(store) {
        Ok(stopped) => stopped,
        Err(fault) => {
            crate::trouble::log("moving", &fault);
            false
        }
    }
}

/// When the stop of a move ends by itself, if there is one now.
fn stop_ends(store: &Records) -> Option<Timestamp> {
    openmind_app::moving::old::stop_ends(store).unwrap_or_else(|fault| {
        crate::trouble::log("moving", &fault);
        // Soon, because nobody knows better.
        Some(after(WorkerClock.now(), SignedDuration::from_mins(1)))
    })
}

/// The timer calls `abort` itself, with none of our code in between: it stops whatever runs where it
/// stands, and all that this code still has to do for others would stand with it.
fn end_after(state: &JsValue, wait_ms: u32) -> std::result::Result<(), JsValue> {
    let abort: Function = Reflect::get(state, &"abort".into())?.dyn_into()?;
    let global = js_sys::global();
    let timer: Function = Reflect::get(&global, &"setTimeout".into())?.dyn_into()?;
    timer.call2(&global, &abort.bind0(state).into(), &wait_ms.into())?;
    Ok(())
}

/// Takes many short steps of an import, and lets others in between them. After a while it starts
/// anew, so that what it knows of the settings is never old.
async fn import(kept: (&dyn Store, &dyn Files), systems: &dyn OldSystems, with: &Loaded) -> Went {
    let until = after(WorkerClock.now(), IMPORTS_FOR);
    loop {
        let now = WorkerClock.now();
        let shut = match openmind_app::moving::old::is_shut_store(kept.0) {
            Ok(shut) => shut,
            Err(fault) => {
                crate::trouble::log("moving", &fault);
                false
            }
        };
        if shut {
            return Ok(after(now, SignedDuration::from_mins(1)));
        }
        let next = imports::run_due(kept, systems, &with.ask(&Caller::JOB, now, "")).await?;
        if next > now || now > until {
            return Ok(next);
        }
        breath::take(now).await;
    }
}

/// Who sent this, and from which page.
fn who_asks(
    store: &Records,
    request: &Request,
    (now, origin): (Timestamp, &str),
    secrets: &Secrets,
) -> Result<std::result::Result<Caller, ProblemCode>> {
    // What anyone may see needs no key, and a wrong one does no harm there.
    let key = caller::site_key(request)?;
    let key = key.filter(|_| !request.path().starts_with(crate::PUBLIC));
    if let Some(key) = &key {
        let page = request.headers().get("Origin")?;
        let asked = (key.as_str(), page.as_deref());
        match serves(store, asked, &secrets.root, now) {
            Ok(true) => {}
            Ok(false) => return Ok(Err(ProblemCode::SiteKeyOver)),
            Err(fault) => {
                crate::trouble::log("site key", &fault);
                return Ok(Err(ProblemCode::Unavailable));
            }
        }
    }
    let from = caller::page(request)?;
    let who = match &from {
        // A program says for itself who it is, wherever it runs.
        Some(page) if request.path() != "/mcp" => {
            let from = on_site::FromPage {
                origin: &page.origin,
                token: page.token.as_deref(),
                // A wrong one was refused above.
                is_server: key.is_some(),
                cookies: &page.cookies,
            };
            caller_from(store, from, &secrets.root, now)
        }
        Some(_) | None => match read(request)? {
            Brought::FromElsewhere => return Ok(Err(ProblemCode::NotAllowed)),
            Brought::Nothing => caller(store, None, (now, origin)),
            Brought::Token(token) => caller(store, Some(&token), (now, origin)),
        },
    };
    let at_box = caller::at_box(request, &secrets.root, now)?;
    let who = match who {
        Ok(who) => who,
        Err(fault) => {
            crate::trouble::log("sign-in", &fault);
            return Ok(Err(ProblemCode::Unavailable));
        }
    };
    let connection = connection::of(request, &who.actor, (&secrets.root, now))?;
    // A website's own server names the visitor it asks for, or all of them would count as one.
    let network = match caller::visitor(request)?.filter(|_| key.is_some()) {
        Some(visitor) => visitor.to_string(),
        None => caller::network(request, Some(&secrets.root), now)?,
    };
    let desk = match from {
        Some(_) => None,
        None => caller::desk(request)?,
    };
    Ok(Ok(Caller {
        desk,
        at_box,
        connection,
        network: Some(network),
        ..who
    }))
}

/// When the next part of an alarm is due. Each fault is told, and any of them has the alarm come
/// again soon.
fn soonest(parts: impl IntoIterator<Item = (&'static str, Went)>) -> Went {
    let mut soonest = Ok(Timestamp::MAX);
    for (part, went) in parts {
        if let Err(fault) = &went {
            crate::trouble::log(part, fault);
        }
        soonest = soonest.and_then(|soonest| Ok(went?.min(soonest)));
    }
    soonest
}
