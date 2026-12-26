//! The Worker: requests in, actions of `openmind-app`, answers out.

mod company_store;
mod routes;

use openmind_contract::problem::ProblemCode;
use worker::{Context, Env, Request, Response, Result, event};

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
    env.durable_object("COMPANY_STORE")?
        .get_by_name(COMPANY)?
        .fetch_with_request(request)
        .await
}
