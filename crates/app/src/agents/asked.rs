//! Reads what a program asks of a person, and decides whether the person may be asked at all.

use openmind_contract::agents::{AccessInfo, GetAccessAsked, ReturnPlace};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope};
use openmind_core::agent::{
    CODE_PAGE, Program, ReturnsTo, built_in, is_challenge, may_return, returns_to, site_of_program,
};
use openmind_ports::http::Url;
use openmind_ports::programs::Programs;
use openmind_ports::repos::Repos;
use openmind_ports::service::FaultKind;
use serde_json::Value;

use crate::action::{Ask, Said, Stop};
use crate::actions::all;

/// Fetches what the program says of itself, if it does so at an address. Only for someone who has
/// signed in, so that no stranger can make us call an address of their choice.
pub async fn describe(
    programs: &dyn Programs,
    asked: &GetAccessAsked,
    ask: &Ask<'_>,
) -> Result<Option<Said>, Stop> {
    let id = asked.client_id.as_str();
    if !matches!(ask.actor, Actor::Person { .. }) || site_of_program(id).is_none() {
        return Ok(None);
    }
    let address = Url::parse(id).ok_or(ProblemCode::UnknownProgram)?;
    match programs.describe(address).await {
        Ok(program) if program.id == id => Ok(Some(Said::Program(program))),
        Ok(_) => Err(ProblemCode::UnknownProgram.into()),
        Err(fault) => Err(match fault.kind {
            FaultKind::RateLimited | FaultKind::Down => ProblemCode::ServiceUnavailable,
            FaultKind::SignIn
            | FaultKind::Refused
            | FaultKind::NotFound
            | FaultKind::ChangedFormat => ProblemCode::UnknownProgram,
        }
        .into()),
    }
}

/// A request that a person can say yes to.
#[derive(Clone, Debug)]
pub struct Checked {
    pub program: Program,
    pub scopes: Vec<ApiScope>,
    pub challenge: String,
    /// Where the token will be good.
    pub resource: String,
}

/// The program, if it is one, and may send the person where it wants to. Before that is sure,
/// nobody is sent anywhere.
pub fn program_of(
    asked: &GetAccessAsked,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Program, Stop> {
    let known = match ask.outside {
        Some(Said::Program(program)) if program.id == asked.client_id => Some(program.clone()),
        Some(_) | None => match built_in(&asked.client_id, ask.origin) {
            Some(ours) => Some(ours),
            None => repos.agents().program(&asked.client_id)?,
        },
    };
    let program = known.filter(|program| may_return(&program.returns, &asked.redirect_uri));
    program
        .filter(|_| returns_to(&asked.redirect_uri).is_some())
        .ok_or_else(|| ProblemCode::UnknownProgram.into())
}

/// Otherwise the word of OAuth for what is wrong with it.
pub fn check(
    program: Program,
    asked: &GetAccessAsked,
    ask: &Ask<'_>,
) -> Result<Checked, &'static str> {
    if asked.response_type.as_deref() != Some("code") {
        return Err("unsupported_response_type");
    }
    let challenge = asked.code_challenge.clone().filter(|it| is_challenge(it));
    let challenge = challenge.filter(|_| asked.code_challenge_method.as_deref() == Some("S256"));
    let challenge = challenge.ok_or("invalid_request")?;
    let resource = resource(asked.resource.as_deref(), ask.origin).ok_or("invalid_target")?;
    let scopes = wanted(asked.scope.as_deref(), ask.actor);
    if scopes.is_empty() {
        return Err("invalid_scope");
    }
    Ok(Checked {
        program,
        scopes,
        challenge,
        resource,
    })
}

/// This instance, as a whole or its `/mcp`.
pub fn resource(asked: Option<&str>, origin: &str) -> Option<String> {
    let mcp = format!("{origin}/mcp");
    let asked = asked.unwrap_or(&mcp).trim_end_matches('/');
    (asked == origin || asked == mcp).then(|| asked.to_owned())
}

/// Every scope that some action asks for, each one once.
pub fn in_use() -> Vec<ApiScope> {
    let mut scopes = Vec::new();
    for scope in all().into_iter().filter_map(|action| action.facts.scope) {
        if !scopes.contains(&scope) {
            scopes.push(scope);
        }
    }
    scopes
}

/// Those in use that can be of use to a program of this person.
pub fn of_use(actor: &Actor) -> Vec<ApiScope> {
    let works_here = match actor {
        Actor::Person { roles, .. } | Actor::Agent { roles, .. } => !roles.is_empty(),
        Actor::Visitor | Actor::OnSite { .. } | Actor::Job(_) => false,
    };
    let mut scopes = in_use();
    scopes.retain(|scope| works_here || !scope.is_for_staff());
    scopes
}

/// A program that names no scope is shown all, and the person picks. One we do not know, such as
/// `offline_access`, is passed over.
fn wanted(asked: Option<&str>, actor: &Actor) -> Vec<ApiScope> {
    let mut scopes = of_use(actor);
    if let Some(asked) = asked.filter(|asked| !asked.trim().is_empty()) {
        let asked: Vec<ApiScope> = asked
            .split_whitespace()
            .filter_map(|word| serde_json::from_value(Value::String(word.to_owned())).ok())
            .collect();
        scopes.retain(|scope| asked.contains(scope));
    }
    scopes
}

/// Whether the person is shown the code, to carry it over by hand.
pub fn shows_code(asked: &GetAccessAsked, origin: &str) -> bool {
    asked.redirect_uri == format!("{origin}{CODE_PAGE}")
}

/// The program's address with our answer. `iss` says that it is ours (RFC 9207).
pub fn way_back(asked: &GetAccessAsked, answer: (&str, &str), ask: &Ask<'_>) -> String {
    let mut pairs = vec![answer, ("iss", ask.origin)];
    if let Some(state) = &asked.state {
        pairs.push(("state", state));
    }
    let more = serde_urlencoded::to_string(pairs).unwrap_or_default();
    let address = &asked.redirect_uri;
    let joint = if address.contains('?') { '&' } else { '?' };
    format!("{address}{joint}{more}")
}

pub fn info(checked: Checked, asked: &GetAccessAsked, ask: &Ask<'_>) -> Result<AccessInfo, Stop> {
    let place = match returns_to(&asked.redirect_uri).ok_or(ProblemCode::UnknownProgram)? {
        ReturnsTo::Site(host) => ReturnPlace::Site {
            host: host.to_owned(),
        },
        ReturnsTo::ThisComputer => ReturnPlace::ThisComputer,
        ReturnsTo::App(scheme) => ReturnPlace::App {
            scheme: scheme.to_owned(),
        },
    };
    Ok(AccessInfo {
        is_built_in: built_in(&checked.program.id, ask.origin).is_some(),
        site: site_of_program(&checked.program.id).map(str::to_owned),
        program: checked.program.name,
        returns_to: if shows_code(asked, ask.origin) {
            ReturnPlace::ShownCode
        } else {
            place
        },
        scopes: checked.scopes,
        refuse_address: way_back(asked, ("error", "access_denied"), ask),
    })
}
