//! The addresses under `/api/move/`, from the new side to the old one.

use futures_util::StreamExt;
use jiff::Timestamp;
use openmind_app::action::Ask;
use openmind_app::moving::old::{self, World};
use openmind_app::sign_in::Caller;
use openmind_contract::moving::{
    MoveAsksOther, MoveBackup, MoveGiveOver, MoveLetGo, MoveLive, MoveStop, MoveTake,
};
use openmind_contract::problem::{Problem, ProblemCode};
use openmind_core::variable::Variable;
use openmind_platform::ambient::{IDS, WorkerClock};
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::{Clock as _, IdSource as _};
use openmind_ports::backups::BucketObject;
use openmind_store::repos::SqlStore;
use serde::de::DeserializeOwned;
use worker::{Env, Headers, Method, Request, Response, Result};

use crate::company_store::CompanyStore;
use crate::routes;
use crate::settings;
use crate::variables::Loaded;

pub const FOLDER: &str = "/api/move/";
pub const TAKE: &str = "/api/move/take";
pub const OTHER: &str = "/api/move/other";

struct Ctx<'a> {
    company: &'a CompanyStore,
    store: &'a SqlStore<DurableDatabase>,
    with: &'a Loaded,
    ask: &'a Ask<'a>,
    now: Timestamp,
}

fn bearer(request: &Request) -> Option<String> {
    let sent = request.headers().get("Authorization").ok().flatten()?;
    sent.strip_prefix("Bearer ").map(str::to_owned)
}

fn query(request: &Request, name: &str) -> Result<Option<String>> {
    let url = request.url()?;
    Ok(url
        .query_pairs()
        .find_map(|(key, value)| (key == name).then(|| value.into_owned())))
}

pub(crate) async fn body<T: DeserializeOwned>(request: &mut Request) -> Result<Option<T>> {
    let text = request.text().await?;
    if text.len() > routes::LONGEST_BODY {
        return Ok(None);
    }
    let text = if text.trim().is_empty() { "{}" } else { &text };
    Ok(serde_json::from_str(text).ok())
}

pub(crate) fn failed(stop: openmind_app::action::Stop) -> Result<Response> {
    match stop {
        openmind_app::action::Stop::Refused(refusal)
        | openmind_app::action::Stop::RefusedAndNoted(refusal) => {
            let status = refusal.code.status();
            let problem = Problem {
                code: refusal.code,
                status,
                params: refusal.params,
                fields: refusal.fields,
                reference: IDS.next("ref"),
            };
            routes::json(status, serde_json::to_string(&problem)?)
        }
        openmind_app::action::Stop::Db(fault) => {
            worker::console_error!("move: {fault}");
            routes::problem(ProblemCode::Unavailable)
        }
    }
}

fn json<T: serde::Serialize>(value: &T) -> Result<Response> {
    routes::json(200, serde_json::to_string(value)?)
}

fn world_of(env: &Env, with: &Loaded) -> World {
    World {
        release: settings::said(env, "RELEASE"),
        email_from: with
            .secrets
            .variables
            .get(Variable::EmailFrom)
            .map(|value| value.reveal().to_owned()),
        given: with.secrets.given.clone(),
        root_key_name: Some(with.secrets.root.name()),
    }
}

pub async fn answer(company: &CompanyStore, mut request: Request) -> Result<Response> {
    if settings::is_try_out(&company.env) || settings::for_tests(&company.env).is_some() {
        return routes::problem(ProblemCode::NotFound);
    }
    let Ok(store) = &company.store else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let Ok(with) = company.in_use.now(store).await else {
        return routes::problem(ProblemCode::Unavailable);
    };
    let now = WorkerClock.now();
    // An hour that is over asks the other side first. The other side's own question must not wait
    // for one of ours.
    if request.path() != OTHER
        && let Err(fault) = crate::standing::look(company, store, now).await
    {
        worker::console_error!("moving: {fault}");
        return routes::problem(ProblemCode::Unavailable);
    }
    let origin = request.url()?.origin().ascii_serialization();
    let ask = with.ask(&Caller::VISITOR, now, &origin);
    let ctx = Ctx {
        company,
        store,
        with: &with,
        ask: &ask,
        now,
    };
    route(&ctx, &mut request).await
}

async fn route(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    if request.method() == Method::Get {
        route_get(ctx, request).await
    } else if request.method() == Method::Post {
        route_post(ctx, request).await
    } else {
        routes::problem(ProblemCode::NotFound)
    }
}

