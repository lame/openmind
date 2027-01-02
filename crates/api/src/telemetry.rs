//! What the operator's own monitoring hears of this installation, if it has any. Nobody ever waits
//! for it, and if it does not answer, what it should have heard is dropped.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use openmind_adapters::telemetry::{BadAddress, Receiver, ReceiverAddress, Signal};
use openmind_app::actions::{Kind as ActionKind, find};
use openmind_app::checkout::{box_page, news};
use openmind_app::flags::triggers::PULLED_AT;
use openmind_app::forms::scans;
use openmind_app::imports::files;
use openmind_app::marketing::links::FOLDER as SHORT_LINKS;
use openmind_app::marketing::sending::STOP_AT_ONCE;
use openmind_app::marketing::{clips, email_pictures, feeds, media, small};
use openmind_app::photos;
use openmind_app::sign_in::openid::server;
use openmind_app::watch::{Looked, gauges};
use openmind_core::sign_in::after;
use openmind_core::telemetry::{About, Gauge, Kind, Seen, Sender, Work, logs, metrics, traces};
use openmind_platform::ambient::{WorkerClock, WorkerEntropy};
use openmind_platform::recording::{self, recorded};
use openmind_ports::ambient::{Clock as _, Entropy as _};
use worker::{Delay, Env, Headers, Method, Request, Response, Result};

use crate::settings::{is_try_out, outside, said};

/// From the company's object to the Worker in front of it, and never further.
const WORK: &str = "X-Openmind-Work";
/// What happens in this time goes out together.
const GATHER: Duration = Duration::from_secs(1);
/// So many go out at once, without waiting for more.
const MANY: usize = 100;
/// A request that was to send may have been cut off. After this time another one does it.
const GIVE_UP: SignedDuration = SignedDuration::from_secs(10);
/// Between two looks at how the installation does. The alerts count on it.
const BEAT: SignedDuration = SignedDuration::from_mins(5);

thread_local! {
    static WAITING: RefCell<Vec<Seen>> = const { RefCell::new(Vec::new()) };
    /// Since when a request waits to send them.
    static SENDS_SINCE: Cell<Option<Timestamp>> = const { Cell::new(None) };
}

#[derive(Clone, Debug)]
pub(crate) struct Telemetry {
    receiver: Rc<Receiver>,
    sender: Rc<Sender>,
}

impl Telemetry {
    /// `None` without an address to send to, and in a try-out, which sends nothing anywhere.
    pub(crate) fn of(env: &Env) -> Option<Self> {
        let endpoint = said(env, "OTEL_EXPORTER_OTLP_ENDPOINT")?;
        if is_try_out(env) {
            return None;
        }
        let headers = said(env, "OTEL_EXPORTER_OTLP_HEADERS");
        let address = match ReceiverAddress::read(&endpoint, headers.as_deref()) {
            Ok(address) => address,
            Err(bad) => {
                let name = match bad {
                    BadAddress::Endpoint => "OTEL_EXPORTER_OTLP_ENDPOINT",
                    BadAddress::Headers => "OTEL_EXPORTER_OTLP_HEADERS",
                };
                worker::console_error!("{name} can't be right, so nothing is measured");
                return None;
            }
        };
        Some(Self {
            receiver: Rc::new(Receiver::new(outside(env), address)),
            sender: Rc::new(Sender {
                name: said(env, "OTEL_SERVICE_NAME").unwrap_or_else(|| "openmind".to_owned()),
                release: said(env, "RELEASE").unwrap_or_else(|| "unknown".to_owned()),
                is_test: said(env, "TEST_OF").is_some(),
            }),
        })
    }

    async fn send(&self, signal: Signal, body: String) {
        // The client has written down a fault already. There is nobody else to tell.
        drop(self.receiver.send(signal, body).await);
    }

    /// Sends this soon, together with what comes next.
    pub(crate) async fn keep(self, seen: Seen) {
        let many = WAITING.with_borrow_mut(|waiting| {
            waiting.push(seen);
            waiting.len() >= MANY
        });
        if !many {
            let now = WorkerClock.now();
            let is_sent = |since| now < after(since, GIVE_UP);
            if SENDS_SINCE.get().is_some_and(is_sent) {
                return;
            }
            SENDS_SINCE.set(Some(now));
            Delay::from(GATHER).await;
            SENDS_SINCE.set(None);
        }
        let seen = WAITING.take();
        if seen.is_empty() {
            return;
        }
        self.send(Signal::Traces, traces(&self.sender, &seen)).await;
        if let Some(body) = logs(&self.sender, &seen) {
            self.send(Signal::Logs, body).await;
        }
    }

    pub(crate) async fn count(self, gauges: Vec<Gauge>, at: Timestamp) {
        let body = metrics(&self.sender, &gauges, at);
        self.send(Signal::Metrics, body).await;
    }
}

/// What is known of a request before its answer.
#[derive(Debug)]
pub(crate) struct Asked {
    method: Method,
    path: String,
    at: Timestamp,
}

impl Asked {
    pub(crate) fn of(request: &Request) -> Self {
        Self {
            method: request.method(),
            path: request.path(),
            at: WorkerClock.now(),
        }
    }

    pub(crate) fn seen(self, status: u16, work: Work, ended_at: Timestamp) -> Seen {
        let kind = Kind::Request {
            method: method(&self.method),
            route: route(&self.method, &self.path),
            status,
        };
        seen(kind, (self.at, ended_at), work)
    }
}

