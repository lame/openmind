//! From a request to an action of `openmind-app`, and back.

use crate::breath;
use crate::caller::cookies;
use crate::made_up_cards::MadeUpCards;
use crate::settings;
use openmind_adapters::amazon::{self, news::Heard};
use openmind_adapters::resend;
use openmind_app::action::Ask;
use openmind_app::actions::{Failed, Input, Kind, Outcome, Sent, find};
use openmind_app::agents::oauth;
use openmind_app::before::{Services, before};
use openmind_app::checkout::box_page;
use openmind_app::checkout::news::{News, hear_news};
use openmind_app::consents;
use openmind_app::flags::triggers;
use openmind_app::forms::scans;
use openmind_app::imports::answers::{self, News as AnswerNews};
use openmind_app::imports::files;
use openmind_app::imports::heard;
use openmind_app::marketing::{clips, feeds, links, media, returned, small};
use openmind_app::mcp;
use openmind_app::pieces::{AT_ONCE, Pieces};
use openmind_app::run::{check_page, failed};
use openmind_app::sign_in::openid::server;
use openmind_app::texts::mine::hear_answer;
use openmind_app::try_out;
use openmind_app::try_out::fill::{NotFilled, fill};
use openmind_contract::problem::{Param, Problem, ProblemCode};
use openmind_contract::try_out::{BankAnswer, CardTyped, CardTypedIn, TypedInNow};
use openmind_core::access::Actor;
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_made_up::stripe::{LANDS_AFTER, TypedIn};
use openmind_platform::ambient::{IDS, WorkerClock};
use openmind_ports::ambient::{Clock, IdSource};
use openmind_ports::apart::AsksCopy;
use openmind_ports::database::DbFault;
use openmind_ports::messages::{MailNews, SignedNews};
use openmind_ports::old_system::OldSystems;
use openmind_ports::payments::PaymentAccounts;
use openmind_ports::repos::Store;
use worker::{Env, FormEntry, Headers, Method, Request, Response, Result};

/// No form or command is longer. Files take another way.
pub const LONGEST_BODY: usize = 256 * 1024;

pub fn longest_body(path: &str) -> usize {
    match path {
        media::ADDRESS => media::LARGEST_PICTURE,
        small::ADDRESS => small::LARGEST,
        scans::ADDRESS => scans::LARGEST,
        files::PART_ADDRESS => usize::try_from(files::PART.get()).unwrap_or(LONGEST_BODY),
        clips::PART_ADDRESS => usize::try_from(clips::PART.get()).unwrap_or(LONGEST_BODY),
        _ => LONGEST_BODY,
    }
}

