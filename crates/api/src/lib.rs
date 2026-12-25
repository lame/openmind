//! The Worker: routes in, rules from `openmind-core`, answers out.

use worker::{Context, Env, Request, Response, Result, Router, event};

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    Router::new()
        .get("/api/health", |_, _| Response::ok("ok"))
        .run(request, env)
        .await
}
