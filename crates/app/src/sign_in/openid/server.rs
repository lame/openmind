//! What a website's server asks by itself. The shapes are those of the standard, not of our API:
//! OAuth 2.1, RFC 6749, 6750, 7009, and `OpenID` Connect Core.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use openmind_core::agent::began_it;
use openmind_core::id::{Id, Person, SiteSession};
use openmind_core::keys::token_hash;
use openmind_core::openid::{
    ISSUER, OpenIdScope, id_token, read_refresh, refresh_token, scope_text,
};
use openmind_core::secret::Secret;
use openmind_core::sign_in::{Used, after};
use openmind_core::site::Origin;
use openmind_core::site_key::read_site_key;
use openmind_core::site_session::{
    Place, RENEWED_FOR, Renews, TOKEN_LASTS, is_good, read_token, renews,
};
use openmind_ports::database::DbFault;
use openmind_ports::repos::directory::Reach;
use openmind_ports::repos::openid::OpenIdCode;
use openmind_ports::repos::site_sessions::{SitePlace, SiteSessionRow};
use openmind_ports::repos::sites::SiteRow;
use openmind_ports::repos::{Ending, Repos, Store};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{issuer, origin_at};
use crate::action::Ask;
use crate::agents::oauth::Reply;
use crate::sign_in::may_sign_in;
use crate::sign_in::on_site::{end, open_session, token_of};

pub const TOKEN: &str = "/oidc/token";
pub const REVOKE: &str = "/oidc/revoke";
pub const USER_INFO: &str = "/oidc/userinfo";

/// What a server learns about us without asking for anyone. `None` for another address.
pub fn about(path: &str, origin: &str) -> Option<Value> {
    match path {
        "/oidc/.well-known/openid-configuration" => Some(configuration(origin)),
        // We sign with the secret of each website, so there is no key for everyone. Some programs do
        // not begin without this address.
        "/oidc/keys" => Some(json!({ "keys": [] })),
        _ => None,
    }
}

fn configuration(origin: &str) -> Value {
    let at = |path: &str| format!("{origin}{path}");
    let auth = ["client_secret_basic", "client_secret_post"];
    let scopes = OpenIdScope::ALL.map(OpenIdScope::word);
    json!({
        "issuer": at(ISSUER),
        "authorization_endpoint": at("/oidc/authorize"),
        "token_endpoint": at(TOKEN),
        "userinfo_endpoint": at(USER_INFO),
        "revocation_endpoint": at(REVOKE),
        "end_session_endpoint": at("/oidc/sign-out"),
        "jwks_uri": at("/oidc/keys"),
        "scopes_supported": scopes,
        "claims_supported": [
            "sub", "iss", "aud", "exp", "iat", "auth_time", "nonce",
            "email", "email_verified", "name", "given_name", "family_name", "locale",
        ],
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["HS256"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": auth,
        "revocation_endpoint_auth_methods_supported": auth,
        "prompt_values_supported": ["none", "login"],
        "claims_parameter_supported": false,
        "request_parameter_supported": false,
        "request_uri_parameter_supported": false,
        "authorization_response_iss_parameter_supported": true,
    })
}

/// What the server of a website sent.
#[derive(Clone, Copy, Debug)]
pub struct Sent<'a> {
    pub authorization: Option<&'a str>,
    pub form: &'a str,
}

/// A website that showed its key.
struct Known {
    site: SiteRow,
    secret: Secret,
}