async fn route_get(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let path = request.path();
    let what = path.strip_prefix(FOLDER).unwrap_or_default();
    match what {
        "state" => state(ctx, request),
        "names" => names(ctx, request).await,
        "object" => object(ctx, request).await,
        _ => routes::problem(ProblemCode::NotFound),
    }
}

async fn route_post(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let path = request.path();
    let what = path.strip_prefix(FOLDER).unwrap_or_default();
    match what {
        "take" => take(ctx, request).await,
        "backup" => backup(ctx, request).await,
        "stop-work" => stop_work(ctx, request).await,
        "let-go" => let_go(ctx, request).await,
        "give-over" => give_over(ctx, request).await,
        "live" => live(ctx, request).await,
        "other" => other(ctx, request).await,
        _ => routes::problem(ProblemCode::NotFound),
    }
}

async fn take(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(asked) = body::<MoveTake>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    match old::take(ctx.store, &asked, ctx.ask) {
        Ok(taken) => {
            // The owners are told at once.
            ctx.company.wake_for_next(ctx.store, ctx.with).await?;
            json(&taken)
        }
        Err(stop) => failed(stop),
    }
}

async fn backup(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    if body::<MoveBackup>(request).await?.is_none() {
        return routes::problem(ProblemCode::NotFound);
    }
    match old::backup(ctx.store, &claim, ctx.now) {
        Ok(asked) => {
            ctx.company.wake_for_next(ctx.store, ctx.with).await?;
            routes::json(202, serde_json::to_string(&asked)?)
        }
        Err(stop) => failed(stop),
    }
}

fn state(ctx: &Ctx<'_>, request: &Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    let world = world_of(&ctx.company.env, ctx.with);
    let active = u64::from(ctx.company.running.get());
    match old::state(ctx.store, &claim, &world, active, ctx.now) {
        Ok(shown) => json(&shown),
        Err(stop) => failed(stop),
    }
}

async fn names(ctx: &Ctx<'_>, request: &Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    let cursor = query(request, "cursor")?;
    let bucket = ctx.company.archive();
    match old::names(bucket, ctx.store, &claim, cursor.as_deref(), ctx.now).await {
        Ok(names) => json(&names),
        Err(stop) => failed(stop),
    }
}

async fn object(ctx: &Ctx<'_>, request: &Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    let Some(name) = query(request, "name")? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let bucket = ctx.company.archive();
    match old::object(bucket, ctx.store, &claim, &name, ctx.now).await {
        Ok(found) => stream_object(found),
        Err(stop) => failed(stop),
    }
}

async fn stop_work(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    let Some(stop) = body::<MoveStop>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    match old::stop_work(ctx.store, &claim, &stop, ctx.now) {
        Ok(stopped) => {
            ctx.company.close_sockets();
            ctx.company.wake_for_stop(ctx.store, stopped.until).await?;
            json(&stopped)
        }
        Err(stop) => failed(stop),
    }
}

async fn let_go(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    let Some(asked) = body::<MoveLetGo>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    match old::let_go(ctx.store, &claim, &asked.number, ctx.now) {
        Ok(()) => {
            ctx.company.wake_soon().await?;
            json(&openmind_contract::me::Done {})
        }
        Err(stop) => failed(stop),
    }
}

async fn give_over(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    let Some(asked) = body::<MoveGiveOver>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    match old::give_over(ctx.store, &claim, &asked, ctx.now) {
        Ok(given) => json(&given),
        Err(stop) => failed(stop),
    }
}

async fn live(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(claim) = bearer(request) else {
        return routes::problem(ProblemCode::NotFound);
    };
    if body::<MoveLive>(request).await?.is_none() {
        return routes::problem(ProblemCode::NotFound);
    }
    match old::live(ctx.store, &claim, ctx.now) {
        Ok(()) => json(&openmind_contract::me::Done {}),
        Err(stop) => failed(stop),
    }
}

async fn other(ctx: &Ctx<'_>, request: &mut Request) -> Result<Response> {
    let Some(asked) = body::<MoveAsksOther>(request).await? else {
        return routes::problem(ProblemCode::NotFound);
    };
    let root = &ctx.with.secrets.root;
    let own = request.url()?.origin().ascii_serialization();
    match old::other(ctx.store, (root, &own), &asked, ctx.now) {
        Ok(answer) => json(&answer),
        Err(stop) => failed(stop),
    }
}

fn stream_object(found: BucketObject) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "application/octet-stream")?;
    headers.set("Cache-Control", "no-store")?;
    headers.set("ETag", &found.etag)?;
    let stream = found
        .bytes
        .map(|chunk| chunk.map_err(|fault| worker::Error::RustError(fault.to_string())));
    Ok(Response::from_stream(stream)?.with_headers(headers))
}
