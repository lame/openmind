//! The Worker: routes in, rules from `openmind-core`, answers out.

mod ambient;
mod company_store;
mod database;

use worker::{Context, Env, Request, Response, Result, Router, event};

/// The name of a company's one object.
const COMPANY: &str = "company";

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    Router::new()
        .get_async("/api/health", |request, context| async move {
            let store = context.durable_object("COMPANY_STORE")?;
            store
                .get_by_name(COMPANY)?
                .fetch_with_request(request)
                .await
        })
        .run(request, env)
        .await
}
