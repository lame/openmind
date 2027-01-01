//! For the studio's own website, which has another address than this instance.

use openmind_app::action::{Ask, CalledFrom};
use openmind_app::actions::{Kind, find};
use openmind_app::flags::counting::COUNTS;
use openmind_app::marketing::{email_pictures, feeds};
use openmind_app::sign_in::on_site;
use worker::{Cache, Context, Env, Headers, Method, Request, Response, Result};

/// A page of any site may read the answer. It is sent without the visitor's sign-in, and says the
/// same to everyone.
pub fn open(response: Response) -> Result<Response> {
    // Those of an answer from the one object can't be changed.
    let headers = Headers::from_iter(response.headers());
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set("Cross-Origin-Resource-Policy", "cross-origin")?;
    headers.append("Vary", "Origin")?;
    Ok(response.with_headers(headers))
}

/// What a browser asks first, before it sends a count.
pub fn may_ask() -> Result<Response> {
    let headers = Headers::new();
    headers.set("Access-Control-Allow-Methods", "GET, POST")?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Idempotency-Key",
    )?;
    headers.set("Access-Control-Max-Age", "86400")?;
    open(Response::empty()?.with_status(204).with_headers(headers))
}

/// One of our own, because the managed hosting turns the shared one off. Each instance has its own
/// there.
const CACHE: &str = "public";

/// The posts and pictures of a feed are asked once and then given to every visitor nearby, before
/// anything is counted against their network. Without the cache they are only asked more often.
pub async fn kept(request: Request, env: Env, ctx: &Context) -> Result<Response> {
    let path = request.path();
    let is_kept = [feeds::ADDRESS, feeds::PICTURE_ADDRESS].contains(&&*path)
        || path.starts_with(email_pictures::ADDRESS);
    let is_piece = request.headers().get("Range")?.is_some();
    if !is_kept || is_piece || request.method() != Method::Get {
        return crate::answer(request, env).await;
    }
    let cache = Cache::open(CACHE.to_owned()).await;
    let address = request.url()?.to_string();
    match cache.get(&address, false).await {
        Ok(Some(found)) => return Ok(found),
        Ok(None) => {}
        Err(fault) => crate::trouble::log_platform("not read from the cache", &fault),
    }
    let mut response = crate::answer(request, env).await?;
    let says = response.headers().get("Cache-Control")?.unwrap_or_default();
    let status = response.status_code();
    if (status == 200 || status == 404) && says.starts_with("public") {
        let copy = response.cloned()?;
        ctx.wait_until(async move {
            if let Err(fault) = cache.put(address, copy).await {
                crate::trouble::log_platform("not kept", &fault);
            }
        });
    }
    Ok(response)
}

/// Which pages of other addresses may read an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readers {
    Anyone,
    /// Those that the studio wrote down.
    Listed {
        with_cookie: bool,
    },
    Nobody,
}

/// The table of section 19. What anyone may see, anyone's page may read. As soon as someone is
/// named, only a website of the studio.
fn readers(method: &str, path: &str, names_someone: bool) -> Readers {
    let kind = match method {
        "GET" => Kind::Query,
        "POST" => Kind::Command,
        _ => return Readers::Nobody,
    };
    let is_query = kind == Kind::Query;
    let action = find(kind, path);
    if action.is_none_or(|action| action.facts.from == CalledFrom::OwnPages) {
        return Readers::Nobody;
    }
    // What a page counts names nobody either, and its answer says nothing.
    if (is_query || COUNTS.contains(&path)) && !names_someone {
        return Readers::Anyone;
    }
    Readers::Listed {
        with_cookie: on_site::WITH_COOKIE.contains(&path),
    }
}

/// Who may read the answer to this request, or to the one that a browser asks about first.
pub fn readers_of(request: &Request) -> Result<Readers> {
    let headers = request.headers();
    let path = request.path();
    if request.method() != Method::Options {
        let names_someone = headers.has("Authorization")?;
        return Ok(readers(request.method().as_ref(), &path, names_someone));
    }
    let method = headers.get("Access-Control-Request-Method")?;
    let names = headers.get("Access-Control-Request-Headers")?;
    let names = names.unwrap_or_default().to_ascii_lowercase();
    let names_someone = names.split(',').any(|name| name.trim() == "authorization");
    Ok(readers(&method.unwrap_or_default(), &path, names_someone))
}

/// Writes who may read it. A page that is not listed is told by our silence, and can ask
/// `/public/sites/here` why.
pub fn let_read(headers: &Headers, readers: Readers, ask: &Ask<'_>) -> Result<()> {
    const ORIGIN: &str = "Access-Control-Allow-Origin";
    headers.append("Vary", "Origin")?;
    let Some(page) = ask.page else {
        return Ok(());
    };
    match readers {
        Readers::Anyone => headers.set(ORIGIN, "*"),
        Readers::Listed { with_cookie } if page.site.is_some() => {
            if with_cookie {
                headers.set("Access-Control-Allow-Credentials", "true")?;
            }
            headers.set(ORIGIN, &page.origin)
        }
        Readers::Listed { .. } | Readers::Nobody => Ok(()),
    }
}

/// What a browser asks before it lets a page call us.
pub fn may_call(readers: Readers, ask: &Ask<'_>) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Access-Control-Allow-Methods", "GET, POST")?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Authorization, Content-Type, Idempotency-Key",
    )?;
    // Browsers keep it for two hours at most.
    headers.set("Access-Control-Max-Age", "7200")?;
    let_read(&headers, readers, ask)?;
    Ok(Response::empty()?.with_status(204).with_headers(headers))
}

/// What we refuse before we know the page. It says nothing about anyone, so the page may read that
/// it has to wait.
pub fn refused(asked: &Request, response: Response) -> Result<Response> {
    let own = asked.url()?.origin().ascii_serialization();
    let origin = asked.headers().get("Origin")?;
    let Some(origin) = origin.filter(|origin| *origin != own) else {
        return Ok(response);
    };
    let headers = response.headers();
    headers.set("Access-Control-Allow-Origin", &origin)?;
    headers.set("Access-Control-Allow-Credentials", "true")?;
    headers.append("Vary", "Origin")?;
    Ok(response)
}