/// Runs the action a request names.
pub async fn act(
    store: &dyn Store,
    services: Services<'_>,
    (ask, copy): (&Ask<'_>, Option<&dyn AsksCopy>),
    mut request: Request,
) -> Result<Response> {
    let kind = if request.method() == Method::Post {
        Kind::Command
    } else {
        Kind::Query
    };
    let known = matches!(request.method(), Method::Get | Method::Post);
    let Some(action) = find(kind, &request.path()).filter(|_| known) else {
        return problem(ProblemCode::NotFound);
    };
    if let Err(stop) = check_page(ask, &action.facts) {
        // Before anything is asked of another service for it.
        return respond(Err(failed(stop, ask)));
    }
    let input = match action.kind {
        Kind::Query => request.url()?.query().unwrap_or_default().to_owned(),
        Kind::Command => request.text().await?,
    };
    if input.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let said = match before(services, store, ask, (action.facts.path, &input)).await {
        Ok(said) => said,
        Err(failed) => return respond(Err(failed)),
    };
    let ask = Ask {
        outside: said.as_ref(),
        ..*ask
    };
    let idempotency_key = request.headers().get("Idempotency-Key")?;
    let sent = Sent {
        input: match action.kind {
            Kind::Query => Input::Pairs(&input),
            Kind::Command => Input::Json(&input),
        },
        idempotency_key: idempotency_key.as_deref(),
    };
    let outcome = in_pieces(&ask, copy, |ask| (action.run)(store, ask, sent)).await;
    let may_be_kept = action.facts.path == feeds::ADDRESS && outcome.is_ok();
    let response = respond(outcome)?;
    if may_be_kept {
        // Long enough for a busy page, and short enough to hide a post in time. A browser may get it
        // at the end of our five minutes, so it keeps it for less.
        let keep = "public, max-age=60, s-maxage=300";
        response.headers().set("Cache-Control", keep)?;
    }
    Ok(response)
}

/// Asks again until everything is read, and lets others in between. A change is made at once.
async fn in_pieces<T>(
    ask: &Ask<'_>,
    copy: Option<&dyn AsksCopy>,
    work: impl Fn(&Ask<'_>) -> T,
) -> T {
    let pieces = match copy {
        Some(_) => Pieces::beside_a_copy(AT_ONCE),
        None => Pieces::default(),
    };
    let ask = Ask {
        pieces: Some(&pieces),
        ..*ask
    };
    let mut since = WorkerClock.now();
    loop {
        let answer = work(&ask);
        if !pieces.go_on() {
            return answer;
        }
        // Others had their turn while the copy counted.
        since = if pieces.ask_copy(copy).await {
            WorkerClock.now()
        } else {
            breath::take(since).await
        };
    }
}

/// The addresses at which a program learns how to sign in. `None` if it is another one.
pub fn about_us(path: &str, origin: &str) -> Option<Result<Response>> {
    let about = match path {
        "/.well-known/oauth-protected-resource" | "/.well-known/oauth-protected-resource/mcp" => {
            oauth::about_resource(origin)
        }
        "/.well-known/oauth-authorization-server" => oauth::about_server(origin),
        _ => server::about(path, origin)?,
    };
    Some(json(200, about.to_string()))
}

/// The two addresses of OAuth that a program calls by itself.
async fn oauth(store: &dyn Store, ask: &Ask<'_>, mut request: Request) -> Result<Response> {
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let form = request.text().await?;
    if form.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let reply = match request.path().as_str() {
        "/oauth/token" => oauth::give_token(store, ask, &form),
        "/oauth/revoke" => oauth::take_back(store, ask, &form),
        _ => return problem(ProblemCode::NotFound),
    };
    match reply {
        Ok(reply) => json(reply.status, reply.body.to_string()),
        Err(fault) => {
            crate::trouble::log("oauth", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Who asks in the form of a standard, and not in that of our API.
#[derive(Clone, Copy)]
pub enum ByForm {
    Program,
    Website,
}

pub fn by_form(path: &str) -> Option<ByForm> {
    if path.starts_with("/oauth/") {
        Some(ByForm::Program)
    } else {
        path.starts_with("/oidc/").then_some(ByForm::Website)
    }
}

pub async fn with_form(
    by: ByForm,
    store: &dyn Store,
    ask: &Ask<'_>,
    request: Request,
) -> Result<Response> {
    match by {
        ByForm::Program => oauth(store, ask, request).await,
        ByForm::Website => openid(store, ask, request).await,
    }
}

/// What the server of a website asks when someone signs in there (`OpenID` Connect).
async fn openid(store: &dyn Store, ask: &Ask<'_>, mut request: Request) -> Result<Response> {
    let path = request.path();
    let authorization = request.headers().get("Authorization")?;
    if path == server::USER_INFO {
        let bearer = authorization
            .as_deref()
            .and_then(|sent| sent.strip_prefix("Bearer "));
        return match server::user_info(store, ask, bearer.unwrap_or_default()) {
            Ok(Ok(claims)) => json(200, claims.to_string()),
            Ok(Err(why)) => no_info(Some(why)),
            Err(fault) => openid_fault(&fault),
        };
    }
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let form = request.text().await?;
    if form.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let sent = server::Sent {
        authorization: authorization.as_deref(),
        form: &form,
    };
    let reply = match path.as_str() {
        server::TOKEN => server::give_token(store, ask, sent),
        server::REVOKE => server::take_back(store, ask, sent),
        _ => return problem(ProblemCode::NotFound),
    };
    match reply {
        Ok(reply) => {
            let response = json(reply.status, reply.body.to_string())?;
            if reply.status == 401 {
                let how = "Basic realm=\"openmind\"";
                response.headers().set("WWW-Authenticate", how)?;
            }
            Ok(response)
        }
        Err(fault) => openid_fault(&fault),
    }
}

fn openid_fault(fault: &DbFault) -> Result<Response> {
    crate::trouble::log("openid", fault);
    problem(ProblemCode::Unavailable)
}

/// `None`: no token came along.
pub fn no_info(why: Option<server::NoInfo>) -> Result<Response> {
    let (status, word) = match why {
        None => (401, None),
        Some(server::NoInfo::InvalidToken) => (401, Some("invalid_token")),
        Some(server::NoInfo::InsufficientScope) => (403, Some("insufficient_scope")),
    };
    let response = json(status, serde_json::json!({ "error": word }).to_string())?;
    let error = word.map(|word| format!(" error=\"{word}\""));
    let how = format!("Bearer{}", error.unwrap_or_default());
    response.headers().set("WWW-Authenticate", &how)?;
    Ok(response)
}

/// Tells a program without a good token where to get one (RFC 9728, 5.1).
pub fn sign_in_first(origin: &str, brought_one: bool) -> Result<Response> {
    let response = problem(ProblemCode::NeedsSignIn)?;
    let about = format!("{origin}/.well-known/oauth-protected-resource/mcp");
    let error = if brought_one {
        "error=\"invalid_token\", "
    } else {
        ""
    };
    let challenge = format!("Bearer {error}resource_metadata=\"{about}\"");
    response.headers().set("WWW-Authenticate", &challenge)?;
    Ok(response)
}

/// Answers an agent. A page of another site may not speak to it with the reader's browser.
pub async fn agent(
    store: &dyn Store,
    (ask, copy): (&Ask<'_>, Option<&dyn AsksCopy>),
    mut request: Request,
) -> Result<Response> {
    if request.method() != Method::Post {
        return Response::empty().map(|response| response.with_status(405));
    }
    let headers = request.headers().clone();
    let own = request.url()?.origin().ascii_serialization();
    if headers.get("Origin")?.is_some_and(|origin| origin != own) {
        return problem(ProblemCode::NotAllowed);
    }
    // The sign-in of a person is for our own pages, never for a program.
    if !matches!(ask.actor, Actor::Agent { .. }) {
        return sign_in_first(&own, true);
    }
    let body = request.text().await?;
    if body.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let version = headers.get("MCP-Protocol-Version")?;
    let method = headers.get("Mcp-Method")?;
    let name = headers.get("Mcp-Name")?;
    let post = mcp::Post {
        version: version.as_deref(),
        method: method.as_deref(),
        name: name.as_deref(),
        body: &body,
    };
    let reply = in_pieces(ask, copy, |ask| mcp::reply(store, ask, post)).await;
    if let Some(mcp::Fault { reference, cause }) = reply.fault {
        crate::trouble::log_known(&reference, &cause);
    }
    match reply.body {
        None => Ok(Response::empty()?.with_status(reply.status)),
        Some(body) => json(reply.status, body),
    }
}

/// Some services post a form when a person comes back from them. Our own page finishes the sign-in,
/// so the person is sent on to it, with what the form said after the `#`.
pub async fn come_back(mut request: Request) -> Result<Response> {
    let form = request.form_data().await?;
    let mut page = request.url()?;
    page.set_path("/sign-in/return");
    page.set_query(None);
    for name in ["state", "code", "error"] {
        if let Some(FormEntry::Field(value)) = form.get(name) {
            page.query_pairs_mut().append_pair(name, &value);
        }
    }
    let said = page.query().map(str::to_owned);
    page.set_query(None);
    page.set_fragment(said.as_deref());
    Response::redirect_with_status(page, 303)
}

/// Leads on from a short link. One that is not there leads to the start of the app, because a person
/// who scanned it can do nothing with a problem.
pub fn follow(
    store: &dyn Store,
    code: &str,
    now: jiff::Timestamp,
    request: &Request,
) -> Result<Response> {
    if request.method() != Method::Get {
        return Response::empty().map(|response| response.with_status(405));
    }
    let address = match links::follow(store, code, now) {
        Ok(address) => address.unwrap_or_else(|| "/".to_owned()),
        Err(fault) => {
            crate::trouble::log("short link", &fault);
            return problem(ProblemCode::Unavailable);
        }
    };
    // Each opening is counted, and the link may lead elsewhere tomorrow.
    lead_to(&address)
}

/// Sends a browser on, this time only.
pub fn lead_to(address: &str) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Location", address)?;
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::empty()?.with_status(302).with_headers(headers))
}

/// Stops the emails of whoever this link was made for.
pub fn stop_marketing(store: &dyn Store, ask: &Ask<'_>, token: &str) -> Result<Response> {
    match consents::stop_at_once(store, ask, token) {
        Ok(true) => Response::empty(),
        Ok(false) => problem(ProblemCode::NotFound),
        Err(fault) => {
            crate::trouble::log("stop emails", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Turns a flag on or off for a service that called the address for it.
pub fn pull(store: &dyn Store, ask: &Ask<'_>, secret: &str) -> Result<Response> {
    match triggers::pull_at(store, ask, secret) {
        Ok(()) => Response::empty(),
        Err(stop) => respond(Err(failed(stop, ask))),
    }
}

/// The headers of the payment box, without the page.
pub fn box_rules(store: &dyn Store) -> Result<Response> {
    let policy = match box_page::content_policy(store) {
        Ok(policy) => policy,
        Err(fault) => {
            crate::trouble::log("payment box", &fault);
            return problem(ProblemCode::Unavailable);
        }
    };
    let headers = Headers::new();
    headers.set("Content-Type", "text/html; charset=utf-8")?;
    headers.set("X-Openmind-Box-Rules", "1")?;
    headers.set("Content-Security-Policy", &policy)?;
    headers.set("Permissions-Policy", box_page::PERMISSIONS)?;
    // The website around it needs no address of ours, and Stripe wants to know the site.
    headers.set("Referrer-Policy", "strict-origin-when-cross-origin")?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    // A website that was taken off the list must not show it from a copy.
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::empty()?.with_headers(headers))
}

/// Hears what another service tells us by itself. It only wants to know whether to send it again.
pub async fn news(
    store: &dyn Store,
    accounts: &dyn PaymentAccounts,
    ask: &Ask<'_>,
    (name, mut request): (&str, Request),
) -> Result<Response> {
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let signature = request.headers().get("Stripe-Signature")?;
    let body = request.bytes().await?;
    if body.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let signed = (signature.as_deref().unwrap_or_default(), body.as_slice());
    match hear_news(store, accounts, ask, name, signed) {
        Ok(News::Taken) => Response::empty(),
        Ok(News::NotGenuine) => problem(ProblemCode::NotAllowed),
        Ok(News::NobodyHere) => problem(ProblemCode::NotFound),
        Err(fault) => {
            crate::trouble::log("news", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Hears what the server of a website passed on from an old system, after its key was checked.
pub async fn old_answers(
    store: &dyn Store,
    ask: &Ask<'_>,
    (name, mut request): (&str, Request),
) -> Result<Response> {
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let key = request.headers().get("Openmind-Answer-Key")?;
    let body = request.bytes().await?;
    if body.len() > answers::LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let said = answers::hear(store, ask, name, (key.as_deref(), body.as_slice()));
    match said {
        Ok(AnswerNews::Taken) => Response::empty(),
        Ok(AnswerNews::NotAllowed) => problem(ProblemCode::NotAllowed),
        Ok(AnswerNews::Unreadable) => problem(ProblemCode::UnreadableRequest),
        Err(fault) => {
            crate::trouble::log("old answers", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Hears what an old system tells by itself, after its signature was checked.
pub async fn old_news(
    store: &dyn Store,
    systems: &dyn OldSystems,
    ask: &Ask<'_>,
    (name, mut request): (&str, Request),
) -> Result<Response> {
    if request.method() == Method::Head {
        return match heard::is_there(store, name) {
            Ok(true) => Response::empty(),
            Ok(false) => problem(ProblemCode::NotFound),
            Err(fault) => {
                crate::trouble::log("old news", &fault);
                problem(ProblemCode::Unavailable)
            }
        };
    }
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let headers = request.headers().clone();
    let body = request.bytes().await?;
    if body.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let header = |name: &str| headers.get(name).ok().flatten();
    let signed: (heard::Header<'_>, &[u8]) = (&header, body.as_slice());
    match heard::hear(store, systems, ask, name, signed) {
        Ok(News::Taken) => Response::empty(),
        Ok(News::NotGenuine) => problem(ProblemCode::NotAllowed),
        Ok(News::NobodyHere) => problem(ProblemCode::NotFound),
        Err(fault) => {
            crate::trouble::log("old news", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Resend signs what it says.
fn from_resend(
    ask: &Ask<'_>,
    headers: &Headers,
    body: &[u8],
) -> Result<std::result::Result<MailNews, ProblemCode>> {
    let Some(secret) = ask.secrets.variables.get(Variable::ResendNewsKey) else {
        return Ok(Err(ProblemCode::NotFound));
    };
    let header = |name| headers.get(name).map(Option::unwrap_or_default);
    let (id, at, signatures) = (
        header("svix-id")?,
        header("svix-timestamp")?,
        header("svix-signature")?,
    );
    let signed = SignedNews {
        id: &id,
        at: &at,
        signatures: &signatures,
        body,
    };
    let news = resend::news::read(secret, &signed, ask.now);
    Ok(news.map_err(|_| ProblemCode::NotAllowed))
}

/// Amazon calls an address that nobody else knows. The first time, it asks whether it may.
async fn from_amazon(
    env: &Env,
    ask: &Ask<'_>,
    (given, body): (&str, &[u8]),
) -> std::result::Result<MailNews, ProblemCode> {
    let key = ask.secrets.variables.get(Variable::SesNewsKey);
    let key = key.ok_or(ProblemCode::NotFound)?;
    let heard = amazon::news::read(key, given, body, ask.now);
    match heard.map_err(|_| ProblemCode::NotAllowed)? {
        Heard::News(news) => Ok(news),
        Heard::CannotAnswer => {
            let why = "a topic asks, and its region or token is not known";
            crate::trouble::log("mail news", &why);
            Err(ProblemCode::UnreadableRequest)
        }
        Heard::MayICall(topic) => match settings::say_yes(env, &topic).await {
            Ok(()) => Ok(MailNews::Other),
            Err(fault) => {
                crate::trouble::log("mail news", &fault);
                Err(ProblemCode::Unavailable)
            }
        },
    }
}

/// Hears what became of the emails that an email service took. Without what shows that it is that
/// service, nobody is here.
pub async fn mail_news(
    (store, env): (&dyn Store, &Env),
    ask: &Ask<'_>,
    (name, mut request): (&str, Request),
) -> Result<Response> {
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let body = request.bytes().await?;
    if body.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    let news = match name.strip_prefix(returned::AMAZON) {
        Some(given) => from_amazon(env, ask, (given, &body)).await,
        None => from_resend(ask, request.headers(), &body)?,
    };
    let news = match news {
        Ok(news) => news,
        Err(code) => return problem(code),
    };
    match returned::hear(store, ask, &news) {
        Ok(()) => Response::empty(),
        Err(fault) => {
            crate::trouble::log("mail news", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Hears what someone wrote back to a text. The answer is an empty reply in Twilio's own form, so that
/// nothing goes back to them.
pub async fn answered(
    store: &dyn Store,
    ask: &Ask<'_>,
    (name, mut request): (&str, Request),
) -> Result<Response> {
    if request.method() != Method::Post {
        return problem(ProblemCode::NotFound);
    }
    let body = request.bytes().await?;
    if body.len() > LONGEST_BODY {
        return problem(ProblemCode::TooLarge);
    }
    match hear_answer(store, ask, (name, &String::from_utf8_lossy(&body))) {
        Ok(true) => {
            let headers = Headers::new();
            headers.set("Content-Type", "text/xml; charset=utf-8")?;
            Ok(Response::ok("<Response/>")?.with_headers(headers))
        }
        Ok(false) => problem(ProblemCode::NotFound),
        Err(fault) => {
            crate::trouble::log("answers", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// A refusal that comes before any action.
pub fn problem(code: ProblemCode) -> Result<Response> {
    // The limits in wrangler.jsonc count for a minute.
    let waits =
        (code == ProblemCode::TooManyRequests).then(|| ("minutes".to_owned(), Param::Number(1)));
    respond(Err(Failed {
        problem: Problem {
            code,
            status: code.status(),
            params: waits.into_iter().collect(),
            fields: Vec::new(),
            reference: IDS.next("ref"),
        },
        cause: None,
    }))
}

pub fn respond(outcome: Outcome) -> Result<Response> {
    let (status, body) = match outcome {
        Ok(answer) => {
            let response = json(200, answer.body)?;
            for cookie in cookies(&answer.session) {
                response.headers().append("Set-Cookie", &cookie)?;
            }
            return Ok(response);
        }
        Err(Failed { problem, cause }) => {
            if let Some(cause) = cause {
                crate::trouble::log_known(&problem.reference, &cause);
            }
            crate::trouble::answers(problem.code);
            (problem.status, serde_json::to_string(&problem)?)
        }
    };
    json(status, body)
}

pub(crate) fn json(status: u16, body: String) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    // An answer may be private. The public ones that may be kept say so themselves.
    headers.set("Cache-Control", "no-store")?;
    Ok(Response::ok(body)?
        .with_status(status)
        .with_headers(headers))
}

/// What only a try-out studio has. For a real one `store` is `None`.
pub async fn of_try_out(
    store: &impl Store,
    cards: Option<&MadeUpCards>,
    ask: &Ask<'_>,
    request: Request,
) -> Result<Response> {
    // Only a try-out studio has them.
    let Some(cards) = cards else {
        return problem(ProblemCode::NotFound);
    };
    match (request.method(), request.path().as_str()) {
        (Method::Get, try_out::MAIL) => try_out_mail(store, &request),
        (Method::Post, try_out::FILL) => fill_try_out(store, ask, request).await,
        (Method::Post, try_out::BANK) => answer_bank(cards, request).await,
        (Method::Post, try_out::CARD) => card_typed(store, cards, ask, request).await,
        _ => problem(ProblemCode::NotFound),
    }
}

/// What the person tells the made-up bank.
async fn answer_bank(cards: &MadeUpCards, mut request: Request) -> Result<Response> {
    let Ok(BankAnswer { secret, good }) = serde_json::from_str(&request.text().await?) else {
        return problem(ProblemCode::UnreadableRequest);
    };
    match cards.bank_checks(&secret, good) {
        Ok(()) => json(200, "{}".to_owned()),
        Err(fault) => {
            crate::trouble::log("the bank of a try-out", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// What the person typed into the card form of one of our own pages.
async fn card_typed(
    store: &impl Store,
    cards: &MadeUpCards,
    ask: &Ask<'_>,
    mut request: Request,
) -> Result<Response> {
    let Ok(CardTyped { secret, card }) = serde_json::from_str(&request.text().await?) else {
        return problem(ProblemCode::UnreadableRequest);
    };
    let typed = match cards.types_in(&secret, card) {
        Ok(typed) => typed,
        Err(fault) => {
            crate::trouble::log("a card typed in a try-out", &fault);
            return problem(ProblemCode::Unavailable);
        }
    };
    let now = match typed {
        TypedIn::Taken => TypedInNow::Taken,
        TypedIn::Declined => TypedInNow::Declined,
        TypedIn::BankAsks => TypedInNow::BankAsks,
        TypedIn::OnItsWay(ours) => {
            if let Some(ours) = ours {
                let wait = LANDS_AFTER.saturating_add(1);
                let at = after(ask.now, jiff::SignedDuration::from_secs(wait));
                if let Err(fault) = try_out::has_news(store, &ours, at, ask) {
                    crate::trouble::log("the news of a try-out", &fault);
                    return problem(ProblemCode::Unavailable);
                }
            }
            TypedInNow::Taken
        }
        TypedIn::Closed => return problem(ProblemCode::WrongMoment),
    };
    json(200, serde_json::to_string(&CardTypedIn { now })?)
}

/// What a try-out studio would have sent.
fn try_out_mail(store: &impl Store, request: &Request) -> Result<Response> {
    let url = request.url()?;
    let to = url.query_pairs().find(|(name, _)| name == "to");
    let Some((_, to)) = to else {
        return problem(ProblemCode::NotFound);
    };
    match try_out::mails(store, &to) {
        Ok(mails) => {
            let response = json(200, serde_json::to_string(&mails)?)?;
            let headers = response.headers();
            headers.set("Access-Control-Allow-Origin", "*")?;
            Ok(response)
        }
        Err(fault) => {
            crate::trouble::log("mail of a try-out", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}

/// Copies what anyone can read at a real studio into an empty try-out studio.
async fn fill_try_out(store: &impl Store, ask: &Ask<'_>, mut request: Request) -> Result<Response> {
    let Ok(from) = serde_json::from_str(&request.text().await?) else {
        return problem(ProblemCode::UnreadableRequest);
    };
    match fill(store, &from, ask) {
        Ok(()) => json(200, "{}".to_owned()),
        Err(NotFilled::NotEmpty) => problem(ProblemCode::AlreadySetUp),
        Err(NotFilled::Unreadable) => problem(ProblemCode::UnreadableRequest),
        Err(NotFilled::Db(fault)) => {
            crate::trouble::log("filling a try-out", &fault);
            problem(ProblemCode::Unavailable)
        }
    }
}
