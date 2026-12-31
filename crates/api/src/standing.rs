//! Standing still while a studio moves, or passing its requests on after it moved.

use std::collections::BTreeMap;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use openmind_app::backups::{Tools, run_due};
use openmind_app::marketing::sending::STOP_AT_ONCE;
use openmind_app::moving::noes;
use openmind_app::moving::old;
pub use openmind_app::moving::old::Standing;
use openmind_app::sign_in::Caller;
use openmind_app::texts::accounts::ANSWERS;
use openmind_contract::moving::OldOrNew;
use openmind_contract::problem::{Param, Problem, ProblemCode};
use openmind_core::keys::RootKey;
use openmind_core::moving::{PassedOn, Question, check_other};
use openmind_core::secret::Secret;
use openmind_platform::ambient::{IDS, WorkerEntropy};
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::{Entropy as _, IdSource as _};
use openmind_ports::moving::OldInstances;
use openmind_ports::repos::{Ending, Store};
use openmind_store::repos::SqlStore;
use worker::{Delay, Method, Request, Response, Result};

use crate::caller::{self, PASSED_ON};
use crate::company_store::{CompanyStore, TRY_AGAIN};
use crate::forward::{self, ForwardError};
use crate::routes;
use crate::settings;

/// How long a stopped studio asks visitors to wait.
const RETRY_AFTER: &str = "60";
const OTHER_TRIES: u32 = 3;
const OTHER_GAP: Duration = Duration::from_secs(20);

/// Counts what this object has begun and not finished.
pub struct Running<'a>(&'a std::cell::Cell<u32>);

