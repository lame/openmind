//! Who works here, in which roles, and the roles that the company puts together itself.

use std::collections::BTreeSet;

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::team::{
    ArchiveRole, ChangeRole, CreateRole, CustomRoleInfo, GiveRole, GivenRole, HeldRole as Shown,
    NamedRole, RoleChoice, RoleCreated, RoleGiven, Roles, TakeRole, Team, TeamMember,
};
use openmind_contract::typed::Held;
use openmind_core::access::{Actor, HeldRole, Need, Permission, Role, RoleAt, Scope};
use openmind_core::contact::Email;
use openmind_core::id::{CustomRole, Id, Person, Studio};
use openmind_core::role::{CannotGive, may_give};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::team::{CustomRoleRow, Grant, NewGrant};
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::contacts::end_with_role;
use crate::form::Form;
use crate::letting_in::open_only_with;

fn sees() -> Need {
    Need::Can(Permission::RolesEdit, Scope::Company)
}

fn changes() -> Need {
    Need::Strong(Box::new(sees()))
}

pub fn studio_of(role: &RoleAt) -> Option<Id<Studio>> {
    match &role.at {
        Scope::Company => None,
        Scope::Studio(studio) => Some(studio.clone()),
    }
}

/// Everyone who owns the company, or one of its studios.
pub(crate) fn owners(repos: &dyn Repos) -> Result<BTreeSet<Id<Person>>, DbFault> {
    let grants = repos.team().grants()?.into_iter();
    let owners = grants.filter(|grant| grant.held.role == HeldRole::Named(Role::Owner));
    Ok(owners.map(|grant| grant.person).collect())
}

