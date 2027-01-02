//! What staff do about accounts, contacts, joins, roles and programs.

use openmind_contract::accounts::{AllowSignIn, BlockSignIn, ResetSecondFactor, SignOutPerson};
use openmind_contract::agents::{EndGrant, StopAgents};
use openmind_contract::joining::JoinRecords;
use openmind_contract::linked::{DisconnectApp, StartConnection};
use openmind_contract::moving::{EndMove, GetMove, MakeMoveTicket};
use openmind_contract::people::{
    AddContact, ContactAddress, LetClientIn, MakeMainContact, RemoveContact, RemoveGuardian,
    SetGuardian,
};
use openmind_contract::team::{GiveRole, RoleChoice, TakeRole};
use openmind_core::access::Role;
use openmind_core::linked::LinkedApp;

use super::super::booking::EVE;
use super::super::office::{ANA, BO, Office};
use super::super::*;
use super::{Case, Scene, missing, staff_command, staff_query};

/// Ana is the owner, Cy a client, Hana an admin, Ivy at the desk, and Jo another owner.
const CLIENT: u8 = 3;
const STAFF: u8 = 9;
const ADMIN: u8 = 8;
const OWNER: u8 = 1;

const PEOPLE_AND_THINGS: &str = r#"
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
  ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
  ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
  ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0),
  ('per_00000000080000000000000000', 'Hana', 'Lee', 'active', 0, 0),
  ('per_00000000090000000000000000', 'Ivy', 'Park', 'active', 0, 0),
  ('per_000000000a0000000000000000', 'Jo', 'Kim', 'active', 0, 0);
INSERT INTO custom_roles (custom_role_id, name, permissions_json, version, created_at)
VALUES ('cro_00000000010000000000000000', 'Weekend desk', '["people.view","people.edit"]', 1, 0);
INSERT INTO role_grants (role_grant_id, person_id, role, custom_role_id, studio_id, granted_at)
VALUES
  ('rol_00000000020000000000000000', 'per_00000000090000000000000000', 'front_desk', NULL,
    'stu_00000000010000000000000000', 0),
  ('rol_00000000030000000000000000', 'per_00000000080000000000000000', 'admin', NULL, NULL, 0),
  ('rol_00000000040000000000000000', 'per_00000000080000000000000000', 'manager', NULL, NULL, 0),
  ('rol_00000000050000000000000000', 'per_000000000a0000000000000000', 'owner', NULL, NULL, 0),
  ('rol_00000000060000000000000000', 'per_00000000090000000000000000', 'custom',
    'cro_00000000010000000000000000', NULL, 0);
INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary) VALUES
  ('cnt_00000000010000000000000000', 'per_00000000030000000000000000', 'email', 'cy@example.com', 0, 1),
  ('cnt_00000000020000000000000000', 'per_00000000030000000000000000', 'phone', '+12025550103', 0, 1),
  ('cnt_00000000030000000000000000', 'per_00000000090000000000000000', 'email', 'ivy@example.com', 0, 1),
  ('cnt_00000000040000000000000000', 'per_00000000090000000000000000', 'phone', '+12025550109', 0, 1),
  ('cnt_00000000050000000000000000', 'per_00000000080000000000000000', 'email', 'hana@example.com', 0, 1),
  ('cnt_00000000060000000000000000', 'per_00000000080000000000000000', 'phone', '+12025550108', 0, 1),
  ('cnt_00000000070000000000000000', 'per_00000000010000000000000000', 'email', 'ana@example.com', 0, 1),
  ('cnt_00000000080000000000000000', 'per_00000000010000000000000000', 'phone', '+12025550101', 0, 1);
INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
  ('per_00000000070000000000000000', 'per_00000000060000000000000000', 1, 1),
  ('per_00000000070000000000000000', 'per_00000000090000000000000000', 1, 1),
  ('per_00000000070000000000000000', 'per_00000000080000000000000000', 1, 1),
  ('per_00000000070000000000000000', 'per_00000000010000000000000000', 1, 1);
INSERT INTO authenticators (person_id, secret_sealed, last_step, confirmed_at) VALUES
  ('per_00000000030000000000000000', 'sealed-3', 0, 1),
  ('per_00000000090000000000000000', 'sealed-9', 0, 1),
  ('per_00000000020000000000000000', 'sealed-2', 0, 1),
  ('per_00000000080000000000000000', 'sealed-8', 0, 1),
  ('per_00000000010000000000000000', 'sealed-1', 0, 1),
  ('per_00000000050000000000000000', 'sealed-5', 0, 1);
INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at) VALUES
  ('per_00000000030000000000000000', 'Withheld for a moment', 'per_00000000010000000000000000', 0),
  ('per_00000000090000000000000000', 'Withheld for a moment', 'per_00000000010000000000000000', 0),
  ('per_00000000080000000000000000', 'Withheld for a moment', 'per_00000000010000000000000000', 0),
  ('per_00000000010000000000000000', 'Withheld for a moment', 'per_00000000010000000000000000', 0);
INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind, brand,
  last4, expires, is_default, state)
VALUES ('pmt_00000000010000000000000000', 'per_00000000050000000000000000',
  'mer_00000000010000000000000000', 'pm_1', 'card', 'visa', '4242', '2030-01', 1, 'usable');
INSERT INTO api_clients VALUES ('app', 'Helper', 'registered', '[]',
  'per_00000000010000000000000000', 0, NULL);
INSERT INTO api_grants VALUES
  ('grt_00000000010000000000000000', 'app', 'per_00000000050000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL),
  ('grt_00000000020000000000000000', 'app', 'per_00000000020000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL);
INSERT INTO connections (connection_id, service, person_id, outside_account, outside_name,
  credentials_sealed, via, state, switches_json, created_at)
VALUES
  ('con_00000000010000000000000000', 'mailchimp', NULL, 'one', 'One', 'sealed', 'key', 'working', '{}', 0),
  ('con_00000000020000000000000000', 'google_calendar', 'per_00000000050000000000000000',
    'two', 'Two', 'sealed', 'own_app', 'working', '{}', 0),
  ('con_00000000030000000000000000', 'google_calendar', 'per_00000000030000000000000000',
    'three', 'Three', 'sealed', 'own_app', 'working', '{}', 0);"#;

/// People of every kind, with a thing to change about each.
pub fn scene() -> Scene {
    let office = Office::open();
    office.studio.script(PEOPLE_AND_THINGS);
    assert!(office.act(ANA, &MakeMoveTicket {}).is_ok());
    let mut cases = contacts();
    cases.extend(joining());
    cases.extend(roles());
    cases.extend(accounts());
    cases.extend(grants());
    cases.extend(connections());
    cases.extend(moving());
    Scene {
        office,
        cases,
        who: &[BO, EVE],
    }
}

fn contacts() -> Vec<Case> {
    let mut cases = Vec::new();
    let targets = [(CLIENT, 1, 2), (STAFF, 3, 4), (ADMIN, 5, 6), (OWNER, 7, 8)];
    let email = ContactAddress::Email {
        email: "new@example.com".into(),
    };
    let phone = ContactAddress::Phone {
        phone: "+13055550199".into(),
    };
    for (person, email_id, phone_id) in targets {
        for address in [email.clone(), phone.clone()] {
            cases.push(staff_command(&AddContact {
                person_id: id(person),
                address,
            }));
        }
        for contact_point_id in [id(email_id), id(phone_id)] {
            cases.push(staff_command(&RemoveContact {
                person_id: id(person),
                contact_point_id: contact_point_id.clone(),
            }));
            cases.push(staff_command(&MakeMainContact {
                person_id: id(person),
                contact_point_id,
            }));
        }
        cases.push(staff_command(&SetGuardian {
            guardian_id: id(6),
            dependent_id: id(person),
            can_book: true,
            can_pay: true,
        }));
    }
    for person in [6, STAFF, ADMIN, OWNER] {
        cases.push(staff_command(&RemoveGuardian {
            guardian_id: id(7),
            dependent_id: id(person),
        }));
    }
    cases.extend(getting_in());
    cases.push(missing(staff_command(&AddContact {
        person_id: id(99),
        address: email,
    })));
    cases.push(missing(staff_command(&SetGuardian {
        guardian_id: id(99),
        dependent_id: id(CLIENT),
        can_book: true,
        can_pay: true,
    })));
    cases.push(missing(staff_command(&RemoveGuardian {
        guardian_id: id(6),
        dependent_id: id(99),
    })));
    cases.push(missing(staff_command(&SetGuardian {
        guardian_id: id(6),
        dependent_id: id(99),
        can_book: true,
        can_pay: true,
    })));
    cases
}

fn getting_in() -> Vec<Case> {
    let let_in = LetClientIn {
        person_id: id(CLIENT),
        contact_point_id: id(1),
    };
    let mut cases = vec![staff_command(&let_in)];
    // One of those who ask names themselves.
    for (guardian, dependent) in [(BO, CLIENT), (EVE, CLIENT), (BO, STAFF)] {
        cases.push(staff_command(&SetGuardian {
            guardian_id: id(guardian),
            dependent_id: id(dependent),
            can_book: true,
            can_pay: false,
        }));
    }
    cases
}

fn joining() -> Vec<Case> {
    // Eve has a card, so the desk alone does not do it.
    let mut cases = vec![staff_command(&JoinRecords {
        keep_id: id(CLIENT),
        other_id: id(EVE),
    })];
    for keep in [CLIENT, STAFF, ADMIN, OWNER] {
        cases.push(staff_command(&JoinRecords {
            keep_id: id(keep),
            other_id: id(7),
        }));
    }
    cases.push(missing(staff_command(&JoinRecords {
        keep_id: id(CLIENT),
        other_id: id(99),
    })));
    cases.push(missing(staff_command(&JoinRecords {
        keep_id: id(99),
        other_id: id(7),
    })));
    cases
}

fn roles() -> Vec<Case> {
    let mut cases = give_roles();
    cases.extend(take_roles());
    cases
}

fn give_roles() -> Vec<Case> {
    let mut cases = Vec::new();
    let choices = [
        (
            RoleChoice::Named {
                role: Role::FrontDesk,
            },
            Some(id(1)),
        ),
        (
            RoleChoice::Named {
                role: Role::Manager,
            },
            None,
        ),
        (RoleChoice::Named { role: Role::Admin }, None),
        (RoleChoice::Named { role: Role::Owner }, None),
        (
            RoleChoice::Custom {
                custom_role_id: id(1),
            },
            None,
        ),
    ];
    for (role, studio_id) in choices {
        let give = GiveRole {
            person_id: id(6),
            role,
            studio_id,
            email: Some("flo@example.com".into()),
        };
        cases.push(staff_command(&give));
    }
    let front_desk = RoleChoice::Named {
        role: Role::FrontDesk,
    };
    let missing_role = RoleChoice::Custom {
        custom_role_id: id(99),
    };
    let absent = [
        (4, front_desk.clone(), Some(id(1))),
        (99, front_desk.clone(), Some(id(1))),
        (6, front_desk, Some(id(99))),
        (6, missing_role, None),
    ];
    for (person, role, studio) in absent {
        let give = GiveRole {
            person_id: id(person),
            role,
            studio_id: studio,
            email: Some("flo@example.com".into()),
        };
        cases.push(missing(staff_command(&give)));
    }
    cases
}

fn take_roles() -> Vec<Case> {
    let mut cases = Vec::new();
    for grant in [2, 3, 4, 5, 6] {
        cases.push(staff_command(&TakeRole {
            role_grant_id: id(grant),
        }));
    }
    cases.push(missing(staff_command(&TakeRole {
        role_grant_id: id(99),
    })));
    cases
}

fn accounts() -> Vec<Case> {
    let mut cases = Vec::new();
    for person in [CLIENT, STAFF, ADMIN, OWNER] {
        cases.push(staff_command(&SignOutPerson {
            person_id: id(person),
        }));
        cases.push(staff_command(&BlockSignIn {
            person_id: id(person),
            reason: "Someone else reads their email.".into(),
        }));
        cases.push(staff_command(&AllowSignIn {
            person_id: id(person),
        }));
        cases.push(staff_command(&ResetSecondFactor {
            person_id: id(person),
            email: (person != CLIENT).then(|| "new@example.com".into()),
        }));
    }
    cases.push(staff_command(&BlockSignIn {
        person_id: id(EVE),
        reason: "Someone else reads their email.".into(),
    }));
    cases.push(staff_command(&ResetSecondFactor {
        person_id: id(EVE),
        email: None,
    }));
    cases.push(missing(staff_command(&SignOutPerson { person_id: id(99) })));
    cases.push(missing(staff_command(&BlockSignIn {
        person_id: id(99),
        reason: "Someone else reads their email.".into(),
    })));
    cases.push(missing(staff_command(&AllowSignIn { person_id: id(99) })));
    cases.push(missing(staff_command(&ResetSecondFactor {
        person_id: id(99),
        email: None,
    })));
    cases
}

fn grants() -> Vec<Case> {
    let mut cases = Vec::new();
    for grant in [1, 2] {
        cases.push(staff_command(&EndGrant {
            api_grant_id: id(grant),
        }));
    }
    cases.push(missing(staff_command(&EndGrant {
        api_grant_id: id(99),
    })));
    for everyone in [false, true] {
        cases.push(staff_command(&StopAgents { everyone }));
    }
    cases
}

/// The ticket that takes the studio elsewhere. An administrator who is no owner has none of it.
fn moving() -> Vec<Case> {
    vec![
        staff_command(&MakeMoveTicket {}),
        staff_query(&GetMove {}),
        staff_command(&EndMove {}),
    ]
}

/// The app of the company, Eve's own calendar, and that of someone else.
fn connections() -> Vec<Case> {
    let mut cases: Vec<_> = [1, 2, 3]
        .map(|number| {
            staff_command(&DisconnectApp {
                connection_id: id(number),
            })
        })
        .into();
    cases.push(missing(staff_command(&DisconnectApp {
        connection_id: id(99),
    })));
    for app in [LinkedApp::OwnCalendar, LinkedApp::GoogleCalendar] {
        cases.push(staff_command(&StartConnection { apps: vec![app] }));
    }
    cases
}
