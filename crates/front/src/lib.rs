//! The front door Worker: looks up the host name, applies its door, and passes the request to the
//! company's Worker unchanged.

use std::collections::BTreeMap;

use openmind_cloud::cloudflare::Entry;
use openmind_cloud::door::{passes, speaks_json};
use openmind_cloud::run::Door;
use openmind_contract::problem::{Problem, ProblemCode};
use openmind_platform::ambient::IDS;
use openmind_platform::dispatch;
use openmind_ports::ambient::IdSource;
use worker::{Context, Env, Headers, Request, Response, Result, Url, event};

const DIRECTORY: &str = "DIRECTORY";
const DISPATCH: &str = "DISPATCH";
const CACHE_SECONDS: u64 = 60;
const RETRY_AFTER: &str = "3600";

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = request.url()?;
    let host = host_of(&url);
    let entry = match entry_for(&env, &host).await {
        Ok(Some(entry)) => entry,
        Ok(None) => {
            log(&host, "no entry in the directory");
            return plain(404, "Not found");
        }
        Err(reason) => {
            log(&host, reason);
            return plain(503, "The studio is not available right now.");
        }
    };
    let method = request.method();
    let path = request.path();
    if !passes(entry.door, method.as_ref(), &path) {
        log(&host, "the door did not let it pass");
        return if speaks_json(&path) {
            problem(blocked_code(entry.door))
        } else {
            blocked_page(entry.door)
        };
    }
    let Ok(fetcher) = dispatch::named(&env, DISPATCH, &entry.script).await else {
        log(&host, "no such Worker");
        return plain(503, "The studio is not available right now.");
    };
    if let Ok(answer) = fetcher.fetch_request(request).await {
        Ok(answer)
    } else {
        log(&host, "the Worker did not answer");
        plain(503, "The studio is not available right now.")
    }
}

fn host_of(url: &Url) -> String {
    url.host_str().unwrap_or_default().to_ascii_lowercase()
}

async fn entry_for(env: &Env, host: &str) -> std::result::Result<Option<Entry>, &'static str> {
    let kv = env
        .kv(DIRECTORY)
        .map_err(|_| "the directory binding is missing")?;
    let text = kv
        .get(host)
        .cache_ttl(CACHE_SECONDS)
        .text()
        .await
        .map_err(|_| "the directory could not be read")?;
    let Some(text) = text else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|_| "the directory entry could not be read")
}

fn log(host: &str, reason: &str) {
    worker::console_error!("{host}: {reason}");
}

fn blocked_code(door: Door) -> ProblemCode {
    match door {
        Door::ReadOnly => ProblemCode::StudioReadOnly,
        Door::Closed => ProblemCode::StudioClosed,
        Door::Open => ProblemCode::Unavailable,
    }
}

fn plain(status: u16, text: &str) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "text/plain; charset=utf-8")?;
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::ok(text)?
        .with_status(status)
        .with_headers(headers))
}

fn problem(code: ProblemCode) -> Result<Response> {
    let problem = Problem {
        code,
        status: code.status(),
        params: BTreeMap::new(),
        fields: Vec::new(),
        reference: IDS.next("ref"),
    };
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    headers.set("Cache-Control", "no-store")?;
    headers.set("Retry-After", RETRY_AFTER)?;
    Ok(Response::ok(serde_json::to_string(&problem)?)?
        .with_status(code.status())
        .with_headers(headers))
}

fn blocked_page(door: Door) -> Result<Response> {
    let (title, line) = match door {
        Door::ReadOnly => ("Read only", "The studio's pages can only be read for now."),
        Door::Closed => ("Closed", "This studio is closed for now."),
        Door::Open => ("Unavailable", "This studio is not available right now."),
    };
    let html =
        format!("<!doctype html><meta charset=\"utf-8\"><title>{title}</title><p>{line}</p>");
    let headers = Headers::new();
    headers.set("Cache-Control", "no-store")?;
    headers.set("Retry-After", RETRY_AFTER)?;
    Ok(Response::from_html(html)?
        .with_status(503)
        .with_headers(headers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_name_drops_the_port_and_lowercases() {
        let url = Url::parse("https://Harbour-Yoga.Studios.Example.COM:8443/api/v1/me").unwrap();
        assert_eq!(host_of(&url), "harbour-yoga.studios.example.com");
        let url = Url::parse("http://127.0.0.1:8787/").unwrap();
        assert_eq!(host_of(&url), "127.0.0.1");
    }
}
