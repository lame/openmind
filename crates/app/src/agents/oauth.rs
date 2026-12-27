//! What a program speaks with, without a person: its description of us, its tokens, and giving
//! them back. The shapes are those of OAuth 2.1, not of our API.

use openmind_core::agent::{ACCESS_LASTS, COMMAND_LINE, REFRESH_AGAIN, began_it};
use openmind_core::id::{ApiGrant, Id};
use openmind_core::keys::{Purpose, same, token, token_hash};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::agents::{AccessToken, GrantRow};
use openmind_ports::repos::{Ending, Repos, Store};
use serde::Deserialize;
use serde_json::{Value, json};

use super::asked::{in_use, resource};
use super::{ACCESS, REFRESH, stop};
use crate::action::Ask;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
}

/// `/.well-known/oauth-protected-resource`: who gives out tokens for us (RFC 9728).
pub fn about_resource(origin: &str) -> Value {
    json!({
        "resource": format!("{origin}/mcp"),
        "authorization_servers": [origin],
        "scopes_supported": in_use(),
        "bearer_methods_supported": ["header"],
    })
}

/// `/.well-known/oauth-authorization-server`: how to ask for them (RFC 8414).
pub fn about_server(origin: &str) -> Value {
    json!({
        "issuer": origin,
        "authorization_endpoint": format!("{origin}/oauth/authorize"),
        "token_endpoint": format!("{origin}/oauth/token"),
        "revocation_endpoint": format!("{origin}/oauth/revoke"),
        "scopes_supported": in_use(),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
    })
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

#[derive(Deserialize)]
struct TokenAsked {
    grant_type: Option<String>,
    client_id: Option<String>,
    resource: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

/// `/oauth/token`: a code, or the refresh token before, for new tokens.
pub fn give_token(store: &dyn Store, ask: &Ask<'_>, form: &str) -> Result<Reply, DbFault> {
    let Ok(asked) = serde_urlencoded::from_str::<TokenAsked>(form) else {
        return Ok(refused("invalid_request"));
    };
    let mut outcome = Err(NOT_GOOD);
    store.change(&mut |repos| {
        outcome = match asked.grant_type.as_deref() {
            Some("authorization_code") => for_code(&asked, repos, ask),
            Some("refresh_token") => for_refresh(&asked, repos, ask),
            Some(_) => Err(No::Refused("unsupported_grant_type")),
            None => Err(No::Refused("invalid_request")),
        };
        Ok(match outcome {
            // A token used twice ends the grant, and that stays.
            Ok(_) | Err(No::Refused(_)) => Ending::Keep,
            Err(No::Db(_)) => Ending::Undo,
        })
    })?;
    match outcome {
        Ok(body) => Ok(Reply { status: 200, body }),
        Err(No::Refused(word)) => Ok(refused(word)),
        Err(No::Db(fault)) => Err(fault),
    }
}

fn refused(word: &str) -> Reply {
    Reply {
        status: 400,
        body: json!({ "error": word }),
    }
}

fn there(field: Option<&String>) -> Result<&str, No> {
    let field = field.map(String::as_str);
    field.ok_or(No::Refused("invalid_request"))
}

fn for_code(asked: &TokenAsked, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Value, No> {
    let hash = token_hash(there(asked.code.as_ref())?);
    let program = there(asked.client_id.as_ref())?;
    let verifier = there(asked.code_verifier.as_ref())?;
    let code = repos.agents().code(&hash)?.ok_or(NOT_GOOD)?;
    let grant = repos.agents().grant(&code.grant, ask.now)?;
    let grant = grant
        .filter(|grant| grant.program == program)
        .ok_or(NOT_GOOD)?;
    if code.used_at.is_some() {
        // Someone else has it too, so neither of them may go on.
        stop(&grant, repos, ask)?;
        return Err(NOT_GOOD);
    }
    let same_way = asked.redirect_uri.as_ref() == Some(&code.returns_to);
    if code.expires_at <= ask.now || !same_way || !began_it(verifier, &code.challenge) {
        return Err(NOT_GOOD);
    }
    for_here(asked, &code.resource, ask)?;
    repos.agents().use_code(&hash, ask.now)?;
    repos.agents().set_refresh(&grant.id, 1, ask.now)?;
    Ok(tokens(&grant, 1, code.resource, repos, ask)?)
}

/// A program may name the address again. It must be the one the person said yes to, or ours.
fn for_here(asked: &TokenAsked, granted: &str, ask: &Ask<'_>) -> Result<(), No> {
    let named = resource(asked.resource.as_deref(), ask.origin);
    let ours = resource(Some(granted), ask.origin);
    if named.is_some() && ours.is_some() {
        Ok(())
    } else {
        Err(No::Refused("invalid_target"))
    }
}

/// Such as `omr.grt_….3.…`. The last part shows that we made it, so nothing of it is stored but
/// the number.
fn refresh_token(grant: &Id<ApiGrant>, number: u32, ask: &Ask<'_>) -> String {
    let about = format!("{grant}.{number}");
    let mark = ask.secrets.root.mark_text(Purpose::AgentRefresh, &about);
    format!("{REFRESH}{about}.{mark}")
}

/// The grant and the number of a refresh token that we made.
fn read_refresh(text: &str, ask: &Ask<'_>) -> Option<(Id<ApiGrant>, u32)> {
    let mut parts = text.strip_prefix(REFRESH)?.split('.');
    let grant = parts.next()?.parse().ok()?;
    let number = parts.next()?.parse().ok()?;
    let ours = refresh_token(&grant, number, ask);
    same(ours.as_bytes(), text.as_bytes()).then_some((grant, number))
}

fn for_refresh(asked: &TokenAsked, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Value, No> {
    let brought = there(asked.refresh_token.as_ref())?;
    let program = there(asked.client_id.as_ref())?;
    let (id, number) = read_refresh(brought, ask).ok_or(NOT_GOOD)?;
    let grant = repos.agents().grant(&id, ask.now)?;
    let grant = grant
        .filter(|grant| grant.program == program)
        .ok_or(NOT_GOOD)?;
    let good_for = resource(asked.resource.as_deref(), ask.origin);
    let good_for = good_for.ok_or(No::Refused("invalid_target"))?;
    let current = grant.refresh_number;
    let just_now = grant.refreshed_at.map(|at| after(at, REFRESH_AGAIN));
    let next = number.saturating_add(1);
    if number == current {
        repos.agents().set_refresh(&id, next, ask.now)?;
    } else if next != current || just_now.is_none_or(|end| end <= ask.now) {
        // An old one: it was copied, or the program lost its place.
        stop(&grant, repos, ask)?;
        return Err(NOT_GOOD);
    }
    Ok(tokens(&grant, next, good_for, repos, ask)?)
}

fn tokens(
    grant: &GrantRow,
    number: u32,
    resource: String,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Value, DbFault> {
    repos.agents().forget(ask.now)?;
    let access = format!("{ACCESS}{}", token(ask.random()).reveal());
    let row = AccessToken {
        grant: grant.id.clone(),
        resource,
        expires_at: after(ask.now, ACCESS_LASTS).min(grant.expires_at),
    };
    repos.agents().add_token(&token_hash(&access), &row)?;
    let scopes = grant.scopes.iter().map(|scope| json!(scope));
    let scopes: Vec<_> = scopes
        .filter_map(|scope| scope.as_str().map(str::to_owned))
        .collect();
    let mut answer = json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": row.expires_at.duration_since(ask.now).as_secs(),
        "refresh_token": refresh_token(&grant.id, number, ask),
        "scope": scopes.join(" "),
    });
    if grant.program == COMMAND_LINE
        && let Some(fields) = answer.as_object_mut()
    {
        // It keeps several sign-ins side by side, and has to tell them apart.
        fields.insert("person".to_owned(), json!(grant.person_name));
        fields.insert("ends_at".to_owned(), json!(grant.expires_at));
    }
    Ok(answer)
}

#[derive(Deserialize)]
struct Returned {
    token: String,
}

/// `/oauth/revoke`: the program does not need it any more (RFC 7009). It never says whether there
/// was such a token.
pub fn take_back(store: &dyn Store, ask: &Ask<'_>, form: &str) -> Result<Reply, DbFault> {
    let Ok(Returned { token }) = serde_urlencoded::from_str(form) else {
        return Ok(refused("invalid_request"));
    };
    store.change(&mut |repos| {
        let grant = if let Some((grant, _)) = read_refresh(&token, ask) {
            Some(grant)
        } else {
            let access = repos.agents().token(&token_hash(&token), ask.now)?;
            access.map(|access| access.grant)
        };
        if let Some(grant) = grant
            && let Some(grant) = repos.agents().grant(&grant, ask.now)?
        {
            stop(&grant, repos, ask)?;
        }
        Ok(Ending::Keep)
    })?;
    Ok(Reply {
        status: 200,
        body: json!({}),
    })
}
