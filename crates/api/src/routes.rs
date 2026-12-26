//! From a request to an action of `openmind-app`, and back.

use crate::caller::cookie;
use openmind_app::action::Ask;
use openmind_app::actions::{Failed, Input, Kind, Outcome, Sent, find};
use openmind_app::agents::oauth;
use openmind_app::before::{Services, before};
use openmind_app::marketing::{links, media};
use openmind_app::mcp;
use openmind_contract::problem::{Problem, ProblemCode};
use openmind_core::access::Actor;
use openmind_platform::ambient::IDS;
use openmind_ports::ambient::IdSource;
use openmind_ports::files::Files;
use openmind_ports::repos::Store;
use worker::{FormEntry, Headers, Method, Request, Response, Result};

/// No form or command is longer. Files take another way.
pub const LONGEST_BODY: usize = 256 * 1024;

pub fn longest_body(path: &str) -> usize {
    if path == media::ADDRESS {
        media::LARGEST_PICTURE
    } else {
        LONGEST_BODY
    }
}

/// Takes in the bytes of a picture, or shows them.
pub async fn picture(
    store: &dyn Store,
    files: &dyn Files,
    ask: &Ask<'_>,
    mut request: Request,
) -> Result<Response> {
    let url = request.url()?;
    let said = |name| {
        let mut pairs = url.query_pairs();
        pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()))
    };
    if request.method() == Method::Get {
        let media_id = said("media_id").unwrap_or_default();
        return match media::show((store, files), ask, &media_id).await {
            Ok((media_type, bytes)) => bytes_of(media_type, bytes),
            Err(failed) => respond(Err(failed)),
        };
    }
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > media::LARGEST_PICTURE {
        return problem(ProblemCode::TooLarge);
    }
    let title = said("title").unwrap_or_default();
    respond(media::upload((store, files), ask, &title, &bytes).await)
}

/// What people brought in is only ever shown as a picture, never run as a page.
fn bytes_of(media_type: &str, bytes: Vec<u8>) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", media_type)?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("Content-Security-Policy", "default-src 'none'; sandbox")?;
    // The bytes of a picture never change, but only this person may see them.
    headers.set("Cache-Control", "private, max-age=86400, immutable")?;
    Ok(Response::from_bytes(bytes)?.with_headers(headers))
}

/// Runs the action a request names.
pub async fn act(
    store: &dyn Store,
    services: Services<'_>,
    ask: &Ask<'_>,
    mut request: Request,
) -> Result<Response> {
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
        Kind::Query => request.url()?.query().unwrap_or_default().to_owned(),
        Kind::Command => request.text().await?,
    };
    if input.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let said = match before(services, store, ask, (action.facts.path, &input)).await {
        Ok(said) => said,
        Err(failed) => return respond(Err(failed)),
    };
    let ask = Ask {
        outside: said.as_ref(),
        ..*ask
    };
    let idempotency_key = request.headers().get("Idempotency-Key")?;
    let sent = Sent {
        input: match action.kind {
            Kind::Query => Input::Pairs(&input),
            Kind::Command => Input::Json(&input),
        },
        idempotency_key: idempotency_key.as_deref(),
    };
    respond((action.run)(store, &ask, sent))
}

/// The addresses at which a program learns how to sign in. `None` if it is another one.
pub fn about_us(path: &str, origin: &str) -> Option<Result<Response>> {
    let about = match path {
        "/.well-known/oauth-protected-resource" | "/.well-known/oauth-protected-resource/mcp" => {
            oauth::about_resource(origin)
        }
        "/.well-known/oauth-authorization-server" => oauth::about_server(origin),
        _ => return None,
    };
    Some(json(200, about.to_string()))
}

