//! JSON answers of the control Worker. None of them is kept.

use serde::Serialize;
use worker::{Headers, Response, Result};

#[derive(Serialize)]
struct RefusalBody<'a> {
    refusal: &'a str,
}

#[derive(Serialize)]
struct ReasonBody {
    reason: String,
}

#[derive(Serialize)]
struct Empty {}

pub(crate) fn empty() -> Result<Response> {
    json(200, &Empty {})
}

pub(crate) fn json(status: u16, value: &impl Serialize) -> Result<Response> {
    let body = serde_json::to_string(value)
        .map_err(|_| worker::Error::RustError("the answer is not JSON".to_owned()))?;
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::ok(body)?
        .with_status(status)
        .with_headers(headers))
}

pub(crate) fn refusal(word: &str) -> Result<Response> {
    json(409, &RefusalBody { refusal: word })
}

pub(crate) fn not_found() -> Result<Response> {
    json(
        404,
        &RefusalBody {
            refusal: "not_found",
        },
    )
}

pub(crate) fn bad_body() -> Result<Response> {
    json(
        400,
        &RefusalBody {
            refusal: "bad_body",
        },
    )
}

pub(crate) fn too_large() -> Result<Response> {
    json(
        413,
        &RefusalBody {
            refusal: "too_large",
        },
    )
}

pub(crate) fn unauthorized() -> Result<Response> {
    json(
        401,
        &RefusalBody {
            refusal: "unauthorized",
        },
    )
}

pub(crate) fn unavailable() -> Result<Response> {
    json(
        503,
        &RefusalBody {
            refusal: "unavailable",
        },
    )
}

pub(crate) fn too_many() -> Result<Response> {
    json(
        429,
        &RefusalBody {
            refusal: "too_many_requests",
        },
    )
}

pub(crate) fn reason(status: u16, text: String) -> Result<Response> {
    json(status, &ReasonBody { reason: text })
}
