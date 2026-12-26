//! A Worker that only tests use. It runs the database suite on the Durable Object, and shows how
//! the platform behaves where the design depends on it.

mod actions;
mod outbound;
mod platform;
mod suite;

use worker::{Context, Env, Request, Response, Result, event};

/// `/call?...` calls out. `/<binding>/<name of the object>/<what to do>`: passes the request to that object.
#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = request.path();
    if path == "/call" {
        return outbound::call(&request).await;
    }
    let mut parts = path.split('/').skip(1);
    let (Some(binding), Some(name)) = (parts.next(), parts.next()) else {
        return Response::error("no such object", 404);
    };
    env.durable_object(binding)?
        .get_by_name(name)?
        .fetch_with_request(request)
        .await
}
