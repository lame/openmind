//! Programs that act for a person: letting one in, seeing which there are, and stopping them.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::agents::{
    AccessAsked, AddProgram, AgentAllowed, AllowAgent, ApiKeyMade, CreateApiKey, EndGrant,
    GetAccessAsked, GrantInfo, Grants, ProgramInfo, Programs, RemoveProgram, StopAgents,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::agent::{
    AUTH_CODE_LASTS, LONGEST_DAYS, Program, SHOWN_CODE_LASTS, built_in, returns_to,
};
use openmind_core::connection::Connection;
use openmind_core::id::{ApiClient, ApiGrant, Id, Person};
use openmind_core::keys::{token, token_hash};
use openmind_core::secret::Secret;
use openmind_core::sign_in::{SEEN_EVERY, after};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::agents::{AccessToken, AuthCode, GrantRow, NewGrant, ProgramKind};
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::sign_in::{Caller, recovery, tell};

mod asked;
pub mod oauth;

pub(crate) use asked::describe;

/// How each kind of token begins, so that nobody takes one for another, and a leaked one can be
/// found.
const ACCESS: &str = "oma.";
const KEY: &str = "omk.";
const REFRESH: &str = "omr.";

const MOST_RETURNS: usize = 10;

pub(crate) fn is_ours(token: &str) -> bool {
    token.starts_with(ACCESS) || token.starts_with(KEY)
}

/// The program that a token was given to, with what its person may do now. A visitor if the token
/// is not good, or not for this address.
pub(crate) fn caller(
    store: &dyn Store,
    token: &str,
    (now, origin): (Timestamp, &str),
) -> Result<Caller, DbFault> {
    let mut found = None;
    store.look(&mut |repos| {
        let access = repos.agents().token(&token_hash(token), now)?;
        let access = access.filter(|it| asked::resource(Some(&it.resource), origin).is_some());
        let Some(access) = access else {
            return Ok(());
        };
        if let Some(grant) = repos.agents().grant(&access.grant, now)? {
            let (roles, held_back) = recovery::roles_without_sign_in(&grant.person, repos)?;
            found = Some((grant, roles, held_back));
        }
        Ok(())
    })?;
    let Some((grant, roles, held_back)) = found else {
        return Ok(Caller::VISITOR);
    };
    if grant
        .last_used_at
        .is_none_or(|at| after(at, SEEN_EVERY) <= now)
    {
        store.change(&mut |repos| {
            repos.agents().used(&grant.id, now)?;
            Ok(Ending::Keep)
        })?;
    }
    Ok(Caller {
        actor: Actor::Agent {
            person: grant.person,
            roles,
            held_back,
            grant: grant.id,
            scopes: grant.scopes,
        },
        session: None,
        at_box: None,
        page: None,
        connection: Connection::Unknown,
        network: None,
        desk: None,
    })
}

