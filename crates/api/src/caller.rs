//! How a request says who it is from, and how a browser is told to remember it.

use openmind_app::action::SessionChange;
use worker::{Method, Request, Result};

/// `__Host-` makes the browser keep it to this exact address, over HTTPS only.
const COOKIE: &str = "__Host-openmind";
/// The longest a browser allows. When a session really ends is decided by the database.
const COOKIE_LASTS_SECONDS: u32 = 400 * 24 * 60 * 60;

/// What a request brought along.
pub enum Brought {
    Nothing,
    Token(String),
    /// A change sent with this browser's cookie by a page of another site.
    FromElsewhere,
}

/// A phone or a program sends its token itself. A browser sends the cookie even when another site
/// makes it, so then the page must be ours.
pub fn read(request: &Request) -> Result<Brought> {
    let headers = request.headers();
    if let Some(sent) = headers.get("Authorization")? {
        let token = sent.strip_prefix("Bearer ").map(str::to_owned);
        return Ok(token.map_or(Brought::Nothing, Brought::Token));
    }
    let cookies = headers.get("Cookie")?.unwrap_or_default();
    let Some(token) = cookies.split(';').find_map(ours) else {
        return Ok(Brought::Nothing);
    };
    let own = request.url()?.origin().ascii_serialization();
    let reads = matches!(request.method(), Method::Get | Method::Head);
    if reads || headers.get("Origin")? == Some(own) {
        Ok(Brought::Token(token))
    } else {
        Ok(Brought::FromElsewhere)
    }
}

fn ours(cookie: &str) -> Option<String> {
    let (name, value) = cookie.trim().split_once('=')?;
    (name == COOKIE).then(|| value.to_owned())
}

/// The `Set-Cookie` header, if the browser has something to remember or forget.
pub fn cookie(change: &SessionChange) -> Option<String> {
    let (value, seconds) = match change {
        SessionChange::None => return None,
        SessionChange::Start(token) => (token.reveal(), COOKIE_LASTS_SECONDS),
        SessionChange::End => ("", 0),
    };
    Some(format!(
        "{COOKIE}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={seconds}"
    ))
}
