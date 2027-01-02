//! The Worker: requests in, actions of `openmind-app`, answers out.

mod breath;
mod caller;
mod company_store;
mod connection;
mod files;
mod forward;
mod ledger;
mod ledger_door;
mod made_up_cards;
mod move_door;
mod moving;
mod one_at_a_time;
mod pause;
mod public;
mod records;
mod reports_copy;
mod routes;
mod settings;
mod standing;
mod telemetry;
mod trial_restore;
mod trouble;
mod upkeep;
mod variables;

use openmind_app::action::{Command, Query};
use openmind_app::checkout::{box_page, news};
use openmind_app::flags::counting::COUNTS;
use openmind_app::flags::rules::GetFlagRules;
use openmind_app::flags::triggers::PULLED_AT;
use openmind_app::marketing::email_pictures;
use openmind_app::marketing::links::FOLDER;
use openmind_app::marketing::sending::{STOP_AT_ONCE, STOP_PAGE};
use openmind_app::online::guests::ListWebinars;
use openmind_app::sign_in::openid::server;
use openmind_app::variables::FOR_TEST;
use openmind_contract::desk_computers::StayAtDesk;
use openmind_contract::older_browsers::NoteBrowser;
use openmind_contract::online::SignUpForWebinar;
use openmind_contract::problem::ProblemCode;
use openmind_core::consent::read_stop_token;
use openmind_core::keys::token_hash;
use openmind_core::mail_page::read_picture_token;
use openmind_core::network::{household, household_of};
use openmind_core::site_key::read_site_key;
use openmind_platform::ambient::WorkerClock;
use openmind_ports::ambient::Clock as _;
use worker::{Context, Env, Headers, Method, Request, Response, Result, event};

use crate::telemetry::{Asked, Telemetry, taken_over, watched};

/// The name of a company's one object.
const COMPANY: &str = "company";

/// What any website may ask, from any address. Nothing here depends on who is signed in.
const PUBLIC: &str = "/api/v1/public/";

#[event(fetch)]
async fn fetch(request: Request, env: Env, ctx: Context) -> Result<Response> {
    let Some(telemetry) = Telemetry::of(&env) else {
        return open(request, env, &ctx).await;
    };
    let asked = Asked::of(&request);
    watched((telemetry, &ctx), asked, open(request, env, &ctx)).await
}

async fn open(request: Request, env: Env, ctx: &Context) -> Result<Response> {
    if !request.path().starts_with(PUBLIC) {
        return answer(request, env).await;
    }
    if request.method() == Method::Options {
        return public::may_ask();
    }
    public::open(public::kept(request, env, ctx).await?)
}

async fn answer(request: Request, env: Env) -> Result<Response> {
    let path = request.path();
    let origin = request.url()?.origin().ascii_serialization();
    if let Some(about) = routes::about_us(&path, &origin) {
        return about;
    }
    if let Some(token) = path.strip_prefix(STOP_AT_ONCE) {
        return stop_marketing(token, request, &env).await;
    }
    if !is_ours(&path) {
        return routes::problem(ProblemCode::NotFound);
    }
    // Refused here by what it says of itself, so a large body never reaches the one object.
    let length = request.headers().get("Content-Length")?;
    let length = length.and_then(|length| length.parse::<usize>().ok());
    if length.is_some_and(|length| length > routes::longest_body(&path)) {
        return public::refused(&request, routes::problem(ProblemCode::TooLarge)?);
    }
    let is_picture = is_email_picture(&request, &env)?;
    if !is_picture && let Some(refusal) = stopped(&request, &env, &origin).await? {
        return public::refused(&request, refusal);
    }
    if path == "/api/v1/auth/outside/return" && request.method() == Method::Post {
        return routes::come_back(request).await;
    }
    if path == box_page::PAGE {
        return payment_box(request, &env, &origin).await;
    }
    let response = ask_object(request, &env).await?;
    cache_missing_picture(response, is_picture)
}

