//! Who gives which role to whom, and what the role lets them do from then on.

use std::cell::Cell;

use openmind_contract::me::{HeldPermission, Me};
use openmind_contract::problem::Problem;
use openmind_contract::team::{
    ArchiveRole, ChangeRole, CreateRole, GiveRole, RoleChoice, RoleCreated, RoleGiven, Roles,
    TakeRole, Team,
};
use openmind_core::access::Permission;
use openmind_core::id::{CustomRole, Studio as StudioKind};
use openmind_ports::repos::Store;

use super::second_factor::read;
use super::*;
use crate::me::GetMe;
use crate::team::{ListRoles, ListTeam};

/// A studio with Ana, its owner, and with Bo and Cy, who hold no role yet.
pub struct Office {
    pub studio: Studio,
    pub now: Timestamp,
    presses: Cell<u32>,
}

pub const ANA: u8 = 1;
pub const BO: u8 = 2;
pub const CY: u8 = 3;

impl Office {
    pub fn open() -> Self {
        let studio = Studio::set_up();
        studio.script(
            "INSERT INTO studios VALUES
               ('stu_00000000010000000000000000', 'both', 'mer_1', 'x', 'X', 'America/New_York',
                'en', '{}', 'open', 0);
             INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('per_00000000020000000000000000', 'Bo', 'Eng', 'active', 0, 0),
               ('per_00000000030000000000000000', 'Cy', 'Fox', 'active', 0, 0),
               ('per_00000000040000000000000000', 'Di', 'Gil', 'archived', 0, 0);
             INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
             VALUES ('rol_00000000990000000000000000', 'per_00000000010000000000000000', 'owner', 0);",
        );
        Self {
            studio,
            now: "2027-01-05T14:00:00Z".parse().unwrap(),
            presses: Cell::default(),
        }
    }

    fn person(&self, number: u8) -> Actor {
        let mut roles = Vec::new();
        let store = &self.studio.store;
        let found = store.look(&mut |repos| {
            roles = repos.people().roles(&id(number))?;
            Ok(())
        });
        found.unwrap();
        Actor::Person {
            id: id(number),
            roles,
            strength: Strength::Strong,
        }
    }

    pub fn act<C: Command>(&self, person: u8, command: &C) -> Outcome {
        self.presses.set(self.presses.get().saturating_add(1));
        let key = format!("press-number-{:05}", self.presses.get());
        let sent = Sent {
            input: &serde_json::to_string(command).unwrap(),
            idempotency_key: Some(&key),
        };
        let actor = self.person(person);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        execute::<C>(&self.studio.store, &ask, sent)
    }

    pub fn look<Q: Query>(&self, person: u8) -> Outcome {
        let actor = self.person(person);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        answer::<Q>(&self.studio.store, &ask, NOTHING)
    }

    pub fn me(&self, person: u8) -> Me {
        read(self.look::<GetMe>(person))
    }

    pub fn give(&self, by: u8, to: u8, role: Role, studio: Option<u8>) -> Outcome {
        self.act(by, &give(to, RoleChoice::Named { role }, studio))
    }

    fn weekend_desk(&self) -> Id<CustomRole> {
        let made: RoleCreated = read(self.act(ANA, &CreateRole::example()));
        made.custom_role_id
    }
}

fn give(to: u8, role: RoleChoice, studio: Option<u8>) -> GiveRole {
    GiveRole {
        person_id: id(to),
        role,
        studio_id: studio.map(id),
    }
}

fn wrong(outcome: Outcome) -> Vec<(String, FieldCode)> {
    let Problem { fields, .. } = outcome.unwrap_err().problem;
    fields.into_iter().map(|it| (it.field, it.code)).collect()
}

#[test]
fn a_role_counts_as_soon_as_it_is_given_and_no_longer_once_it_is_taken() {
    let office = Office::open();
    assert_eq!(
        code(office.look::<ListTeam>(BO)),
        Some(ProblemCode::NotAllowed)
    );
    let given: RoleGiven = read(office.give(ANA, BO, Role::Admin, None));
    let team: Team = read(office.look::<ListTeam>(BO));
    let names: Vec<_> = team.items.iter().map(|one| &one.given_name).collect();
    assert_eq!(names, ["Ana", "Bo"]);
    let role_grant_id = given.role_grant_id;
    assert!(office.act(BO, &TakeRole { role_grant_id }).is_ok());
    assert_eq!(
        code(office.look::<ListTeam>(BO)),
        Some(ProblemCode::NotAllowed)
    );
    let events = "SELECT count(*) AS n FROM events WHERE kind IN ('RoleGiven', 'RoleTaken')";
    assert_eq!(office.studio.count(events), 2);
}