/// As it goes over the wire.
pub fn held(role: &RoleAt) -> Shown {
    let (choice, custom_name) = match &role.role {
        HeldRole::Named(role) => (RoleChoice::Named { role: *role }, None),
        HeldRole::Custom { id, name, .. } => {
            let custom_role_id = id.clone();
            (RoleChoice::Custom { custom_role_id }, Some(name.clone()))
        }
    };
    Shown {
        role: choice,
        custom_name,
        studio_id: studio_of(role),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTeam {}

impl Query for ListTeam {
    type Answer = Team;
    const FACTS: Facts = Facts {
        name: "list_team",
        path: "/api/v1/team",
        title: "Who works here",
        description: "Everyone who holds a role, with their roles.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        sees()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Team, Stop> {
        let mut items: Vec<TeamMember> = Vec::new();
        for grant in repos.team().grants()? {
            let role = GivenRole {
                role_grant_id: grant.id,
                held: held(&grant.held),
            };
            match items.last_mut() {
                Some(last) if last.person_id == grant.person => last.roles.push(role),
                Some(_) | None => items.push(TeamMember {
                    person_id: grant.person,
                    given_name: grant.name.given,
                    family_name: grant.name.family,
                    roles: vec![role],
                }),
            }
        }
        Ok(Team { items })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListRoles {}

impl Query for ListRoles {
    type Answer = Roles;
    const FACTS: Facts = Facts {
        name: "list_roles",
        path: "/api/v1/roles",
        title: "The roles there are",
        description: "The roles that every company has, those that this one made, and what a role can hold.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        sees()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Roles, Stop> {
        let custom = repos.team().custom_roles()?.into_iter();
        let custom = custom.map(|row| CustomRoleInfo {
            custom_role_id: row.id,
            name: row.name,
            permissions: row.permissions,
            version: row.version,
        });
        let all = || Permission::ALL.into_iter();
        let named = Role::ALL.into_iter().map(|role| NamedRole {
            role,
            permissions: all().filter(|one| role.holds(*one)).collect(),
        });
        Ok(Roles {
            named: named.collect(),
            custom: custom.collect(),
            can_pick: all().filter(|one| !one.is_for_administrators()).collect(),
        })
    }
}

/// The name and the permissions of a role, if they are fit for one. `own` is the role itself, whose
/// name is not taken.
fn checked(
    (name, permissions): (&str, &[Permission]),
    own: Option<&Id<CustomRole>>,
    rows: &[CustomRoleRow],
) -> Result<(String, Vec<Permission>), Refusal> {
    let mut form = Form::default();
    let others = rows.iter().filter(|row| Some(&row.id) != own);
    let name = form.new_name("name", name, others.map(|row| row.name.as_str()));
    let mut permissions = permissions.to_vec();
    permissions.sort();
    permissions.dedup();
    let fits = permissions.iter().all(|one| !one.is_for_administrators());
    form.check("permissions", fits && !permissions.is_empty());
    form.finish()?;
    Ok((name, permissions))
}

fn custom_role(id: &Id<CustomRole>, repos: &dyn Repos) -> Result<CustomRoleRow, Stop> {
    let mut rows = repos.team().custom_roles()?.into_iter();
    let row = rows.find(|row| row.id == *id);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

impl Command for CreateRole {
    type Done = RoleCreated;
    const FACTS: Facts = Facts {
        name: "create_role",
        path: "/api/v1/roles/create",
        title: "Make a role",
        description: "Makes a role with a name and the permissions the company picks. It can never hold what is only for owners and admins.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            name: "Weekend desk".into(),
            permissions: vec![Permission::PeopleView, Permission::PeopleEdit],
        }
    }

    fn needs(&self) -> Need {
        changes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RoleCreated, Stop> {
        let rows = repos.team().custom_roles()?;
        let (name, permissions) = checked((self.name.as_typed(), &self.permissions), None, &rows)?;
        let role = CustomRoleRow {
            id: ask.new_id()?,
            name,
            permissions,
            version: 1,
        };
        repos.team().add_custom_role(&role, ask.now)?;
        let custom_role_id = role.id;
        let event = DomainEvent::CustomRoleSaved {
            role: custom_role_id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(RoleCreated { custom_role_id })
    }
}

impl Command for ChangeRole {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_role",
        path: "/api/v1/roles/change",
        title: "Change a role",
        description: "Replaces the name and the permissions of a role that the company made. It counts at once for everyone who holds it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            custom_role_id: Id::example(1),
            name: "Weekend desk".into(),
            permissions: vec![Permission::PeopleView, Permission::PeopleEdit],
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        changes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let id = custom_role(&self.custom_role_id, repos)?.id;
        let rows = repos.team().custom_roles()?;
        let (name, permissions) =
            checked((self.name.as_typed(), &self.permissions), Some(&id), &rows)?;
        let role = CustomRoleRow {
            id,
            name,
            permissions,
            version: self.version,
        };
        if repos.team().change_custom_role(&role)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let event = DomainEvent::CustomRoleSaved { role: role.id };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for ArchiveRole {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_role",
        path: "/api/v1/roles/archive",
        title: "Remove a role",
        description: "Removes a role that the company made, once nobody holds it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            custom_role_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        changes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let role = custom_role(&self.custom_role_id, repos)?.id;
        let holds =
            |grant: &Grant| matches!(&grant.held.role, HeldRole::Custom { id, .. } if *id == role);
        if repos.team().grants()?.iter().any(holds) {
            return Err(ProblemCode::InUse.into());
        }
        repos.team().archive_custom_role(&role, ask.now)?;
        let event = DomainEvent::CustomRoleArchived { role };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// The role that was chosen, with what it holds today.
fn chosen(command: &GiveRole, repos: &dyn Repos) -> Result<RoleAt, Stop> {
    let role = match &command.role {
        RoleChoice::Named { role } => HeldRole::Named(*role),
        RoleChoice::Custom { custom_role_id } => {
            let row = custom_role(custom_role_id, repos)?;
            HeldRole::Custom {
                id: row.id,
                name: row.name,
                permissions: row.permissions,
            }
        }
    };
    let at = match &command.studio_id {
        None => Scope::Company,
        Some(studio) if repos.company().has_studio(studio)? => Scope::Studio(studio.clone()),
        Some(_) => return Err(ProblemCode::NotFound.into()),
    };
    Ok(RoleAt { role, at })
}

/// Refuses unless who asks may give this role, which is also what taking it away needs.
fn check_may_give(role: &RoleAt, ask: &Ask<'_>) -> Result<(), Refusal> {
    let own: &[RoleAt] = match ask.actor {
        Actor::Visitor | Actor::OnSite { .. } | Actor::Job(_) => &[],
        Actor::Person { roles, .. } | Actor::Agent { roles, .. } => roles,
    };
    may_give(own, role).map_err(|cannot| match cannot {
        CannotGive::WholeCompany => Refusal::fields(&[("studio_id", FieldCode::WrongForm)]),
        CannotGive::OnlyOwners | CannotGive::NotHeld => ProblemCode::NotAllowed.into(),
    })
}

/// Whether the role goes with the one email that opens the account: the first one does, and that of
/// an owner, because from then on others change how they are reached.
fn takes_email(held: &[RoleAt], new: &RoleAt) -> bool {
    held.is_empty() || is_for_owner(new) && !held.iter().any(is_for_owner)
}

fn own_email(
    typed: &impl Held<Value = Option<Email>>,
    is_needed: bool,
) -> Result<Option<Email>, Refusal> {
    match (Form::default().take("email", typed)?, is_needed) {
        (Some(email), true) => Ok(Some(email)),
        (None, true) => Err(Refusal::fields(&[("email", FieldCode::Missing)])),
        (Some(_), false) => Err(Refusal::fields(&[("email", FieldCode::WrongForm)])),
        (None, false) => Ok(None),
    }
}

impl Command for GiveRole {
    type Done = RoleGiven;
    const FACTS: Facts = Facts {
        name: "give_role",
        path: "/api/v1/team/give-role",
        title: "Give someone a role",
        description: "Gives a role to someone, in one studio or in the whole company. Nobody can give more than they have, and only an owner makes another owner. With their first role, and with that of an owner, goes the one email with which they sign in. Every other way into their account ends, and all of their emails are told.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            role: RoleChoice::Named {
                role: Role::FrontDesk,
            },
            studio_id: None,
            email: Some("ana@example.com".into()),
        }
    }

    fn needs(&self) -> Need {
        changes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        if !repos.people().is_active(&self.person_id)? {
            return Ok(About::default());
        }
        let role = match chosen(self, repos) {
            Ok(role) => role,
            Err(Stop::Db(fault)) => return Err(fault.into()),
            Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => return Ok(About::default()),
        };
        Ok(About {
            places: vec![Scope::Company],
            role: Some(role),
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RoleGiven, Stop> {
        let person = &self.person_id;
        if !repos.people().is_active(person)? {
            return Err(ProblemCode::NotFound.into());
        }
        let role = chosen(self, repos)?;
        check_may_give(&role, ask)?;
        let held = repos.people().roles(person)?;
        if held.contains(&role) {
            return Err(ProblemCode::AlreadyThere.into());
        }
        let email = own_email(&self.email, takes_email(&held, &role))?;
        if let Some(email) = email {
            open_only_with(person, &email, repos, ask)?;
        }
        let grant = NewGrant {
            id: ask.new_id()?,
            person: person.clone(),
            role,
            by: Some(ask.person()?.clone()),
        };
        repos.team().give(&grant, ask.now)?;
        let role_grant_id = grant.id;
        let event = DomainEvent::RoleGiven {
            person: grant.person,
            grant: role_grant_id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(RoleGiven { role_grant_id })
    }
}

fn is_for_owner(role: &RoleAt) -> bool {
    role.role == HeldRole::Named(Role::Owner)
}

fn is_owner(grant: &Grant) -> bool {
    is_for_owner(&grant.held)
}

impl Command for TakeRole {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "take_role",
        path: "/api/v1/team/take-role",
        title: "Take a role away",
        description: "Takes a role away from someone. It counts at once. The last owner stays.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            role_grant_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        changes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let grants = repos.team().grants()?;
        let found = grants.iter().find(|grant| grant.id == self.role_grant_id);
        let Some(grant) = found else {
            return Ok(About::default());
        };
        Ok(About {
            places: vec![Scope::Company],
            role: Some(grant.held.clone()),
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let grants = repos.team().grants()?;
        let grant = grants
            .iter()
            .find(|grant| grant.id == self.role_grant_id)
            .ok_or(ProblemCode::NotFound)?;
        check_may_give(&grant.held, ask)?;
        let other_owner = |other: &Grant| is_owner(other) && other.id != grant.id;
        if is_owner(grant) && !grants.iter().any(other_owner) {
            return Err(ProblemCode::LastOwner.into());
        }
        repos.team().take(&grant.id, ask.now)?;
        if repos.people().roles(&grant.person)?.is_empty() {
            end_with_role(&grant.person, repos, ask)?;
            // It would count again with a later role.
            repos.desk_computers().remove_pin(&grant.person)?;
        }
        let event = DomainEvent::RoleTaken {
            person: grant.person.clone(),
            grant: grant.id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