/// Ends what a person let a program do.
fn stop(grant: &GrantRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.agents().end_grant(&grant.id, ask.now)?;
    let event = DomainEvent::AgentStopped {
        person: grant.person.clone(),
        grant: grant.id.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

/// Every program and every key of one person, or of everyone.
pub(crate) fn stop_all(
    whose: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    for grant in repos.agents().grants(whose, ask.now)? {
        stop(&grant, repos, ask)?;
    }
    // Also those whose program has not come for its first token yet.
    repos.agents().end_grants(whose, ask.now)
}

fn runs_the_company() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

/// Whose grants the caller sees: `None` for all.
fn whose<'a>(ask: &'a Ask<'_>) -> Result<Option<&'a Id<Person>>, Stop> {
    let all = ask.actor.meets(&runs_the_company()).is_ok();
    Ok(if all { None } else { Some(ask.person()?) })
}

struct Allowed {
    program: String,
    scopes: Vec<ApiScope>,
    days: u16,
}

/// Writes down the yes of the person who asks.
fn allow(
    new: Allowed,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(Id<ApiGrant>, Timestamp), Stop> {
    let days = SignedDuration::from_hours(i64::from(new.days).saturating_mul(24));
    let grant = NewGrant {
        id: ask.new_id()?,
        program: new.program,
        person: ask.person()?.clone(),
        scopes: new.scopes,
        at: ask.now,
        expires_at: after(ask.now, days),
    };
    repos.agents().add_grant(&grant)?;
    let event = DomainEvent::AgentAllowed {
        person: grant.person,
        grant: grant.id.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    tell(ask.person()?, Notice::ProgramAllowed, repos, ask)?;
    Ok((grant.id, grant.expires_at))
}

fn check_choice(scopes: &[ApiScope], days: u16, from: &[ApiScope]) -> Form {
    let mut form = Form::default();
    let all_known = scopes.iter().all(|scope| from.contains(scope));
    form.check("scopes", !scopes.is_empty() && all_known);
    form.check("days", (1..=LONGEST_DAYS).contains(&days));
    form
}

impl Query for GetAccessAsked {
    type Answer = AccessAsked;
    const FACTS: Facts = Facts {
        name: "get_access_asked",
        path: "/api/v1/agents/asked",
        title: "What a program asks for",
        description: "Reads the address that a program sent the person here with, for the page that asks them.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    /// Nobody wrote this program down.
    fn example() -> Self {
        Self {
            client_id: "apc_00000000010000000000000000".to_owned(),
            redirect_uri: "http://127.0.0.1:4711/back".to_owned(),
            response_type: Some("code".to_owned()),
            scope: Some("read_studio draft".to_owned()),
            state: Some("abc".to_owned()),
            code_challenge: Some("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM".to_owned()),
            code_challenge_method: Some("S256".to_owned()),
            resource: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AccessAsked, Stop> {
        ask.check_not_held_back()?;
        let program = asked::program_of(self, repos, ask)?;
        Ok(match asked::check(program, self, ask) {
            Ok(checked) => AccessAsked::Ask(asked::info(checked, self, ask)?),
            Err(word) => AccessAsked::Back {
                address: asked::way_back(self, ("error", word), ask),
            },
        })
    }
}

impl Command for AllowAgent {
    type Done = AgentAllowed;
    const FACTS: Facts = Facts {
        name: "allow_agent",
        path: "/api/v1/agents/allow",
        title: "Let a program act for me",
        description: "Gives a program some of what it asked for, until a day. It never gets more than the person may do themselves. Someone who works here shows a second factor first. The person is told by email.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            asked: GetAccessAsked::example(),
            scopes: vec![ApiScope::ReadStudio, ApiScope::Draft],
            days: 90,
        }
    }

    fn needs(&self) -> Need {
        // It may act for months, so a colleague's open mailbox must not be enough.
        Need::Strong(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AgentAllowed, Stop> {
        ask.check_not_held_back()?;
        let program = asked::program_of(&self.asked, repos, ask)?;
        let checked = asked::check(program, &self.asked, ask);
        let checked = checked.map_err(|_| ProblemCode::UnreadableRequest)?;
        check_choice(&self.scopes, self.days, &checked.scopes).finish()?;
        let is_built_in = built_in(&checked.program.id, ask.origin).is_some();
        if ask.outside.is_some() || is_built_in {
            // Both kinds are known without anyone who wrote them down.
            let (program, kind) = (&checked.program, ProgramKind::MetadataDocument);
            let by = ask.person()?;
            repos.agents().save_program(program, kind, by, ask.now)?;
        }
        let new = Allowed {
            program: checked.program.id,
            scopes: self.scopes.clone(),
            days: self.days,
        };
        let (grant, _) = allow(new, repos, ask)?;
        let secret = token(ask.random());
        let lasts = if asked::shows_code(&self.asked, ask.origin) {
            SHOWN_CODE_LASTS
        } else {
            AUTH_CODE_LASTS
        };
        let code = AuthCode {
            grant,
            challenge: checked.challenge,
            returns_to: self.asked.redirect_uri.clone(),
            resource: checked.resource,
            expires_at: after(ask.now, lasts),
            used_at: None,
        };
        let hash = token_hash(secret.reveal());
        repos.agents().add_code(&hash, &code)?;
        let address = asked::way_back(&self.asked, ("code", secret.reveal()), ask);
        Ok(AgentAllowed {
            address: Token(Secret::new(address)),
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListGrants {}

impl Query for ListGrants {
    type Answer = Grants;
    const FACTS: Facts = Facts {
        name: "list_grants",
        path: "/api/v1/agents/grants",
        title: "Programs that may act for someone",
        description: "Which programs act for the caller or, for who runs the company, for anyone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Grants, Stop> {
        let rows = repos.agents().grants(whose(ask)?, ask.now)?;
        let items = rows.into_iter().map(|row| GrantInfo {
            api_grant_id: row.id,
            program: row.program_name,
            is_key: row.kind == ProgramKind::Key,
            person_id: row.person,
            person_name: row.person_name,
            scopes: row.scopes,
            granted_at: row.granted_at,
            last_used_at: row.last_used_at,
            expires_at: row.expires_at,
        });
        Ok(Grants {
            items: items.collect(),
            address: format!("{}/mcp", ask.origin),
            scopes: asked::of_use(ask.actor),
        })
    }
}

impl Command for EndGrant {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_grant",
        path: "/api/v1/agents/grants/end",
        title: "Stop a program",
        description: "The program can do nothing more from now on.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            api_grant_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let found = repos.agents().grant(&self.api_grant_id, ask.now)?;
        Ok(found.map_or_else(About::default, |grant| About {
            owner: Some(grant.person),
            ..About::default()
        }))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let whose = whose(ask)?;
        let found = repos.agents().grant(&self.api_grant_id, ask.now)?;
        let found = found.filter(|grant| whose.is_none_or(|person| *person == grant.person));
        stop(&found.ok_or(ProblemCode::NotFound)?, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for StopAgents {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "stop_agents",
        path: "/api/v1/agents/grants/stop-all",
        title: "Stop all programs",
        description: "Ends every grant and every API key: one's own, or those of everyone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self { everyone: false }
    }

    fn needs(&self) -> Need {
        if self.everyone {
            runs_the_company()
        } else {
            Need::SignedIn
        }
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let runs_it = self.everyone.then_some(Permission::CompanyEdit);
        Ok(About {
            takes_company: runs_it.into_iter().collect(),
            ..about::takes(vec![], self.risk())
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let whose = if self.everyone {
            None
        } else {
            Some(ask.person()?)
        };
        stop_all(whose, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for CreateApiKey {
    type Done = ApiKeyMade;
    const FACTS: Facts = Facts {
        name: "create_api_key",
        path: "/api/v1/agents/keys/create",
        title: "Make an API key",
        description: "For a server that acts without anyone at a browser. It acts for the person who made it, and is shown once.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            name: "Our own website".into(),
            scopes: vec![ApiScope::ReadPublic],
            days: 365.into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(runs_the_company()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ApiKeyMade, Stop> {
        ask.check_not_held_back()?;
        let mut form = check_choice(&self.scopes, self.days.get(), &asked::of_use(ask.actor));
        let program = Program {
            id: ask.new_id::<ApiClient>()?.to_string(),
            name: form.words("name", &self.name),
            returns: Vec::new(),
        };
        form.finish()?;
        let by = ask.person()?;
        repos
            .agents()
            .save_program(&program, ProgramKind::Key, by, ask.now)?;
        let new = Allowed {
            program: program.id,
            scopes: self.scopes.clone(),
            days: self.days.get(),
        };
        let (grant, expires_at) = allow(new, repos, ask)?;
        // It is in use from the start.
        repos.agents().set_refresh(&grant, 1, ask.now)?;
        let key = format!("{KEY}{}", token(ask.random()).reveal());
        let access = AccessToken {
            grant: grant.clone(),
            resource: ask.origin.to_owned(),
            expires_at,
        };
        repos.agents().add_token(&token_hash(&key), &access)?;
        Ok(ApiKeyMade {
            api_grant_id: grant,
            key: Token(Secret::new(key)),
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPrograms {}

fn info(program: Program) -> ProgramInfo {
    ProgramInfo {
        client_id: program.id,
        name: program.name,
        redirect_uris: program.returns,
    }
}

impl Query for ListPrograms {
    type Answer = Programs;
    const FACTS: Facts = Facts {
        name: "list_programs",
        path: "/api/v1/agents/programs",
        title: "Programs written down here",
        description: "Those that do not describe themselves at an address of their own.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        runs_the_company()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Programs, Stop> {
        let programs = repos.agents().programs()?;
        Ok(Programs {
            items: programs.into_iter().map(info).collect(),
        })
    }
}

fn note_programs(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let event = DomainEvent::ProgramsChanged;
    repos.events().add(&event, ask.actor, ask.now)
}

impl Command for AddProgram {
    type Done = ProgramInfo;
    const FACTS: Facts = Facts {
        name: "add_program",
        path: "/api/v1/agents/programs/add",
        title: "Write a program down",
        description: "Lets a program that does not describe itself ask people for access. Each person still decides.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            name: "Our assistant".into(),
            redirect_uris: vec!["https://assistant.example/back".into()],
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(runs_the_company()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ProgramInfo, Stop> {
        let mut form = Form::default();
        let name = form.words("name", &self.name);
        let returns = self.redirect_uris.iter();
        let returns: Vec<_> = returns
            .map(|address| form.words("redirect_uris", address))
            .collect();
        let fits = (1..=MOST_RETURNS).contains(&returns.len())
            && returns.iter().all(|address| returns_to(address).is_some());
        form.check("redirect_uris", fits);
        form.finish()?;
        let program = Program {
            id: ask.new_id::<ApiClient>()?.to_string(),
            name,
            returns,
        };
        let by = ask.person()?;
        repos
            .agents()
            .save_program(&program, ProgramKind::Registered, by, ask.now)?;
        note_programs(repos, ask)?;
        Ok(info(program))
    }
}

impl Command for RemoveProgram {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_program",
        path: "/api/v1/agents/programs/remove",
        title: "Remove a program",
        description: "It can ask nobody any more, and all that people let it do ends.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            client_id: "apc_00000000010000000000000000".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        runs_the_company()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let program = repos.agents().program(&self.client_id)?;
        let program = program.ok_or(ProblemCode::NotFound)?;
        repos.agents().archive_program(&program.id, ask.now)?;
        note_programs(repos, ask)?;
        Ok(Done {})
    }
}
