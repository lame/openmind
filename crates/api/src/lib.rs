//! The Worker: requests in, actions of `openmind-app`, answers out.

mod caller;
mod company_store;
mod routes;
mod settings;

use openmind_app::marketing::links::FOLDER;
use openmind_contract::problem::ProblemCode;
use worker::{Context, Env, Method, Request, Response, Result, event};

/// The name of a company's one object.
const COMPANY: &str = "company";

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = request.path();
    if !is_ours(&path) {
        return routes::problem(ProblemCode::NotFound);
    }
    // Refused here by what it says of itself, so a large body never reaches the one object.
    let length = request.headers().get("Content-Length")?;
    let length = length.and_then(|length| length.parse::<usize>().ok());
    if length.is_some_and(|length| length > routes::longest_body(&path)) {
        return routes::problem(ProblemCode::TooLarge);
    }
    if let Some(limit) = limit_for(&request.method(), &path)
        && !within_limit(&request, &env, limit).await?
    {
        return routes::problem(ProblemCode::TooManyRequests);
    }
    if path == "/api/v1/auth/outside/return" && request.method() == Method::Post {
        return routes::come_back(request).await;
    }
    env.durable_object("COMPANY_STORE")?
        .get_by_name(COMPANY)?
        .fetch_with_request(request)
        .await
}

/// The rest is the web app, which the platform serves by itself.
fn is_ours(path: &str) -> bool {
    path.starts_with("/api/") || path == "/mcp" || path.starts_with(FOLDER)
}

/// The limit for what anyone may ask without signing in.
fn limit_for(method: &Method, path: &str) -> Option<&'static str> {
    // Reading a list there gives nothing to guess, and the account page does it often.
    let is_try = *method == Method::Post;
    if is_try && (path.starts_with("/api/v1/auth/") || path == "/api/v1/set-up") {
        Some("SIGN_IN_LIMIT")
    } else if path.starts_with("/api/v1/public/") || path.starts_with(FOLDER) {
        Some("PUBLIC_LIMIT")
    } else {
        None
    }
}

/// Whoever guesses codes or floods the counts from one network is stopped here, before the one
/// object has any work.
async fn within_limit(request: &Request, env: &Env, limit: &str) -> Result<bool> {
    let network = request.headers().get("CF-Connecting-IP")?;
    let limit = env.rate_limiter(limit)?;
    let outcome = limit.limit(network.unwrap_or_default()).await?;
    Ok(outcome.success)
}