/// The only way to the company's object.
async fn ask_object(request: Request, env: &Env) -> Result<Response> {
    let objects = env.durable_object("COMPANY_STORE")?;
    let object = match settings::near(env) {
        Ok(Some(place)) => objects.get_by_name_with_location_hint(COMPANY, place)?,
        Ok(None) => objects.get_by_name(COMPANY)?,
        Err(settings::NoSuchRegion) => {
            let why = "the variable NEAR is no region. docs/guide/host-it-yourself.md lists them";
            crate::trouble::log_platform("no database is made", &why);
            return routes::problem(ProblemCode::Unavailable);
        }
    };
    taken_over(object.fetch_with_request(request).await)
}

/// A picture that is not shown any more may be kept for a short time, as one that is shown is.
fn cache_missing_picture(response: Response, is_picture: bool) -> Result<Response> {
    if !is_picture || response.status_code() != 404 {
        return Ok(response);
    }
    // Those of an answer from the one object can't be changed.
    let headers = Headers::from_iter(response.headers());
    headers.set("Cache-Control", "public, max-age=60, s-maxage=300")?;
    Ok(response.with_headers(headers))
}

/// The page is a file of the web app. The one object knows which websites may show it.
async fn payment_box(request: Request, env: &Env, origin: &str) -> Result<Response> {
    if request.method() != Method::Get {
        return routes::problem(ProblemCode::NotFound);
    }
    let rules = ask_object(request, env).await?;
    if rules.status_code() != 200 {
        return Ok(rules);
    }
    if rules.headers().get("X-Openmind-Box-Rules")?.is_none() {
        return Ok(rules);
    }
    let kept = Headers::from_iter(rules.headers());
    kept.delete("X-Openmind-Box-Rules")?;
    let page = env.assets("ASSETS")?;
    let page = page.fetch(format!("{origin}/pay-box"), None).await?;
    Ok(page.with_headers(kept))
}

/// The button of an email program to stop our emails. A person who opens the same link gets the page
/// that asks first, because some programs open every link to look at it.
///
/// Many of these come from the few addresses of a large email service, so there is no limit. Only a
/// link that we made ourselves gets through to the one object.
async fn stop_marketing(token: &str, request: Request, env: &Env) -> Result<Response> {
    if request.method() != Method::Post {
        return routes::lead_to(&format!("{STOP_PAGE}{token}"));
    }
    let is_ours = settings::root(env).is_some_and(|root| read_stop_token(&root, token).is_some());
    if !is_ours {
        return routes::problem(ProblemCode::NotFound);
    }
    ask_object(request, env).await
}

/// Many readers of one email load its pictures from the few addresses of an email service, so the
/// limit of one network must not count them. Only a picture whose address we made skips it.
fn is_email_picture(request: &Request, env: &Env) -> Result<bool> {
    if request.method() != Method::Get {
        return Ok(false);
    }
    let url = request.url()?;
    if url.query().is_some() || request.headers().get("Range")?.is_some() {
        return Ok(false);
    }
    let path = request.path();
    let token = path.strip_prefix(email_pictures::ADDRESS);
    let root = settings::root(env);
    let is_ours = token
        .is_some_and(|token| root.is_some_and(|root| read_picture_token(&root, token).is_some()));
    Ok(is_ours)
}

/// The rest is the web app, which the platform serves by itself.
fn is_ours(path: &str) -> bool {
    [box_page::PAGE, "/mcp"].contains(&path)
        || [
            "/api/",
            "/oauth/",
            "/oidc/",
            FOLDER,
            PULLED_AT,
            news::FOLDER,
        ]
        .iter()
        .any(|start| path.starts_with(start))
}

