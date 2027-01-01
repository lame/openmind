//! The copy that reports are counted in: an object of a class of its own, so that it has a thread and
//! a database of its own (`docs/design/32-slow-work.md`). It is told what to hold and answers
//! questions. It keeps nothing of its settings, so it can reach nobody.

use std::cell::Cell;
use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::{Either, select};
use jiff::Timestamp;
use openmind_app::apart::{Behind, Heard, Tender, no_copy, run_due};
use openmind_app::pieces::{AT_ONCE, Pieces};
use openmind_app::reports::questions::answer;
use openmind_core::backup::Stock;
use openmind_core::ledger::Place;
use openmind_platform::ambient::WorkerClock;
use openmind_ports::ambient::Clock as _;
use openmind_ports::apart::{Batch, Question, Range, ReportsCopy as Port, Said, Stands, Told};
use openmind_ports::database::DbFault;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::apart::{CopyStore, Source, Wanted};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use worker::Delay;
use worker::{
    DurableObject, Env, Method, ObjectNamespace, Request, RequestInit, Response, Result, State,
    durable_object, wasm_bindgen,
};

use crate::breath;
use crate::pause::Pause;
use crate::records::{Db, Records};
use crate::settings;

/// Nothing outside reaches this object. The address is only a form.
const ADDRESS: &str = "https://reports.internal/";
const NAME: &str = "reports";
/// It counts for so long at most, or the live database does it. A company of 20 studios needs a minute.
const COUNTS_FOR: Duration = Duration::from_secs(120);
const ANSWERS_IN: Duration = Duration::from_secs(10);

/// What the live database may ask of it.
#[derive(Serialize, Deserialize)]
enum Order {
    Stands,
    Begin(Place, Timestamp),
    Take(Box<Batch>),
    Ask(Place, Question),
    Count(Place, Range),
}

#[durable_object]
pub struct ReportsCopy {
    state: State,
    /// Questions that are being counted. Meanwhile nothing new is taken, so that an answer is about one
    /// moment.
    asking: Cell<u32>,
}

impl fmt::Debug for ReportsCopy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReportsCopy").finish_non_exhaustive()
    }
}

impl DurableObject for ReportsCopy {
    fn new(state: State, _env: Env) -> Self {
        Self {
            state,
            asking: Cell::new(0),
        }
    }

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        let order: Order = request.json().await?;
        if matches!(order, Order::Begin(..)) {
            self.state.storage().delete_all().await?;
        }
        match self.obey(order).await {
            Ok(answer) => Response::ok(answer),
            Err(fault) => {
                crate::trouble::log("the copy for reports", &fault);
                Response::error("it cannot do that", 500)
            }
        }
    }
}

/// One more question is being counted for as long as this is there.
struct Asking<'a>(&'a Cell<u32>);

impl<'a> Asking<'a> {
    fn begin(asking: &'a Cell<u32>) -> Self {
        asking.set(asking.get().saturating_add(1));
        Self(asking)
    }
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

fn json(answer: &impl Serialize) -> std::result::Result<String, DbFault> {
    serde_json::to_string(answer).map_err(|_| DbFault::TooLarge)
}

impl ReportsCopy {
    fn copy(&self) -> CopyStore<Db> {
        CopyStore(Db::of(&self.state))
    }

    async fn obey(&self, order: Order) -> std::result::Result<String, DbFault> {
        let copy = self.copy();
        match order {
            Order::Stands => json(&copy.stands()?),
            Order::Begin(place, at) => json(&copy.begin(&place, at)?),
            Order::Take(_) if self.asking.get() > 0 => json(&copy.stands()?),
            Order::Take(batch) => json(&copy.take(&batch)?),
            Order::Ask(place, question) => json(&self.ask(&place, &question).await?),
            Order::Count(place, range) => {
                let counted = is_at(&copy, &place)?.then(|| copy.count(&range));
                json(&counted.transpose()?)
            }
        }
    }

    async fn ask(&self, place: &Place, question: &Question) -> std::result::Result<Told, DbFault> {
        let _asking = Asking::begin(&self.asking);
        let copy = self.copy();
        // Nobody books here, but it is not proven that this object has a thread of its own. Four times as
        // much at once took half as long, and on a shared thread everybody waited up to a second.
        let pieces = Pieces::of(AT_ONCE);
        loop {
            let since = WorkerClock.now();
            // It may have been filled anew between two pieces.
            if !is_at(&copy, place)? {
                return Ok(Told::NotNow);
            }
            let mut told = Err(DbFault::Unavailable);
            copy.look(&mut |numbers| {
                told = answer(question, numbers, &pieces);
                Ok(())
            })?;
            if !pieces.go_on() {
                return told.map(Told::Answer);
            }
            breath::take(since).await;
        }
    }
}

/// Whether it is full, and holds all until there and nothing later.
fn is_at(copy: &CopyStore<Db>, place: &Place) -> std::result::Result<bool, DbFault> {
    let stands = copy.stands()?;
    Ok(stands.is_some_and(|stands| stands.filling.is_none() && stands.place == *place))
}

/// The way there, for the company's own object, and what it remembers of it.
pub struct Reports {
    room: Option<Room>,
    wanted: Wanted,
    heard: Heard,
}

impl fmt::Debug for Reports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Reports(..)")
    }
}