pub(crate) fn seen(kind: Kind, (began_at, ended_at): (Timestamp, Timestamp), work: Work) -> Seen {
    let mut chance = [0; 16];
    WorkerEntropy.fill(&mut chance);
    Seen {
        chance,
        kind,
        began_at,
        ended_at,
        work,
    }
}

fn method(method: &Method) -> &'static str {
    let mut known = ["GET", "POST", "OPTIONS", "HEAD"].into_iter();
    let name = known.find(|name| *name == method.as_ref());
    name.unwrap_or("_OTHER")
}

/// The address as it stands in our code. What was asked for can hold a secret or anything that
/// somebody typed, so it never goes out: what we do not know is `other`.
fn route(method: &Method, path: &str) -> &'static str {
    const WHOLE: [&str; 21] = [
        "/api/health",
        "/api/v1/live-updates",
        "/api/v1/auth/outside/return",
        "/mcp",
        "/oauth/token",
        "/oauth/revoke",
        box_page::PAGE,
        server::TOKEN,
        server::REVOKE,
        server::USER_INFO,
        "/oidc/keys",
        media::ADDRESS,
        small::ADDRESS,
        photos::ADDRESS,
        photos::MY_ADDRESS,
        scans::ADDRESS,
        scans::MY_ADDRESS,
        feeds::PICTURE_ADDRESS,
        clips::PART_ADDRESS,
        clips::FINISH_ADDRESS,
        files::PART_ADDRESS,
    ];
    const FOLDERS: [&str; 10] = [
        email_pictures::ADDRESS,
        openmind_app::try_out::FOLDER,
        openmind_app::texts::accounts::ANSWERS,
        crate::upkeep::FOLDER,
        crate::moving::FOLDER,
        SHORT_LINKS,
        PULLED_AT,
        STOP_AT_ONCE,
        news::FOLDER,
        "/.well-known/",
    ];
    let action = match method.as_ref() {
        "GET" => find(ActionKind::Query, path),
        "POST" => find(ActionKind::Command, path),
        _ => None,
    };
    let whole = WHOLE.into_iter().find(|whole| *whole == path);
    let folder = || FOLDERS.into_iter().find(|folder| path.starts_with(folder));
    action
        .map(|action| action.facts.path)
        .or(whole)
        .or_else(folder)
        .unwrap_or("other")
}

/// Answers, and hands on to the Worker what that took.
pub(crate) async fn handing_over(
    answer: impl Future<Output = Result<Response>>,
) -> Result<Response> {
    let (response, work) = recorded(answer).await;
    let response = response?;
    // That of a WebSocket can't be built anew.
    if response.status_code() == 101 {
        return Ok(response);
    }
    let headers = Headers::from_iter(response.headers());
    let is_said = serde_json::to_string(&work).is_ok_and(|work| headers.set(WORK, &work).is_ok());
    Ok(if is_said {
        response.with_headers(headers)
    } else {
        response
    })
}

/// Takes what the company's object handed over out of its answer.
pub(crate) fn taken_over(answered: Result<Response>) -> Result<Response> {
    let response = match answered {
        Ok(response) => response,
        Err(error) => {
            crate::trouble::log_platform("the company's object did not answer", &error);
            return Err(error);
        }
    };
    let Some(work) = response.headers().get(WORK)? else {
        return Ok(response);
    };
    // Also if this Worker does not listen: an older one may still hand something over.
    if let Ok(work) = serde_json::from_str(&work) {
        recording::note(|own| own.add(work));
    }
    let headers = Headers::from_iter(response.headers());
    headers.delete(WORK)?;
    Ok(response.with_headers(headers))
}

/// Answers a request, and sends what became of it once the answer is on its way.
pub(crate) async fn watched(
    (telemetry, ctx): (Telemetry, &worker::Context),
    asked: Asked,
    answer: impl Future<Output = Result<Response>>,
) -> Result<Response> {
    let (answered, mut work) = recorded(answer).await;
    let now = WorkerClock.now();
    let status = answered.as_ref().map_or(500, Response::status_code);
    if answered.is_err() && work.faults.is_empty() {
        work.failed("the Worker", About::default(), now);
    }
    ctx.wait_until(async move { telemetry.keep(asked.seen(status, work, now)).await });
    answered
}

/// When the next look is due, the same for every copy of the object.
pub(crate) fn next_beat(now: Timestamp) -> Timestamp {
    let beat = BEAT.as_secs();
    let next = slot(now).saturating_add(1).saturating_mul(beat);
    Timestamp::from_second(next).unwrap_or(Timestamp::MAX)
}

/// Which look this is, counted from 1970.
pub(crate) fn slot(now: Timestamp) -> i64 {
    now.as_second().div_euclid(BEAT.as_secs())
}

/// What a look found, in numbers. Before the set-up, and while it moves, there is only the first.
pub(crate) fn numbers(is_read: bool, looked: Option<&Looked>, now: Timestamp) -> Vec<Gauge> {
    let ready = Gauge::new("openmind.database.ready", "", u8::from(is_read));
    let rest = looked.map(|looked| gauges(looked, now));
    std::iter::once(ready)
        .chain(rest.into_iter().flatten())
        .collect()
}