/// What is stopped here, before the one object has any work: whoever guesses codes or floods the
/// counts from one network, and a program that calls too often or without a token.
async fn stopped(request: &Request, env: &Env, origin: &str) -> Result<Option<Response>> {
    let path = request.path();
    let token = request.headers().get("Authorization")?;
    if path == "/mcp" && request.method() == Method::Post && token.is_none() {
        return routes::sign_in_first(origin, false).map(Some);
    }
    if path == server::USER_INFO && token.is_none() {
        return routes::no_info(None).map(Some);
    }
    let refusal = if [server::TOKEN, server::REVOKE].contains(&path.as_str()) {
        over_as_server(request, env).await?
    } else if let Some(limit) = limit_for(&request.method(), &path) {
        over(request, env, limit).await?
    } else if let Some(token) = token {
        // Programs count by their token. A move copies many files, so it counts as a server does.
        let hash = token_hash(&token);
        let is_within = if path.starts_with(moving::FOLDER) {
            within(env, "SERVER_LIMIT", format!("move {hash}")).await?
        } else {
            within(env, "PROGRAM_LIMIT", hash).await?
        };
        (!is_within).then_some(ProblemCode::TooManyRequests)
    } else {
        None
    };
    refusal.map(routes::problem).transpose()
}

/// Counts whoever asks, and says why they have to stop.
async fn over(request: &Request, env: &Env, limit: &str) -> Result<Option<ProblemCode>> {
    let is_within = match server_of(request, env)? {
        Server::Is { key, visitor } => {
            let whole = if limit == GUESSES {
                "SERVER_GUESS_LIMIT"
            } else {
                "SERVER_LIMIT"
            };
            // First the visitor, so that one of them can't use up what is for all.
            within(env, limit, visitor).await? && within(env, whole, key).await?
        }
        // It asks for no visitor, and others behind the same address may not use this up.
        Server::ForItself { key } => within(env, "SERVER_LIMIT", format!("{key} rules")).await?,
        Server::SaysNoVisitor => return Ok(Some(ProblemCode::UnreadableRequest)),
        Server::IsNot => {
            let root = settings::root(env);
            let network = caller::network(request, root.as_ref(), WorkerClock.now())?;
            within(env, limit, household_of(&network)).await?
        }
    };
    Ok((!is_within).then_some(ProblemCode::TooManyRequests))
}

/// Many websites have their servers behind the same few addresses. So one that shows a key of ours is
/// counted by that. Whoever opens the website's own address to come back to makes it ask us, so what
/// is for it is large, and the website has to count those itself.
async fn over_as_server(request: &Request, env: &Env) -> Result<Option<ProblemCode>> {
    // A body that does not say how long it is could be of any length.
    let form = if request.headers().has("Content-Length")? {
        request.clone()?.text().await?
    } else {
        String::new()
    };
    let authorization = request.headers().get("Authorization")?;
    let shown = server::shown_key(server::Sent {
        authorization: authorization.as_deref(),
        form: &form,
    });
    let known = shown.zip(settings::root(env));
    let known = known.and_then(|(key, root)| read_site_key(&root, key.reveal(), WorkerClock.now()));
    let is_within = if let Some(facts) = known {
        // A name of its own, so that nobody who asks for codes on the website's page stops those
        // who come back from ours.
        within(env, "SERVER_LIMIT", format!("{} openid", facts.id)).await?
    } else {
        let network = request.headers().get("CF-Connecting-IP")?;
        within(env, GUESSES, household_of(&network.unwrap_or_default())).await?
    };
    Ok((!is_within).then_some(ProblemCode::TooManyRequests))
}

/// Whether the server of a website asks.
enum Server {
    IsNot,
    Is {
        key: String,
        visitor: String,
    },
    ForItself {
        key: String,
    },
    /// Then all of its visitors would count as one, and nobody would know why they are slowed down.
    SaysNoVisitor,
}

/// Where a key counts. The one object looks at it too, at each of these, so one that was ended is
/// refused there.
const FOR_SERVERS: [&str; 4] = [
    "/api/v1/sites/session/",
    "/api/v1/checkout/start",
    FLAGS,
    RULES,
];
const RULES: &str = GetFlagRules::FACTS.path;

