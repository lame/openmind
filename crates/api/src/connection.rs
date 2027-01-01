//! What connection a browser has, and what still comes in over one that a quantum computer could
//! open later.

use jiff::Timestamp;
use openmind_app::action::Command;
use openmind_app::marketing::email_pictures;
use openmind_contract::me::SignOut;
use openmind_contract::older_browsers::NoteBrowser;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Actor;
use openmind_core::connection::{Asks, Connection, Seen};
use openmind_core::keys::RootKey;
use worker::js_sys::Reflect;
use worker::{Method, Request, Response, Result};

use crate::{caller, public, routes};

/// Counting it, leaving, and saying no to more emails, which any browser must be able to do. None
/// of these shows anything of a person.
const ALWAYS: [&str; 4] = [
    NoteBrowser::FACTS.path,
    SignOut::FACTS.path,
    "/api/v1/marketing-emails/stop",
    "/api/v1/marketing-emails/pause",
];

/// Where people sign in. No service calls anything here.
const SIGNING_IN: &str = "/api/v1/auth/";

fn asks(request: &Request, actor: &Actor) -> Asks {
    match actor {
        Actor::Person { .. } | Actor::OnSite { .. } => Asks::Person,
        Actor::Agent { .. } => Asks::Program,
        Actor::Visitor if request.path().starts_with(SIGNING_IN) => Asks::Person,
        Actor::Visitor | Actor::Job(_) => Asks::Anyone,
    }
}

/// How the browser or app that asks reached Cloudflare.
pub fn of(
    request: &Request,
    actor: &Actor,
    (root, now): (&RootKey, Timestamp),
) -> Result<Connection> {
    // The server of a website may pass on what its visitor's browser said of itself. No browser has
    // the key. And after a move the old instance has the connection to the visitor, not we.
    if caller::site_key(request)?.is_some()
        || caller::passed_on(request, Some(root), now)?.is_some()
    {
        return Ok(Connection::Unknown);
    }
    let headers = request.headers();
    let key_exchange = key_exchange(request);
    let user_agent = headers.get("User-Agent")?;
    let seen = Seen {
        asks: asks(request, actor),
        key_exchange: key_exchange.as_deref(),
        user_agent: user_agent.as_deref(),
        has_origin: headers.has("Origin")?,
        has_cookie: headers.has("Cookie")?,
    };
    Ok(seen.connection())
}

/// `worker` has no name for it yet.
fn key_exchange(request: &Request) -> Option<String> {
    let about = Reflect::get(request.inner(), &"cf".into()).ok()?;
    // Fails if there is nothing about the connection, as on one's own computer.
    let name = Reflect::get(&about, &"tlsClientKeyExchangeGroup".into()).ok()?;
    name.as_string()
}

/// Whether it matters here at all. The question before a call shows nothing, and a page could not
/// read why the call was refused. A picture in an email is asked for by the program that shows it.
pub fn matters(request: &Request) -> bool {
    let path = request.path();
    let is_always = ALWAYS.contains(&&*path) || path.starts_with(email_pictures::ADDRESS);
    request.method() != Method::Options && !is_always
}

pub fn refuse(request: &Request, code: ProblemCode) -> Result<Response> {
    let accept = request.headers().get("Accept")?.unwrap_or_default();
    if code == ProblemCode::OldConnection && accept.contains("text/html") {
        // Someone opened the address itself. The web app is the same for everyone, and says what to do.
        return routes::lead_to("/");
    }
    public::refused(request, routes::problem(code)?)
}
