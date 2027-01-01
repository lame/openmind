//! How a request says who it is from, and how a browser is told to remember it.

use std::net::IpAddr;

use jiff::Timestamp;
use openmind_app::action::{AtBox, SessionChange};
use openmind_app::sign_in::on_site;
use openmind_core::id::{Id, Site};
use openmind_core::keys::RootKey;
use openmind_core::moving::PassedOn;
use openmind_core::secret::Secret;
use openmind_core::site_session::RENEWED_FOR;
use worker::{Method, Request, Result};

/// `__Host-` makes the browser keep it to this exact address, over HTTPS only.
pub(crate) const COOKIE: &str = "__Host-openmind";
/// What another instance writes when it passes a request on.
pub const PASSED_ON: &str = "Openmind-Passed-On";
/// The longest a browser allows. When a session really ends is decided by the database.
const COOKIE_LASTS_SECONDS: i64 = 400 * 24 * 60 * 60;

/// What a request brought along.
pub enum Brought {
    Nothing,
    Token(String),
    /// A change sent with this browser's cookie, and no word of which page sent it.
    FromElsewhere,
}

/// What a page with another address than ours sent along.
pub struct FromPage {
    pub origin: String,
    pub token: Option<String>,
    /// What this browser keeps for websites here: the website's id, and what is kept.
    pub cookies: Vec<(String, String)>,
}

/// The page that asks, if a browser says that it has another address than ours. Our own cookie
/// does not count there, not even at an address under the same name.
pub fn page(request: &Request) -> Result<Option<FromPage>> {
    let headers = request.headers();
    let own = request.url()?.origin().ascii_serialization();
    let Some(origin) = headers.get("Origin")?.filter(|origin| *origin != own) else {
        return Ok(None);
    };
    let sent = headers.get("Authorization")?;
    let token = sent.and_then(|sent| sent.strip_prefix("Bearer ").map(str::to_owned));
    let cookies = headers.get("Cookie")?.unwrap_or_default();
    let kept = cookies.split(';').filter_map(|cookie| {
        let (name, value) = cookie.trim().split_once('=')?;
        let site = name.strip_prefix(on_site::COOKIE)?;
        Some((site.to_owned(), value.to_owned()))
    });
    Ok(Some(FromPage {
        origin,
        token,
        cookies: kept.collect(),
    }))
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

const CARD_SECRET: &str = "Openmind-Card-Secret";

/// The key that the server of a website sends along.
pub fn site_key(request: &Request) -> Result<Option<String>> {
    request.headers().get("Openmind-Site-Key")
}

/// For whom the server of a website asks: one address, and nothing beside it.
pub fn visitor(request: &Request) -> Result<Option<IpAddr>> {
    let said = request.headers().get("Openmind-Visitor")?;
    Ok(said.and_then(|said| said.trim().parse().ok()))
}

/// What our payment box brings. It counts only from our own page, and only at the actions of the
/// box, which take nothing else.
pub fn at_box(request: &Request, root: &RootKey, now: Timestamp) -> Result<Option<AtBox>> {
    let headers = request.headers();
    let own = request.url()?.origin().ascii_serialization();
    if headers.get("Origin")?.is_some_and(|origin| origin != own) {
        return Ok(None);
    }
    let sent = headers.get("Authorization")?;
    let ticket = sent.and_then(|sent| sent.strip_prefix("Ticket ").map(str::to_owned));
    let opened = headers.get(CARD_SECRET)?.map(Secret::new);
    let network = network(request, Some(root), now)?;
    Ok(ticket.map(|ticket| AtBox {
        ticket: Secret::new(ticket),
        opened,
        network,
    }))
}

/// The network of a visitor: the one in a good passed-on mark, or what Cloudflare says.
pub fn network(request: &Request, root: Option<&RootKey>, now: Timestamp) -> Result<String> {
    if let Some(mark) = passed_on(request, root, now)? {
        return Ok(mark.network);
    }
    let network = request.headers().get("CF-Connecting-IP")?;
    Ok(network.unwrap_or_default())
}

/// The mark of the instance that a studio moved away from, if it is a good one.
pub fn passed_on(
    request: &Request,
    root: Option<&RootKey>,
    now: Timestamp,
) -> Result<Option<PassedOn>> {
    let Some((root, mark)) = root.zip(request.headers().get(PASSED_ON)?) else {
        return Ok(None);
    };
    let method = request.method();
    Ok(PassedOn::read(root, method.as_ref(), &request.path(), &mark, now).ok())
}

fn ours(cookie: &str) -> Option<String> {
    let (name, value) = cookie.trim().split_once('=')?;
    (name == COOKIE).then(|| value.to_owned())
}

/// The `Set-Cookie` header, if the browser has something to remember or forget.
pub fn cookie(change: &SessionChange) -> Option<String> {
    let ours = COOKIE.to_owned();
    let of = |site: &Id<Site>| on_site::cookie_name(site);
    let (name, value, seconds) = match change {
        SessionChange::None => return None,
        SessionChange::Start(token) => (ours, token.reveal(), COOKIE_LASTS_SECONDS),
        SessionChange::End => (ours, "", 0),
        SessionChange::StartOnSite(kept) => {
            (of(&kept.site), kept.value.reveal(), RENEWED_FOR.as_secs())
        }
        SessionChange::EndOnSite(site) => (of(site), "", 0),
    };
    Some(format!(
        "{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={seconds}"
    ))
}
