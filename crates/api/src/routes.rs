//! From a request to an action of `openmind-app`, and back.

use openmind_app::action::Ask;
use openmind_app::actions::{Failed, Kind, Outcome, Sent, find};
use openmind_contract::problem::{Problem, ProblemCode};
use openmind_core::access::Actor;
use openmind_platform::ambient::{IDS, WorkerClock};
use openmind_ports::ambient::{Clock, IdSource};
use openmind_ports::repos::Store;
use worker::{Headers, Method, Request, Response, Result};

/// No form or command is longer. Files take another way.
pub const LONGEST_BODY: usize = 256 * 1024;

/// Runs the action a request names.
pub async fn act(store: &dyn Store, mut request: Request) -> Result<Response> {
    let kind = if request.method() == Method::Post {
        Kind::Command
    } else {
        Kind::Query
    };
    let known = matches!(request.method(), Method::Get | Method::Post);
    let Some(action) = find(kind, &request.path()).filter(|_| known) else {
        return problem(ProblemCode::NotFound);
    };
    let input = match action.kind {
        // The first query with an input brings the reading of `?name=value`.
        Kind::Query => "{}".to_owned(),
        Kind::Command => request.text().await?,
    };
    if input.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let idempotency_key = request.headers().get("Idempotency-Key")?;
    let ask = Ask {
        // Until people can sign in.
        actor: &Actor::Visitor,
        now: WorkerClock.now(),
        ids: &IDS,
    };
    let sent = Sent {
        input: &input,
        idempotency_key: idempotency_key.as_deref(),
    };
    respond((action.run)(store, &ask, sent))
}

/// A refusal that comes before any action.
pub fn problem(code: ProblemCode) -> Result<Response> {
    respond(Err(Failed {
        problem: Problem {
            code,
            status: code.status(),
            params: std::collections::BTreeMap::new(),
            fields: Vec::new(),
            reference: IDS.next("ref"),
        },
        cause: None,
    }))
}

fn respond(outcome: Outcome) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    // An answer may be private. The public ones that may be kept say so themselves.
    headers.set("Cache-Control", "no-store")?;
    let (status, body) = match outcome {
        Ok(answer) => (200, answer),
        Err(Failed { problem, cause }) => {
            if let Some(cause) = cause {
                worker::console_error!("{}: {cause}", problem.reference);
            }
            (problem.status, serde_json::to_string(&problem)?)
        }
    };
    Ok(Response::ok(body)?
        .with_status(status)
        .with_headers(headers))
}