/// The two addresses of OAuth that a program calls by itself.
pub async fn oauth(store: &dyn Store, ask: &Ask<'_>, mut request: Request) -> Result<Response> {
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let form = request.text().await?;
    if form.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let reply = match request.path().as_str() {
        "/oauth/token" => oauth::give_token(store, ask, &form),
        "/oauth/revoke" => oauth::take_back(store, ask, &form),
        _ => return problem(ProblemCode::NotFound),
    };
    match reply {
        Ok(reply) => json(reply.status, reply.body.to_string()),
        Err(fault) => {
            worker::console_error!("oauth: {fault}");
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Tells a program without a good token where to get one (RFC 9728, 5.1).
pub fn sign_in_first(origin: &str, brought_one: bool) -> Result<Response> {
    let response = problem(ProblemCode::NeedsSignIn)?;
    let about = format!("{origin}/.well-known/oauth-protected-resource/mcp");
    let error = if brought_one {
        "error=\"invalid_token\", "
    } else {
        ""
    };
    let challenge = format!("Bearer {error}resource_metadata=\"{about}\"");
    response.headers().set("WWW-Authenticate", &challenge)?;
    Ok(response)
}

/// Answers an agent. A page of another site may not speak to it with the reader's browser.
pub async fn agent(store: &dyn Store, ask: &Ask<'_>, mut request: Request) -> Result<Response> {
    if request.method() != Method::Post {
        return Response::empty().map(|response| response.with_status(405));
    }
    let headers = request.headers().clone();
    let own = request.url()?.origin().ascii_serialization();
    if headers.get("Origin")?.is_some_and(|origin| origin != own) {
        return problem(ProblemCode::NotAllowed);
    }
    // The sign-in of a person is for our own pages, never for a program.
    if !matches!(ask.actor, Actor::Agent { .. }) {
        return sign_in_first(&own, true);
    }
    let body = request.text().await?;
    if body.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let version = headers.get("MCP-Protocol-Version")?;
    let method = headers.get("Mcp-Method")?;
    let name = headers.get("Mcp-Name")?;
    let post = mcp::Post {
        version: version.as_deref(),
        method: method.as_deref(),
        name: name.as_deref(),
        body: &body,
    };
    let reply = mcp::reply(store, ask, post);
    match reply.body {
        None => Ok(Response::empty()?.with_status(reply.status)),
        Some(body) => json(reply.status, body),
    }
}

/// Some services post a form when a person comes back from them. Our own page finishes the sign-in,
/// so the person is sent on to it, with what the form said after the `#`.
pub async fn come_back(mut request: Request) -> Result<Response> {
    let form = request.form_data().await?;
    let mut page = request.url()?;
    page.set_path("/sign-in/return");
    page.set_query(None);
    for name in ["state", "code", "error"] {
        if let Some(FormEntry::Field(value)) = form.get(name) {
            page.query_pairs_mut().append_pair(name, &value);
        }
    }
    let said = page.query().map(str::to_owned);
    page.set_query(None);
    page.set_fragment(said.as_deref());
    Response::redirect_with_status(page, 303)
}

/// Leads on from a short link. One that is not there leads to the start of the app, because a person
/// who scanned it can do nothing with a problem.
pub fn follow(store: &dyn Store, code: &str, request: &Request) -> Result<Response> {
    if request.method() != Method::Get {
        return Response::empty().map(|response| response.with_status(405));
    }
    let address = match links::follow(store, code) {
        Ok(address) => address.unwrap_or_else(|| "/".to_owned()),
        Err(fault) => {
            worker::console_error!("short link: {fault}");
            return problem(ProblemCode::Unavailable);
        }
    };
    let headers = Headers::new();
    headers.set("Location", &address)?;
    // Each opening is counted, and the link may lead elsewhere tomorrow.
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::empty()?.with_status(302).with_headers(headers))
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
    let (status, body) = match outcome {
        Ok(answer) => {
            let response = json(200, answer.body)?;
            if let Some(cookie) = cookie(&answer.session) {
                response.headers().set("Set-Cookie", &cookie)?;
            }
            return Ok(response);
        }
        Err(Failed { problem, cause }) => {
            if let Some(cause) = cause {
                worker::console_error!("{}: {cause}", problem.reference);
            }
            (problem.status, serde_json::to_string(&problem)?)
        }
    };
    json(status, body)
}

fn json(status: u16, body: String) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    // An answer may be private. The public ones that may be kept say so themselves.
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::ok(body)?
        .with_status(status)
        .with_headers(headers))
}