impl<'a> Running<'a> {
    pub fn new(count: &'a std::cell::Cell<u32>) -> Self {
        count.set(count.get().saturating_add(1));
        Self(count)
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

pub fn guard(company: &CompanyStore) -> Running<'_> {
    Running::new(&company.running)
}

fn problem(code: ProblemCode, params: BTreeMap<String, Param>) -> Result<Response> {
    let status = code.status();
    let problem = Problem {
        code,
        status,
        params,
        fields: Vec::new(),
        reference: IDS.next("ref"),
    };
    routes::json(status, serde_json::to_string(&problem)?)
}

pub fn moving_response(request: &Request) -> Result<Response> {
    let response = problem(ProblemCode::Moving, BTreeMap::new())?;
    response.headers().set("Retry-After", RETRY_AFTER)?;
    crate::public::refused(request, response)
}

pub fn moved_response(request: &Request, address: &str) -> Result<Response> {
    let params = BTreeMap::from([("address".to_owned(), Param::Text(address.to_owned()))]);
    let response = problem(ProblemCode::Moved, params)?;
    crate::public::refused(request, response)
}

fn db_error(fault: &openmind_ports::database::DbFault) -> worker::Error {
    worker::Error::RustError(fault.to_string())
}

/// Where this instance stands now; an hour that passed asks the other side once.
pub async fn look(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    now: Timestamp,
) -> std::result::Result<Standing, openmind_ports::database::DbFault> {
    match old::look(store, now, company.running.get() == 0)? {
        old::Looked::Standing(standing) => Ok(standing),
        old::Looked::HourOver(old) => resolve_hour(company, store, *old, now).await,
    }
}

/// Asks the other side at `other` whether it answers and proves that it has the same root key,
/// whatever its state. `own` is this side's address.
pub(crate) async fn proven_answer(
    company: &CompanyStore,
    root: &RootKey,
    (own, other): (&str, &str),
) -> Option<OldOrNew> {
    let mut bytes = [0_u8; 32];
    WorkerEntropy.fill(&mut bytes);
    let question = Question::new(bytes, own.to_owned(), other.to_owned());
    let claim = Secret::new(String::new());
    let client = company.old_sides.at(other, &claim);
    let answer = client.other(&question.text(), own).await.ok()?;
    check_other(
        root,
        &question,
        other,
        answer.stands.as_str(),
        &answer.proof,
    )
    .then_some(answer.stands)
}

/// Whether the other side answered with a good proof. It is asked three times, twenty seconds
/// apart, and one good answer ends it at once.
pub async fn other_answers(company: &CompanyStore, root: &RootKey, own: &str, other: &str) -> bool {
    for try_number in 0..OTHER_TRIES {
        if proven_answer(company, root, (own, other)).await.is_some() {
            return true;
        }
        if try_number.saturating_add(1) < OTHER_TRIES {
            Delay::from(OTHER_GAP).await;
        }
    }
    false
}

async fn resolve_hour(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    old: openmind_core::moving::OldSide,
    now: Timestamp,
) -> std::result::Result<Standing, openmind_ports::database::DbFault> {
    let is_works = ask_other(company, &old).await;
    old::after_hour(store, now, is_works)
}

async fn ask_other(company: &CompanyStore, old: &openmind_core::moving::OldSide) -> bool {
    let (Some(root), Some(taken_by)) = (settings::root(&company.env), old.taken_by.as_deref())
    else {
        return false;
    };
    if old.address.is_empty() {
        return false;
    }
    proven_answer(company, &root, (&old.address, taken_by))
        .await
        .is_some_and(|stands| stands == OldOrNew::Works)
}

fn mark_for(request: &Request, root: &RootKey, now: Timestamp) -> Result<(String, u8)> {
    let method = request.method();
    let path = request.path();
    let header = request.headers().get(PASSED_ON)?;
    let existing =
        header.and_then(|header| PassedOn::read(root, method.as_ref(), &path, &header, now).ok());
    let network = caller::network(request, Some(root), now)?;
    let times = existing.map_or(1, |mark| mark.times.saturating_add(1).min(3));
    Ok((network, times))
}

/// A "no" kept while this instance stands still, answered as usual.
pub fn might_keep_no(method: &str, path: &str) -> bool {
    method == "POST" && (path.starts_with(STOP_AT_ONCE) || path.starts_with(ANSWERS))
}

pub async fn keep_stopped_no(
    store: &SqlStore<DurableDatabase>,
    root: &RootKey,
    mut request: Request,
    now: Timestamp,
) -> Result<Option<Response>> {
    let method = request.method();
    let path = request.path();
    if method != Method::Post {
        return Ok(None);
    }
    if let Some(token) = path.strip_prefix(STOP_AT_ONCE) {
        let body = request.text().await.unwrap_or_default();
        let (network, times) = mark_for(&request, root, now)?;
        let Some(no) = noes::email_no(root, token, &body, (now, &network, times)) else {
            return Ok(Some(routes::problem(ProblemCode::NotFound)?));
        };
        return keep_stopped(store, &no);
    }
    if let Some(name) = path.strip_prefix(ANSWERS) {
        let body = request.text().await.unwrap_or_default();
        let (network, times) = mark_for(&request, root, now)?;
        match noes::text_no(root, (name, &body), (now, &network, times)) {
            noes::TextNo::NotOurs => return Ok(Some(routes::problem(ProblemCode::NotFound)?)),
            noes::TextNo::Other => {
                return Ok(Some(routes::problem(ProblemCode::Unavailable)?));
            }
            noes::TextNo::No(no) => return keep_stopped(store, &no),
        }
    }
    Ok(None)
}

fn keep_stopped(
    store: &SqlStore<DurableDatabase>,
    no: &openmind_ports::repos::moves::KeptNo,
) -> Result<Option<Response>> {
    if !noes::keep(store, no).unwrap_or(false) {
        return Ok(Some(routes::problem(ProblemCode::Unavailable)?));
    }
    let is_text = no.kind == openmind_ports::repos::moves::NoKind::Text;
    Ok(Some(if is_text {
        twiml()?
    } else {
        Response::empty()?
    }))
}

fn twiml() -> Result<Response> {
    let headers = worker::Headers::new();
    headers.set("Content-Type", "text/xml; charset=utf-8")?;
    Ok(Response::ok("<Response/>")?.with_headers(headers))
}

/// A request after the instance moved: passed on, or told where it went.
pub async fn moved(
    store: &SqlStore<DurableDatabase>,
    root: &RootKey,
    old: &openmind_core::moving::OldSide,
    mut request: Request,
    now: Timestamp,
) -> Result<Response> {
    let address = old.taken_by.clone().unwrap_or_default();
    let method = request.method();
    let path = request.path();
    let is_no_path =
        method == Method::Post && (path.starts_with(STOP_AT_ONCE) || path.starts_with(ANSWERS));
    if !forward::is_passed(&method, &path) && !is_no_path {
        return moved_response(&request, &address);
    }
    let body = if matches!(method, Method::Get | Method::Head) {
        Vec::new()
    } else {
        request.bytes().await?
    };
    let candidate = if is_no_path {
        no_candidate(root, &request, &body, now)?
    } else {
        None
    };
    let went = forward::send(root, &request, body, &address, now).await;
    after_forward(store, (&request, &address), (&path, now), candidate, went)
}

fn after_forward(
    store: &SqlStore<DurableDatabase>,
    (request, address): (&Request, &str),
    (path, now): (&str, Timestamp),
    candidate: Option<openmind_ports::repos::moves::KeptNo>,
    went: std::result::Result<Response, ForwardError>,
) -> Result<Response> {
    match went {
        Ok(response) if !is_for_later(response.status_code()) => Ok(response),
        Ok(response) => match candidate {
            Some(no) => keep_failed_or_answer(store, &no, path, now),
            None => Ok(response),
        },
        Err(ForwardError::TooMany) => moved_response(request, address),
        Err(ForwardError::NoAnswer) => match candidate {
            Some(no) => keep_failed_or_answer(store, &no, path, now),
            None => routes::problem(ProblemCode::Unavailable),
        },
    }
}

fn no_candidate(
    root: &RootKey,
    request: &Request,
    body: &[u8],
    now: Timestamp,
) -> Result<Option<openmind_ports::repos::moves::KeptNo>> {
    let path = request.path();
    let text = String::from_utf8_lossy(body);
    let (network, times) = mark_for(request, root, now)?;
    if let Some(token) = path.strip_prefix(STOP_AT_ONCE) {
        return Ok(noes::email_no(root, token, &text, (now, &network, times)));
    }
    if let Some(name) = path.strip_prefix(ANSWERS) {
        return Ok(
            match noes::text_no(root, (name, &text), (now, &network, times)) {
                noes::TextNo::No(no) => Some(*no),
                noes::TextNo::NotOurs | noes::TextNo::Other => None,
            },
        );
    }
    Ok(None)
}

fn keep_failed_or_answer(
    store: &SqlStore<DurableDatabase>,
    no: &openmind_ports::repos::moves::KeptNo,
    path: &str,
    now: Timestamp,
) -> Result<Response> {
    let retried = noes::retry_after_failure(no, now).unwrap_or_else(|_| no.clone());
    if !noes::keep(store, &retried).unwrap_or(false) {
        return routes::problem(ProblemCode::Unavailable);
    }
    if path.starts_with(ANSWERS) {
        twiml()
    } else {
        Response::empty()
    }
}

/// The backup-only alarm of a stopping or stopped old side.
pub async fn alarm_shut(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    old: &openmind_core::moving::OldSide,
    now: Timestamp,
) -> Result<Response> {
    let Ok(with) = company.in_use.now(store).await else {
        return company.wake_in(TRY_AGAIN).await;
    };
    if company.in_use.has_to_wait() {
        return company.wake_in(TRY_AGAIN).await;
    }
    let ask = with.ask(&Caller::JOB, now, "");
    let tools = Tools {
        store,
        copier: store,
        archive: company.archive(),
        trial: &company.trial,
    };
    let next = match run_due(tools, &ask).await {
        Ok(next) => next,
        Err(fault) => {
            worker::console_error!("backups while stopped: {fault}");
            openmind_core::sign_in::after(now, SignedDuration::from_mins(1))
        }
    };
    let until = old.stop_until.unwrap_or(now);
    company.wake_at(Ok(next.min(until))).await
}

/// The alarm of a moved old side: only what it kept for the new one.
pub async fn alarm_moved(
    company: &CompanyStore,
    store: &SqlStore<DurableDatabase>,
    old: &openmind_core::moving::OldSide,
    now: Timestamp,
) -> Result<Response> {
    let (Some(root), Some(address)) = (settings::root(&company.env), old.taken_by.as_deref())
    else {
        return Response::empty();
    };
    let mut kept = Vec::new();
    store
        .look(&mut |repos| {
            kept = repos
                .moves()
                .kept_noes()?
                .into_iter()
                .filter(|no| noes::is_for_forward(no, old.noes_given_at))
                .collect();
            Ok(())
        })
        .map_err(|fault| db_error(&fault))?;
    for no in &kept {
        if !noes::is_due(no, now).unwrap_or(false) {
            continue;
        }
        if pass_no(&root, address, no, now).await {
            store
                .change(&mut |repos| {
                    repos.moves().forget_no(no.kind, &no.about)?;
                    Ok(Ending::Keep)
                })
                .map_err(|fault| db_error(&fault))?;
        } else if let Ok(retried) = noes::retry_after_failure(no, now) {
            noes::keep(store, &retried).map_err(|fault| db_error(&fault))?;
        }
    }
    let mut next = None;
    store
        .look(&mut |repos| {
            for no in repos
                .moves()
                .kept_noes()?
                .into_iter()
                .filter(|no| noes::is_for_forward(no, old.noes_given_at))
            {
                if let Some(at) = noes::next_try(&no)? {
                    next = Some(next.map_or(at, |old: Timestamp| old.min(at)));
                }
            }
            Ok(())
        })
        .map_err(|fault| db_error(&fault))?;
    match next {
        Some(at) => company.wake_at(Ok(at.max(now))).await,
        None => Response::empty(),
    }
}

/// Nobody took it in: it broke, it stands still, or it has too much to do.
fn is_for_later(status: u16) -> bool {
    status >= 500 || matches!(status, 408 | 429)
}

/// Whether anything still waits to be passed on.
pub fn has_kept(store: &SqlStore<DurableDatabase>, given_at: Option<Timestamp>) -> bool {
    let mut has = false;
    let looked = store.look(&mut |repos| {
        has = repos
            .moves()
            .kept_noes()?
            .iter()
            .any(|no| noes::is_for_forward(no, given_at));
        Ok(())
    });
    looked.is_err() || has
}

async fn pass_no(
    root: &RootKey,
    address: &str,
    no: &openmind_ports::repos::moves::KeptNo,
    now: Timestamp,
) -> bool {
    let Ok((path, body)) = noes::forward_of(no) else {
        return false;
    };
    let Ok((network, times)) = noes::mark_of(no) else {
        return false;
    };
    match forward::pass_no(root, address, (&path, &body), (&network, times), now).await {
        Ok(status) => !is_for_later(status),
        Err(_) => false,
    }
}

/// Carries out what was kept, after let-go or the hour, and forgets it. Each stands alone, so that
/// one that fails holds up no other.
pub fn carry_kept_noes(
    store: &SqlStore<DurableDatabase>,
    now: Timestamp,
) -> std::result::Result<(), openmind_ports::database::DbFault> {
    let mut kept = Vec::new();
    store.look(&mut |repos| {
        kept = repos.moves().kept_noes()?;
        Ok(())
    })?;
    let by = openmind_core::access::Actor::Job(openmind_core::access::OwnWork::TimedJobs);
    for no in &kept {
        let went = store.change(&mut |repos| {
            noes::carry_out(repos, std::slice::from_ref(no), (&by, now))?;
            repos.moves().forget_no(no.kind, &no.about)?;
            Ok(Ending::Keep)
        });
        if let Err(fault) = went {
            worker::console_error!("a kept no: {fault}");
        }
    }
    Ok(())
}