enum No {
    /// The word of RFC 6749, 5.2.
    Refused(&'static str),
    Db(DbFault),
}

impl From<DbFault> for No {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

const NOT_GOOD: No = No::Refused("invalid_grant");
const NOT_KNOWN: No = No::Refused("invalid_client");
const UNREADABLE: No = No::Refused("invalid_request");

fn refused(word: &str) -> Reply {
    Reply {
        status: if word == "invalid_client" { 401 } else { 400 },
        body: json!({ "error": word }),
    }
}

#[derive(Deserialize)]
struct Shown {
    client_id: Option<String>,
    client_secret: Option<String>,
}

/// Both parts are written as in a form before they are put together (RFC 6749, 2.3.1).
fn read_basic(authorization: &str) -> Option<(String, Secret)> {
    let (kind, pair) = authorization.split_once(' ')?;
    if !kind.eq_ignore_ascii_case("basic") {
        return None;
    }
    let pair = String::from_utf8(STANDARD.decode(pair.trim()).ok()?).ok()?;
    let (id, secret) = pair.split_once(':')?;
    let read = |part: &str| {
        let pairs: Vec<(String, String)> = serde_urlencoded::from_str(&format!("v={part}")).ok()?;
        pairs.into_iter().next().map(|(_, value)| value)
    };
    Some((read(id)?, Secret::new(read(secret)?)))
}

/// The name and the secret that a server shows, in one of the two ways, and not in both.
fn shown(sent: Sent<'_>) -> Option<(String, Secret)> {
    let form: Shown = serde_urlencoded::from_str(sent.form).ok()?;
    match (sent.authorization, form.client_secret) {
        (Some(authorization), None) => {
            let (id, secret) = read_basic(authorization)?;
            let is_same = form.client_id.is_none_or(|named| named == id);
            is_same.then_some((id, secret))
        }
        (None, Some(secret)) => Some((form.client_id?, Secret::new(secret))),
        _ => None,
    }
}

/// The key that a server shows, for counting it before anything is looked up.
pub fn shown_key(sent: Sent<'_>) -> Option<Secret> {
    shown(sent).map(|(_, secret)| secret)
}

/// Its secret is a key of the website's server, like any other that the studio made for it.
fn known(sent: Sent<'_>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Known, No> {
    let (id, secret) = shown(sent).ok_or(NOT_KNOWN)?;
    let facts = read_site_key(&ask.secrets.root, secret.reveal(), ask.now);
    let facts = facts.filter(|facts| facts.site.as_str() == id);
    let facts = facts.ok_or(NOT_KNOWN)?;
    let keys = repos.sites().site_keys(ask.now)?;
    if !keys.iter().any(|key| key.facts == facts) {
        return Err(NOT_KNOWN);
    }
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id == facts.site && site.allows.sign_in);
    let site = site.ok_or(NOT_KNOWN)?;
    Ok(Known { site, secret })
}

#[derive(Deserialize)]
struct TokenAsked {
    grant_type: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

/// A code, or the refresh token before, for new tokens.
pub fn give_token(store: &dyn Store, ask: &Ask<'_>, sent: Sent<'_>) -> Result<Reply, DbFault> {
    answered(store, |repos| {
        let known = known(sent, repos, ask)?;
        let asked: TokenAsked = serde_urlencoded::from_str(sent.form).map_err(|_| UNREADABLE)?;
        match asked.grant_type.as_deref() {
            Some("authorization_code") => for_code(&asked, &known, repos, ask),
            Some("refresh_token") => for_refresh(&asked, &known, repos, ask),
            Some(_) => Err(No::Refused("unsupported_grant_type")),
            None => Err(UNREADABLE),
        }
    })
}

/// Runs a change. What it wrote stays when it refuses, because a token used twice ends a sign-in.
fn answered(
    store: &dyn Store,
    mut work: impl FnMut(&dyn Repos) -> Result<Value, No>,
) -> Result<Reply, DbFault> {
    let mut outcome = Err(NOT_GOOD);
    store.change(&mut |repos| {
        outcome = work(repos);
        Ok(match outcome {
            Ok(_) | Err(No::Refused(_)) => Ending::Keep,
            Err(No::Db(_)) => Ending::Undo,
        })
    })?;
    match outcome {
        Ok(body) => Ok(Reply { status: 200, body }),
        Err(No::Refused(why)) => Ok(refused(why)),
        Err(No::Db(fault)) => Err(fault),
    }
}

/// Whether the one who brings the code is the one who asked for it.
fn began(challenge: Option<&String>, verifier: Option<&String>) -> bool {
    match (challenge, verifier) {
        (Some(challenge), Some(verifier)) => began_it(verifier, challenge),
        (None, None) => true,
        // A verifier without a challenge says that somebody took the challenge out on the way.
        _ => false,
    }
}

fn for_code(
    asked: &TokenAsked,
    known: &Known,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Value, No> {
    let hash = token_hash(asked.code.as_ref().ok_or(UNREADABLE)?);
    let row = repos.openid().openid_code(&hash)?;
    let row = row.filter(|row| row.code.site == known.site.id);
    let row = row.ok_or(NOT_GOOD)?;
    if row.used == Used::Yes {
        // Someone else has it too, so neither of them may go on.
        if let Some(session) = &row.session {
            end((&row.code.person, session), repos, ask)?;
        }
        return Err(NOT_GOOD);
    }
    let code = row.code;
    let is_theirs = asked.redirect_uri.as_ref() == Some(&code.callback)
        && began(code.challenge.as_ref(), asked.code_verifier.as_ref());
    // The studio may have taken the address away in these two minutes, or kept the person out.
    let origin = origin_at(&known.site, &code.callback);
    let origin = origin.filter(|_| is_theirs && code.expires_at > ask.now);
    let origin = origin.ok_or(NOT_GOOD)?;
    if !may_sign_in(&code.person, repos)? {
        return Err(NOT_GOOD);
    }
    let session = start(&code, origin, repos, ask)?;
    repos
        .openid()
        .use_openid_code(&hash, &session.id, ask.now)?;
    tokens((&session, &code), known, repos, ask)
}

fn start(
    code: &OpenIdCode,
    origin: Origin,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SiteSessionRow, DbFault> {
    let place = SitePlace {
        site: code.site.clone(),
        origin,
    };
    let stays = code.scopes.contains(&OpenIdScope::OfflineAccess);
    open_session(code.person.clone(), (place, stays), repos, ask)
}

/// The sign-in that a website began by this protocol, if it is still good.
fn session_of(
    id: &Id<SiteSession>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<(SiteSessionRow, OpenIdCode)>, DbFault> {
    let session = repos.site_sessions().site_session(id, now)?;
    let code = repos.openid().openid_code_of(id)?;
    Ok(session.zip(code))
}

fn for_refresh(
    asked: &TokenAsked,
    known: &Known,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Value, No> {
    let brought = asked.refresh_token.as_ref().ok_or(UNREADABLE)?;
    let (id, brought) = read_refresh(&ask.secrets.root, brought).ok_or(NOT_GOOD)?;
    let found = session_of(&id, repos, ask.now)?;
    let found = found.filter(|(session, _)| session.site == known.site.id);
    let (mut session, mut code) = found.ok_or(NOT_GOOD)?;
    // It belongs to the answer to the sign-in, and this is a later one.
    code.nonce = None;
    let newest = session.renewal.ok_or(NOT_GOOD)?;
    match renews(brought, (newest, session.renewed_at), ask.now) {
        Renews::With(next) => {
            let until = after(ask.now, RENEWED_FOR);
            repos.site_sessions().renew(&id, next, (ask.now, until))?;
            session.renewal = Some(next);
        }
        // Two calls at the same moment get the same.
        Renews::TokenOnly => {}
        Renews::Stolen => {
            end((&session.person, &id), repos, ask)?;
            return Err(NOT_GOOD);
        }
    }
    tokens((&session, &code), known, repos, ask)
}

fn tokens(
    (session, code): (&SiteSessionRow, &OpenIdCode),
    known: &Known,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Value, No> {
    let root = &ask.secrets.root;
    let (access, ends_at) = token_of(session, root, ask.now);
    let mut claims = about_person(&session.person, &code.scopes, repos)?;
    claims.insert("iss".to_owned(), json!(issuer(ask)));
    claims.insert("aud".to_owned(), json!(known.site.id));
    claims.insert("iat".to_owned(), json!(ask.now.as_second()));
    let end = after(ask.now, TOKEN_LASTS).as_second();
    claims.insert("exp".to_owned(), json!(end));
    let signed_in_at = code.signed_in_at.as_second();
    claims.insert("auth_time".to_owned(), json!(signed_in_at));
    if let Some(nonce) = &code.nonce {
        claims.insert("nonce".to_owned(), json!(nonce));
    }
    let signed = id_token(&Value::Object(claims), &known.secret).ok_or(NOT_KNOWN)?;
    let mut answer = json!({
        "access_token": access.reveal(),
        "token_type": "Bearer",
        "expires_in": ends_at.duration_since(ask.now).as_secs(),
        "scope": scope_text(&code.scopes),
        "id_token": signed.reveal(),
    });
    if let Some(number) = session.renewal
        && let Some(fields) = answer.as_object_mut()
    {
        let refresh = refresh_token(root, &session.id, number);
        fields.insert("refresh_token".to_owned(), json!(refresh.reveal()));
    }
    Ok(answer)
}

/// What a website may know of someone.
fn about_person(
    person: &Id<Person>,
    scopes: &[OpenIdScope],
    repos: &dyn Repos,
) -> Result<Map<String, Value>, DbFault> {
    let mut claims = Map::new();
    let mut say = |name: &str, value: Value| claims.insert(name.to_owned(), value);
    say("sub", json!(person));
    if scopes.contains(&OpenIdScope::Email) {
        let contacts = repos.directory().contacts(person)?;
        let mut emails: Vec<_> = contacts
            .iter()
            .filter_map(|contact| match &contact.reach {
                Reach::Email(email) => Some((contact, email)),
                Reach::Phone(_) => None,
            })
            .collect();
        // One that is proven to be theirs, and of those the main one.
        emails.sort_by_key(|(one, _)| (!one.is_proven, !one.signs_in, !one.is_main));
        if let Some((contact, email)) = emails.first() {
            say("email", json!(email.as_str()));
            say("email_verified", json!(contact.is_proven));
        }
    }
    if scopes.contains(&OpenIdScope::Profile) {
        if let Some(name) = repos.people().name(person)? {
            let whole = format!("{} {}", name.given, name.family);
            say("name", json!(whole.trim()));
            say("given_name", json!(name.given));
            say("family_name", json!(name.family));
        }
        let mailbox = repos.people().mailbox(person)?;
        if let Some(language) = mailbox.and_then(|mailbox| mailbox.language) {
            say("locale", json!(language.as_str()));
        }
    }
    Ok(claims)
}

/// Why a token opens nothing (RFC 6750, 3.1). It goes into a header too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoInfo {
    InvalidToken,
    /// Good for the rest of our API, but the person was never asked whether we may tell this.
    InsufficientScope,
}

/// Who is signed in, for the server that holds their token. A page can hold one too, but only one
/// that began in another way, and that opens nothing here.
pub fn user_info(
    store: &dyn Store,
    ask: &Ask<'_>,
    token: &str,
) -> Result<Result<Value, NoInfo>, DbFault> {
    let mut found = Err(NoInfo::InvalidToken);
    store.look(&mut |repos| {
        if let Some(session) = by_token(token, repos, ask)? {
            found = match repos.openid().openid_code_of(&session.id)? {
                Some(code) => {
                    let claims = about_person(&session.person, &code.scopes, repos)?;
                    Ok(Value::Object(claims))
                }
                None => Err(NoInfo::InsufficientScope),
            };
        }
        Ok(())
    })?;
    Ok(found)
}

fn by_token(
    text: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<SiteSessionRow>, DbFault> {
    let Some(said) = read_token(text) else {
        return Ok(None);
    };
    let row = repos.site_sessions().site_session(&said.session, ask.now)?;
    Ok(row.filter(|row| {
        let place = Place {
            session: &row.id,
            site: &row.site,
            origin: row.origin.as_str(),
        };
        is_good(&ask.secrets.root, text, (place, said.ends_at), ask.now)
    }))
}

#[derive(Deserialize)]
struct Returned {
    token: Option<String>,
}

/// The website signed the person out. It never hears whether there was such a token.
pub fn take_back(store: &dyn Store, ask: &Ask<'_>, sent: Sent<'_>) -> Result<Reply, DbFault> {
    answered(store, |repos| {
        let known = known(sent, repos, ask)?;
        let returned: Returned = serde_urlencoded::from_str(sent.form).map_err(|_| UNREADABLE)?;
        let token = returned.token.ok_or(UNREADABLE)?;
        let session = match read_refresh(&ask.secrets.root, &token) {
            Some((id, _)) => repos.site_sessions().site_session(&id, ask.now)?,
            None => by_token(&token, repos, ask)?,
        };
        if let Some(row) = session.filter(|row| row.site == known.site.id) {
            end((&row.person, &row.id), repos, ask)?;
        }
        Ok(json!({}))
    })
}
