//! What people see and change about themselves.

use openmind_contract::me::{
    Done, EndSession, HeldPermission, Me, SessionInfo, Sessions, SignOut, UpdateMe,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, Need, Permission, RoleAt, Strength};
use openmind_core::id::{AuthSession, Id, Person};
use openmind_ports::database::DbFault;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, SessionChange, Stop};
use crate::desk_computers::at_desk;
use crate::form::Form;
use crate::levels::level_now;
use crate::sign_in::on_site;
use crate::sign_in::second_step::ways;
use crate::team::{held, studio_of};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMe {}

impl Query for GetMe {
    type Answer = Me;
    const FACTS: Facts = Facts {
        name: "get_me",
        path: "/api/v1/me",
        title: "Who is signed in",
        description: "The name and roles of the person who asks.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Me, Stop> {
        let person = ask.person()?;
        let name = repos.people().name(person)?.ok_or(ProblemCode::NotFound)?;
        let (roles, strong) = match ask.actor {
            Actor::Visitor | Actor::OnSite { .. } | Actor::Job(_) => (&[][..], false),
            Actor::Person {
                roles, strength, ..
            } => (roles.as_slice(), *strength == Strength::Strong),
            Actor::Agent { roles, .. } => (roles.as_slice(), false),
        };
        Ok(Me {
            person_id: person.clone(),
            given_name: name.given,
            family_name: name.family,
            roles: roles.iter().map(held).collect(),
            permissions: permissions(roles),
            level: level_now(repos, person, ask.now)?,
            has_password: repos.factors().password(person)?.is_some(),
            second_ways: ways(repos, person)?,
            strong,
            needs_second_factor: ask.actor.is_held_back() && !ask.actor.is_at_desk(),
            has_desk_pin: repos.desk_computers().pin(person)?.is_some(),
            desk: at_desk(repos, ask)?,
        })
    }
}

/// Each permission once: for the whole company, or else for each studio.
fn permissions(roles: &[RoleAt]) -> Vec<HeldPermission> {
    let of = |permission: Permission| {
        let givers = roles.iter().filter(move |held| held.role.holds(permission));
        let mut studios: Vec<_> = givers.map(studio_of).collect();
        studios.sort();
        studios.dedup();
        if studios.first() == Some(&None) {
            studios.truncate(1);
        }
        studios.into_iter().map(move |studio_id| HeldPermission {
            permission,
            studio_id,
        })
    };
    Permission::ALL.into_iter().flat_map(of).collect()
}

impl Command for UpdateMe {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "update_me",
        path: "/api/v1/me/update",
        title: "Change my name",
        description: "Replaces the name of the person who asks.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            given_name: "Ana".into(),
            family_name: "Diaz".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let mut form = Form::default();
        let name = PersonName {
            given: form.words("given_name", &self.given_name),
            family: form.words("family_name", &self.family_name),
        };
        form.finish()?;
        repos.people().rename(person, &name, ask.now)?;
        let person = person.clone();
        let event = DomainEvent::PersonChanged { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSessions {}

impl Query for ListSessions {
    type Answer = Sessions;
    const FACTS: Facts = Facts {
        name: "list_sessions",
        path: "/api/v1/auth/sessions",
        title: "Where I am signed in",
        description: "The browsers and phones where the person who asks is signed in.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Sessions, Stop> {
        Ok(sessions(ask.person()?, repos, ask)?)
    }
}

/// Where someone is signed in now, here and on the studio's websites.
pub(crate) fn sessions(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Sessions, DbFault> {
    let rows = repos.sign_in().sessions_of(person, ask.now)?;
    let items = rows.into_iter().map(|row| SessionInfo {
        current: ask.session == Some(&row.id),
        session_id: row.id,
        client: row.client,
        proof: row.proof,
        created_at: row.created_at,
        last_seen_at: row.last_seen_at,
    });
    Ok(Sessions {
        items: items.collect(),
        sites: on_site::sessions_of(person, repos, ask)?,
    })
}

impl Command for EndSession {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_session",
        path: "/api/v1/auth/sessions/end",
        title: "Sign another device out",
        description: "Ends one sign-in of the person who asks.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    /// It does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        Self {
            session_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        end(&self.session_id, repos, ask)
    }
}

fn end(session: &Id<AuthSession>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let person = ask.person()?;
    if repos.sign_in().end_session(person, session, ask.now)? == 0 {
        return Err(ProblemCode::NotFound.into());
    }
    let event = DomainEvent::SessionEnded {
        person: person.clone(),
        session: session.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for SignOut {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "sign_out",
        path: "/api/v1/auth/sign-out",
        title: "Sign out",
        description: "Ends the sign-in that the request came with.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let session = ask.session.ok_or(ProblemCode::NotFound)?;
        end(session, repos, ask)
    }

    fn session(_done: &Done) -> SessionChange {
        SessionChange::End
    }
}
