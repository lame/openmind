//! Passing requests on to the address that an instance moved to.

use jiff::Timestamp;
use openmind_app::checkout::{box_page, news};
use openmind_app::flags::counting::COUNTS;
use openmind_app::flags::triggers::PULLED_AT;
use openmind_app::marketing::feeds;
use openmind_app::marketing::links;
use openmind_app::marketing::sending::STOP_AT_ONCE;
use openmind_core::keys::RootKey;
use openmind_core::moving::PassedOn;
use worker::js_sys::Uint8Array;
use worker::{Fetch, Headers, Method, Request, RequestInit, RequestRedirect, Response, Result};

use crate::caller::{COOKIE, DESK_COOKIE, PASSED_ON};

/// The addresses that belong to websites and to other services, and not to the app itself.
const SITE_SESSION: &str = "/api/v1/sites/session/";
const CHECKOUT: &str = "/api/v1/checkout/";

/// Why a request could not be passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForwardError {
    /// It was passed on too often already.
    TooMany,
    /// Nobody answered.
    NoAnswer,
}

/// Whether a request must be passed on after a move.
pub fn is_passed(method: &Method, path: &str) -> bool {
    let is_post = *method == Method::Post;
    path.starts_with(news::FOLDER)
        || path.starts_with(links::FOLDER)
        || matches!(
            path,
            box_page::PAGE | crate::FLAGS | crate::RULES | feeds::PICTURE_ADDRESS
        )
        || path.starts_with(crate::PUBLIC)
        || path.starts_with(SITE_SESSION)
        || path.starts_with(CHECKOUT)
        || COUNTS.contains(&path)
        || (is_post && (path.starts_with(STOP_AT_ONCE) || path.starts_with(PULLED_AT)))
}

fn is_hop(name: &str) -> bool {
    const HOP: [&str; 9] = [
        "connection",
        "keep-alive",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "trailers",
        "transfer-encoding",
        "upgrade",
    ];
    HOP.contains(&name)
}

fn keeps_header(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let is_ours = matches!(
        lower.as_str(),
        "host" | "content-length" | "openmind-passed-on"
    );
    !is_ours && !lower.starts_with("cf-") && !is_hop(&lower)
}

fn without_our_cookies(cookies: &str) -> String {
    let pairs = cookies.split(';').map(str::trim);
    let others = pairs.filter(|pair| {
        let name = pair.split('=').next().unwrap_or_default().trim();
        !pair.is_empty() && ![COOKIE, DESK_COOKIE].contains(&name)
    });
    others.collect::<Vec<_>>().join("; ")
}

fn copy_headers(from: &Headers, to: &Headers) -> std::result::Result<(), ForwardError> {
    for (header, value) in from.entries() {
        if header.eq_ignore_ascii_case("cookie") {
            let kept = without_our_cookies(&value);
            if !kept.is_empty() {
                to.set("Cookie", &kept)
                    .map_err(|_| ForwardError::NoAnswer)?;
            }
        } else if keeps_header(&header) {
            to.set(&header, &value)
                .map_err(|_| ForwardError::NoAnswer)?;
        }
    }
    Ok(())
}

fn target_of(new_address: &str, request: &Request) -> Result<String> {
    let url = request.url()?;
    let mut target = format!("{}{}", new_address.trim_end_matches('/'), request.path());
    if let Some(query) = url.query() {
        target.push('?');
        target.push_str(query);
    }
    Ok(target)
}

async fn send_once(
    method: Method,
    target: &str,
    headers: Headers,
    body: Vec<u8>,
) -> std::result::Result<Response, ForwardError> {
    let mut init = RequestInit::new();
    init.with_headers(headers)
        .with_method(method)
        .with_redirect(RequestRedirect::Manual);
    if !body.is_empty() {
        init.with_body(Some(Uint8Array::from(body.as_slice()).into()));
    }
    let request = Request::new_with_init(target, &init).map_err(|_| ForwardError::NoAnswer)?;
    Fetch::Request(request)
        .send()
        .await
        .map_err(|_| ForwardError::NoAnswer)
}

/// Passes one request on, with a mark of its visitor and how often it was passed on.
pub async fn send(
    root: &RootKey,
    request: &Request,
    body: Vec<u8>,
    new_address: &str,
    now: Timestamp,
) -> std::result::Result<Response, ForwardError> {
    let method = request.method();
    let name = method.as_ref();
    let path = request.path();
    let existing = match request
        .headers()
        .get(PASSED_ON)
        .map_err(|_| ForwardError::NoAnswer)?
    {
        Some(header) => PassedOn::read(root, name, &path, &header, now).ok(),
        None => None,
    };
    if existing.as_ref().is_some_and(|mark| mark.times >= 3) {
        return Err(ForwardError::TooMany);
    }
    let network =
        crate::caller::network(request, Some(root), now).map_err(|_| ForwardError::NoAnswer)?;
    let times = existing.map_or(1, |mark| mark.times.saturating_add(1));
    let mark = PassedOn { network, times }.mark(root, name, &path, now);
    let headers = Headers::new();
    copy_headers(request.headers(), &headers)?;
    headers
        .set(PASSED_ON, &mark)
        .map_err(|_| ForwardError::NoAnswer)?;
    let target = target_of(new_address, request).map_err(|_| ForwardError::NoAnswer)?;
    send_once(method, &target, headers, body).await
}

/// Passes on a kept "no", after it could not be delivered when it came.
pub async fn pass_no(
    root: &RootKey,
    new_address: &str,
    (path, body): (&str, &str),
    (network, times): (&str, u8),
    now: Timestamp,
) -> std::result::Result<u16, ForwardError> {
    let mark = PassedOn {
        network: network.to_owned(),
        times,
    }
    .mark(root, "POST", path, now);
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/x-www-form-urlencoded")
        .map_err(|_| ForwardError::NoAnswer)?;
    headers
        .set(PASSED_ON, &mark)
        .map_err(|_| ForwardError::NoAnswer)?;
    let target = format!("{}{path}", new_address.trim_end_matches('/'));
    let response = send_once(Method::Post, &target, headers, body.as_bytes().to_vec()).await?;
    Ok(response.status_code())
}
