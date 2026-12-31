//! The control plane Worker: operators' calls go to the control object, and the cron sweeps it.

mod asked;
mod calls;
mod code;
mod extra;
mod ports;
mod reply;
mod room;
mod settings;
mod sweep;

use openmind_core::network::household_of;
use worker::{
    Context, Env, Method, Request, Response, Result, ScheduleContext, ScheduledEvent, event,
};

use crate::settings::Settings;

const CONTROL_ROOM: &str = "CONTROL_ROOM";
const CONTROL: &str = "control";
const OPERATOR_LIMIT: &str = "OPERATOR_LIMIT";
pub(crate) const DIRECTORY: &str = "DIRECTORY";
pub(crate) const RELEASES: &str = "RELEASES";
pub(crate) const DISPATCH: &str = "DISPATCH";

#[event(fetch)]
async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
    if let Err(name) = Settings::read(&env) {
        worker::console_error!("missing setting: {name}");
        return reply::unavailable();
    }
    let Ok(limit) = env.rate_limiter(OPERATOR_LIMIT) else {
        worker::console_error!("missing setting: {OPERATOR_LIMIT}");
        return reply::unavailable();
    };
    let network = request
        .headers()
        .get("CF-Connecting-IP")?
        .unwrap_or_default();
    let allowed = limit.limit(household_of(&network)).await?.success;
    if !allowed {
        return reply::too_many();
    }
    if !request.path().starts_with("/v1/") {
        return reply::not_found();
    }
    let Ok(room) = env.durable_object(CONTROL_ROOM) else {
        worker::console_error!("missing setting: {CONTROL_ROOM}");
        return reply::unavailable();
    };
    room.get_by_name(CONTROL)?.fetch_with_request(request).await
}

#[event(scheduled)]
async fn scheduled(_event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    if let Err(name) = Settings::read(&env) {
        worker::console_error!("missing setting: {name}");
        return;
    }
    let Ok(room) = env.durable_object(CONTROL_ROOM) else {
        worker::console_error!("missing setting: {CONTROL_ROOM}");
        return;
    };
    let Ok(stub) = room.get_by_name(CONTROL) else {
        worker::console_error!("sweep: the control object is missing");
        return;
    };
    let Ok(request) = Request::new("https://control.internal/sweep", Method::Post) else {
        worker::console_error!("sweep: the request could not be made");
        return;
    };
    if let Err(fault) = stub.fetch_with_request(request).await {
        worker::console_error!("sweep: {fault}");
    }
}