impl Reports {
    pub fn of(env: &Env) -> Self {
        Self {
            room: Room::of(env),
            wanted: Wanted::default(),
            heard: Heard::default(),
        }
    }

    /// Whoever has an older file of settings has none, and reads reports from the live database.
    pub fn is_there(&self) -> bool {
        self.room.is_some()
    }

    pub async fn ask(&self, records: &Records, question: &Question) -> Option<Said> {
        let original = self.original(records);
        let asked = self.tender(&original)?.ask(question).await;
        asked.unwrap_or_else(|behind: Behind| {
            crate::trouble::log("asking the copy for reports", &behind);
            None
        })
    }

    /// Fills it and keeps it current, if it is time. Answers when to come back.
    pub async fn tend(&self, records: &Records) -> std::result::Result<Timestamp, DbFault> {
        let original = self.original(records);
        match self.tender(&original) {
            Some(tender) => run_due(tender, records).await,
            None => no_copy(&original, records, &WorkerClock),
        }
    }

    fn original<'a>(&'a self, records: &'a Records) -> Source<'a, Db> {
        Source {
            database: &records.0,
            wanted: &self.wanted,
        }
    }

    fn tender<'a>(&'a self, original: &'a Source<'a, Db>) -> Option<Tender<'a>> {
        Some(Tender {
            original,
            copy: self.room.as_ref()?,
            heard: &self.heard,
            clock: &WorkerClock,
            breath: &Pause,
        })
    }
}

struct Room {
    objects: ObjectNamespace,
    /// The same region as the company's own object. Nobody can move the copy later either.
    near: Option<&'static str>,
}

impl Room {
    fn of(env: &Env) -> Option<Self> {
        Some(Self {
            objects: env.durable_object("REPORTS_COPY").ok()?,
            near: settings::near(env).ok().flatten(),
        })
    }

    async fn send(&self, order: &Order) -> Result<std::result::Result<String, u16>> {
        let body = serde_json::to_string(order)?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        let request = Request::new_with_init(ADDRESS, &init)?;
        let room = match self.near {
            Some(place) => self.objects.get_by_name_with_location_hint(NAME, place)?,
            None => self.objects.get_by_name(NAME)?,
        };
        let mut answer = room.fetch_with_request(request).await?;
        match answer.status_code() {
            200 => answer.text().await.map(Ok),
            status => Ok(Err(status)),
        }
    }

    async fn order<T: DeserializeOwned>(
        &self,
        step: &'static str,
        order: Order,
    ) -> std::result::Result<T, ServiceFault> {
        let fault = |kind, status| ServiceFault {
            service: Service::ReportsCopy,
            step: Step(step),
            kind,
            status,
            code: None,
            retry_after: None,
        };
        // Whoever asks holds up others, so nobody waits for it longer than this.
        let longest = if matches!(order, Order::Ask(..)) {
            COUNTS_FOR
        } else {
            ANSWERS_IN
        };
        let sending = Box::pin(self.send(&order));
        let Either::Left((sent, _)) = select(sending, Delay::from(longest)).await else {
            return Err(fault(FaultKind::Down, None));
        };
        match sent {
            Ok(Ok(answer)) => {
                let answer = serde_json::from_str(&answer);
                answer.map_err(|_| fault(FaultKind::ChangedFormat, None))
            }
            Ok(Err(status)) => Err(fault(FaultKind::Down, Some(status))),
            Err(error) => {
                crate::trouble::log_platform("the copy for reports", &error);
                Err(fault(FaultKind::Down, None))
            }
        }
    }
}

#[async_trait(?Send)]
impl Port for Room {
    async fn stands(&self) -> std::result::Result<Option<Stands>, ServiceFault> {
        self.order("reports_copy.stands", Order::Stands).await
    }

    async fn begin(
        &self,
        place: &Place,
        at: Timestamp,
    ) -> std::result::Result<Stands, ServiceFault> {
        let order = Order::Begin(place.clone(), at);
        self.order("reports_copy.begin", order).await
    }

    async fn take(&self, batch: &Batch) -> std::result::Result<Option<Stands>, ServiceFault> {
        let order = Order::Take(Box::new(batch.clone()));
        self.order("reports_copy.take", order).await
    }

    async fn ask(
        &self,
        place: &Place,
        question: &Question,
    ) -> std::result::Result<Told, ServiceFault> {
        let order = Order::Ask(place.clone(), question.clone());
        self.order("reports_copy.ask", order).await
    }

    async fn count(
        &self,
        place: &Place,
        range: &Range,
    ) -> std::result::Result<Option<Stock>, ServiceFault> {
        let order = Order::Count(place.clone(), range.clone());
        self.order("reports_copy.count", order).await
    }
}
