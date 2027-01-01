//! Who gives which role to whom, and what the role lets them do from then on.

use openmind_contract::me::HeldPermission;
use openmind_contract::team::{
    ArchiveRole, ChangeRole, CreateRole, RoleChoice, RoleCreated, RoleGiven, Roles, TakeRole, Team,
};
use openmind_core::access::Permission;
use openmind_core::id::{CustomRole, Studio as StudioKind};

use super::office::{ANA, BO, CY, Office, give, wrong};
use super::second_factor::read;
use super::*;
use crate::team::{ListRoles, ListTeam};

impl Office {
    fn weekend_desk(&self) -> Id<CustomRole> {
        let made: RoleCreated = read(self.act(ANA, &CreateRole::example()));
        made.custom_role_id
    }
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
    assert!(office.gives(ANA, give(BO, role, Some(1))).is_ok());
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
    assert!(office.give(ANA, BO, Role::FrontDesk, None).is_ok());
    assert_eq!(
        office.me(BO).permissions,
        [
            held(Permission::ScheduleView, None),
            held(Permission::PeopleView, None),
            held(Permission::PeopleEdit, None),
            held(Permission::BookingsEdit, None),
            held(Permission::SalesCreate, None),
            held(Permission::TasksEdit, None)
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