#[test]
fn only_an_owner_makes_or_unmakes_an_owner_and_the_last_one_stays() {
    let office = Office::open();
    assert!(office.give(ANA, BO, Role::Admin, None).is_ok());
    let by_admin = office.give(BO, CY, Role::Owner, None);
    assert_eq!(code(by_admin), Some(ProblemCode::NotAllowed));
    let second: RoleGiven = read(office.give(ANA, CY, Role::Owner, None));
    let take = TakeRole {
        role_grant_id: second.role_grant_id,
    };
    assert_eq!(code(office.act(BO, &take)), Some(ProblemCode::NotAllowed));
    assert!(office.act(ANA, &take).is_ok());

    let team: Team = read(office.look::<ListTeam>(ANA));
    let ana = team.items.iter().find(|one| one.given_name == "Ana");
    let last = TakeRole {
        role_grant_id: ana.unwrap().roles[0].role_grant_id.clone(),
    };
    assert_eq!(code(office.act(ANA, &last)), Some(ProblemCode::LastOwner));
}

#[test]
fn a_role_is_given_once_to_someone_who_is_here_in_a_studio_that_is_open() {
    let office = Office::open();
    let desk = |to, studio| office.give(ANA, to, Role::FrontDesk, studio);
    assert!(desk(BO, Some(1)).is_ok());
    assert_eq!(code(desk(BO, Some(1))), Some(ProblemCode::AlreadyThere));
    assert_eq!(code(desk(BO, Some(9))), Some(ProblemCode::NotFound));
    assert_eq!(
        code(desk(4, None)),
        Some(ProblemCode::NotFound),
        "an archived person"
    );
    let half = office.give(ANA, BO, Role::Admin, Some(1));
    assert_eq!(
        wrong(half),
        [("studio_id".to_owned(), FieldCode::WrongForm)]
    );
}

#[test]
fn a_role_of_the_company_gives_what_was_picked_and_a_change_counts_at_once() {
    let office = Office::open();
    let custom_role_id = office.weekend_desk();
    let role = RoleChoice::Custom {
        custom_role_id: custom_role_id.clone(),
    };
    assert!(office.act(ANA, &give(BO, role, Some(1))).is_ok());
    let held = |permission, studio: Option<u8>| HeldPermission {
        permission,
        studio_id: studio.map(id::<StudioKind>),
    };
    let me = office.me(BO);
    assert_eq!(me.roles[0].custom_name.as_deref(), Some("Weekend desk"));
    assert_eq!(
        me.permissions,
        [
            held(Permission::PeopleView, Some(1)),
            held(Permission::PeopleEdit, Some(1))
        ]
    );

    let change = ChangeRole {
        custom_role_id: custom_role_id.clone(),
        name: "weekend desk".to_owned(),
        permissions: vec![Permission::PeopleView],
        version: 1,
    };
    assert!(office.act(ANA, &change).is_ok());
    let late = office.act(ANA, &change);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    assert!(office.give(ANA, BO, Role::Manager, None).is_ok());
    assert_eq!(
        office.me(BO).permissions,
        [
            held(Permission::PeopleView, None),
            held(Permission::PeopleEdit, None)
        ],
        "the wider role covers the studio"
    );
    let archive = ArchiveRole { custom_role_id };
    assert_eq!(code(office.act(ANA, &archive)), Some(ProblemCode::InUse));
}

#[test]
fn a_role_that_nobody_holds_can_go_and_its_name_is_free_again() {
    let office = Office::open();
    let custom_role_id = office.weekend_desk();
    let taken = office.act(ANA, &CreateRole::example());
    assert_eq!(wrong(taken), [("name".to_owned(), FieldCode::Taken)]);
    let archive = ArchiveRole { custom_role_id };
    assert!(office.act(ANA, &archive).is_ok());
    office.weekend_desk();
    let roles: Roles = read(office.look::<ListRoles>(ANA));
    assert_eq!(roles.custom.len(), 1);
}

#[test]
fn a_role_of_the_company_never_holds_what_is_for_administrators() {
    let office = Office::open();
    let roles: Roles = read(office.look::<ListRoles>(ANA));
    assert!(!roles.can_pick.contains(&Permission::RolesEdit));
    let permissions = |list: &[Permission]| CreateRole {
        permissions: list.to_vec(),
        ..CreateRole::example()
    };
    for list in [&[][..], &[Permission::PeopleView, Permission::RolesEdit]] {
        let made = office.act(ANA, &permissions(list));
        assert_eq!(
            wrong(made),
            [("permissions".to_owned(), FieldCode::WrongForm)]
        );
    }
}
