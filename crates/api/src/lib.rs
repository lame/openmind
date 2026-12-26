//! The Worker: requests in, actions of `openmind-app`, answers out.

mod caller;
mod company_store;
mod routes;
mod settings;

use openmind_contract::problem::ProblemCode;
use worker::{Context, Env, Method, Request, Response, Result, event};

/// The name of a company's one object.
const COMPANY: &str = "company";

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = request.path();
    if !path.starts_with("/api/") && path != "/mcp" {
        return routes::problem(ProblemCode::NotFound);
    }
    // Refused here by what it says of itself, so a large body never reaches the one object.
    let length = request.headers().get("Content-Length")?;
    let length = length.and_then(|length| length.parse::<usize>().ok());
    if length.is_some_and(|length| length > routes::LONGEST_BODY) {
        return routes::problem(ProblemCode::TooLarge);
    }
    let signs_in = path.starts_with("/api/v1/auth/") || path == "/api/v1/set-up";
    if signs_in && !within_limit(&request, &env).await? {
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

/// Whoever guesses codes from one network is stopped here, before the one object has any work.
async fn within_limit(request: &Request, env: &Env) -> Result<bool> {
    let network = request.headers().get("CF-Connecting-IP")?;
    let limit = env.rate_limiter("SIGN_IN_LIMIT")?;
    let outcome = limit.limit(network.unwrap_or_default()).await?;
    Ok(outcome.success)
}