fn server_of(request: &Request, env: &Env) -> Result<Server> {
    let path = request.path();
    if !FOR_SERVERS
        .iter()
        .chain(&COUNTS)
        .any(|start| path.starts_with(start))
    {
        return Ok(Server::IsNot);
    }
    let key = caller::site_key(request)?.zip(settings::root(env));
    let known = key.and_then(|(key, root)| read_site_key(&root, &key, WorkerClock.now()));
    let Some(facts) = known else {
        return Ok(Server::IsNot);
    };
    let key = facts.id.to_string();
    if path == RULES {
        return Ok(Server::ForItself { key });
    }
    Ok(
        caller::visitor(request)?.map_or(Server::SaysNoVisitor, |visitor| Server::Is {
            visitor: format!("{} {}", facts.id, household(visitor)),
            key,
        }),
    )
}

/// Each new tab on a website asks this once, and there is nothing to guess.
const STAYS: &str = "/api/v1/sites/session/renew";
const LEAVES: &str = "/api/v1/sites/session/end";

/// Each page view asks this, and reads the rules of the flags.
const FLAGS: &str = "/api/v1/flags/evaluate";
/// Each view of the page to sign in asks this.
const PASSKEY_START: &str = "/api/v1/auth/passkey/start";

/// Whoever waits at the door of a live room asks again and again, without signing in.
const LIVE: &str = "/api/v1/live/";
const VIDEOS: &str = "/api/v1/videos";

/// For whoever may be guessing.
const GUESSES: &str = "SIGN_IN_LIMIT";

/// The limit of one network, for what anyone may ask without signing in.
fn limit_for(method: &Method, path: &str) -> Option<&'static str> {
    if guesses(path, method) {
        Some(GUESSES)
    } else if *method == Method::Options {
        // Only browsers ask first, and each page a few times.
        Some("PUBLIC_LIMIT")
    } else if path == moving::TAKE
        || path == moving::OTHER
        || [
            PUBLIC,
            FOLDER,
            PULLED_AT,
            news::FOLDER,
            STAYS,
            LEAVES,
            FLAGS,
            RULES,
            FOR_TEST,
            // Each guess of its key reads the bucket.
            upkeep::FOLDER,
            PASSKEY_START,
            NoteBrowser::FACTS.path,
            box_page::PAGE,
            ListWebinars::FACTS.path,
            // Each address to watch one can cost a call to Cloudflare.
            VIDEOS,
            LIVE,
        ]
        .iter()
        .chain(&COUNTS)
        .any(|start| path.starts_with(start))
    {
        Some("PUBLIC_LIMIT")
    } else {
        None
    }
}

/// Whoever buys may try discount codes, and codes of gift cards.
///
/// Reading a list of the account page gives nothing to guess, and the page does it often. Reading
/// what a program asks, or allowing it, makes us call its site. Asking for a passkey gives nothing to
/// guess either, and the page to sign in does it by itself, as a computer at the front desk does each
/// minute while someone is there.
fn guesses(path: &str, method: &Method) -> bool {
    const ASKS: [&str; 2] = ["/api/v1/agents/asked", "/api/v1/agents/allow"];
    const TRIES: [&str; 8] = [
        // Each writes to an address that somebody typed.
        SignUpForWebinar::FACTS.path,
        "/api/v1/checkout/box/pay",
        "/api/v1/sites/session/start",
        "/api/v1/sites/session/finish",
        "/api/v1/checkout/start",
        "/api/v1/gift-cards/use",
        "/api/v1/desk/gift-card/use",
        "/api/v1/set-up",
    ];
    const FOLDERS: [&str; 2] = ["/api/v1/auth/", "/oauth/"];
    if path == PASSKEY_START || path == StayAtDesk::FACTS.path {
        return false;
    }
    let is_try = TRIES.contains(&path) || FOLDERS.iter().any(|start| path.starts_with(start));
    ASKS.contains(&path) || *method == Method::Post && is_try
}

async fn within(env: &Env, limit: &str, whose: String) -> Result<bool> {
    Ok(env.rate_limiter(limit)?.limit(whose).await?.success)
}
