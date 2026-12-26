//! For the studio's own website, which has another address than this instance.

use openmind_app::marketing::feeds;
use worker::{Cache, Context, Env, Headers, Method, Request, Response, Result};

/// A page of any site may read the answer. It is sent without the visitor's sign-in, and says the
/// same to everyone.
pub fn open(response: Response) -> Result<Response> {
    // Those of an answer from the one object can't be changed.
    let headers = Headers::from_iter(response.headers());
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set("Cross-Origin-Resource-Policy", "cross-origin")?;
    Ok(response.with_headers(headers))
}

/// What a browser asks first, before it sends a count.
pub fn may_ask() -> Result<Response> {
    let headers = Headers::new();
    headers.set("Access-Control-Allow-Methods", "GET, POST")?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Idempotency-Key",
    )?;
    headers.set("Access-Control-Max-Age", "86400")?;
    open(Response::empty()?.with_status(204).with_headers(headers))
}

/// One of our own, because the managed hosting turns the shared one off. Each instance has its own
/// there.
const CACHE: &str = "public";

/// The posts and pictures of a feed are asked once and then given to every visitor nearby, before
/// anything is counted against their network. Without the cache they are only asked more often.
pub async fn kept(request: Request, env: Env, ctx: &Context) -> Result<Response> {
    let is_kept = [feeds::ADDRESS, feeds::PICTURE_ADDRESS].contains(&&*request.path());
    let is_piece = request.headers().get("Range")?.is_some();
    if !is_kept || is_piece || request.method() != Method::Get {
        return crate::answer(request, env).await;
    }
    let cache = Cache::open(CACHE.to_owned()).await;
    let address = request.url()?.to_string();
    match cache.get(&address, false).await {
        Ok(Some(found)) => return Ok(found),
        Ok(None) => {}
        Err(fault) => worker::console_error!("not read from the cache: {fault}"),
    }
    let mut response = crate::answer(request, env).await?;
    let says = response.headers().get("Cache-Control")?.unwrap_or_default();
    if response.status_code() == 200 && says.starts_with("public") {
        let copy = response.cloned()?;
        ctx.wait_until(async move {
            if let Err(fault) = cache.put(address, copy).await {
                worker::console_error!("not kept: {fault}");
            }
        });
    }
    Ok(response)
}
