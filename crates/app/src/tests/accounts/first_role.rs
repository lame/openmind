//! Who gets in as someone who works here: with a first role, and as an owner.

use openmind_contract::joining::JoinRecords;
use openmind_contract::people::{
    AddContact, ContactAdded, LetClientIn, MakeMainContact, RemoveContact, SetGuardian,
};
use openmind_contract::team::{GiveRole, RoleChoice};

use super::super::office::wrong;
use super::*;

/// Eve starts to work here soon.
const EVE: u8 = 5;
const HERS: &str = "eve@example.com";
const OTHER: &str = "other@example.com";

fn first_day() -> Desk {
    let desk = open();
    desk.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000050000000000000000', 'Eve', 'Hart', 'active', 0, 0);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
         VALUES ('cnt_00000000950000000000000000', 'per_00000000050000000000000000', 'email',
           'eve@example.com', 0, 1);",
    );
    desk
}

fn role(role: Role, email: Option<&str>) -> GiveRole {
    GiveRole {
        person_id: id(EVE),
        role: RoleChoice::Named { role },
        studio_id: None,
        email: email.map(Into::into),
    }
}

fn new_address(person: u8, email: &str) -> AddContact {
    AddContact {
        person_id: id(person),
        address: ContactAddress::Email {
            email: email.into(),
        },
    }
}

impl Desk {
    fn hires(&self) {
        let given = self.staff(ANA, "hire", &role(Role::Admin, Some(HERS)));
        assert_eq!(code(given), None);
    }

    fn signs_in(&self, email: &str) -> Option<Id<Person>> {
        let mut found = None;
        let looked = self.studio.store.look(&mut |repos| {
            found = repos.people().who_signs_in(&email.parse().unwrap())?;
            Ok(())
        });
        looked.unwrap();
        found
    }
}

#[test]
fn a_first_role_goes_with_the_email_that_opens_the_account() {
    let desk = first_day();
    let refused = desk.staff(ANA, "none", &role(Role::Manager, None));
    assert_eq!(wrong(refused), [("email".to_owned(), FieldCode::Missing)]);
    let refused = desk.staff(ANA, "bad", &role(Role::Manager, Some("eve")));
    assert_eq!(wrong(refused).len(), 1);
    desk.sign_in("bea@example.com");
    let refused = desk.staff(ANA, "bea", &role(Role::Manager, Some("bea@example.com")));
    assert_eq!(code(refused), Some(ProblemCode::AddressTaken));
}

#[test]
fn the_email_of_a_first_role_may_be_a_new_one() {
    let desk = first_day();
    let new = "eve@work.example";
    let given = desk.staff(ANA, "new", &role(Role::Manager, Some(new)));
    assert_eq!(code(given), None);
    desk.deliver();
    let session = desk.sign_in(new);
    assert_eq!(desk.who(&session), id(EVE));
    assert_eq!(desk.signs_in(HERS), None);
    assert_eq!(desk.emails(&session)[0].0, new, "the main one");
    // From now on only who gives roles changes it, and by itself.
    let refused = desk.staff(ANA, "again", &role(Role::Admin, Some(new)));
    assert_eq!(wrong(refused), [("email".to_owned(), FieldCode::WrongForm)]);
    let given = desk.staff(ANA, "more", &role(Role::Admin, None));
    assert_eq!(code(given), None);
    assert!(desk.me(&session).is_ok());
}

#[test]
fn whoever_gets_a_role_reads_which_one_and_where_to_sign_in() {
    let desk = first_day();
    desk.hires();
    desk.deliver();
    let sent = desk.mail.sent.borrow();
    let mut texts = sent
        .iter()
        .filter(|one| one.to.as_str() == HERS)
        .map(|one| &one.text);
    let text = texts.find(|text| text.contains("Your role: ")).unwrap();
    assert!(text.contains("\nYour role: Administrator\n"), "{text}");
    let sign_in = "\nSign in with this email address: https://studio.example/sign-in\n";
    assert!(text.contains(sign_in), "{text}");
    let others = sent.iter().filter(|one| one.to.as_str() != HERS);
    assert!(
        others
            .map(|one| &one.text)
            .all(|text| !text.contains("Your role"))
    );
}

#[test]
fn what_opened_the_account_before_the_first_role_ends_with_it() {
    let desk = first_day();
    assert!(desk.staff(CY, "add", &new_address(EVE, OTHER)).is_ok());
    let before = desk.sign_in(OTHER);
    assert_eq!(desk.who(&before), id(EVE));
    desk.set_password(&before, GOOD).unwrap();
    desk.add_app(&before);
    desk.studio.script(
        "INSERT INTO outside_identities (provider, subject, person_id, added_at)
         VALUES ('google', 'g-1', 'per_00000000050000000000000000', 0);
         INSERT INTO passkeys (credential_id, person_id, public_key, sign_count, label, created_at)
         VALUES ('key-1', 'per_00000000050000000000000000', 'k', 0, 'Phone', 0);
         INSERT INTO api_clients VALUES ('app', 'Helper', 'registered', '[]',
           'per_00000000050000000000000000', 0, NULL);
         INSERT INTO api_grants VALUES ('grt_00000000010000000000000000', 'app',
           'per_00000000050000000000000000', '[]', 1, NULL, 0, NULL, 99999999999999, NULL);",
    );
    desk.hires();
    assert!(desk.me(&before).is_err());
    assert!(desk.password(OTHER, GOOD).is_err());
    assert!(desk.password(HERS, GOOD).is_err());
    assert_eq!(left(&desk), 0);
    assert!(hears_of_the_role(&desk, HERS) && hears_of_the_role(&desk, OTHER));
    assert_eq!(desk.signs_in(OTHER), None);
    // Eve herself comes in with a code, as on any first day.
    let session = desk.sign_in(HERS);
    assert_eq!(desk.who(&session), id(EVE));
}

fn hears_of_the_role(desk: &Desk, address: &str) -> bool {
    let told = desk.subjects_to(address);
    told.iter().any(|one| one.contains("a role"))
}

/// How much there is with which someone signs in, but for addresses.
fn left(desk: &Desk) -> i64 {
    let left = "SELECT (SELECT count(*) FROM passwords)
        + (SELECT count(*) FROM passkeys) + (SELECT count(*) FROM authenticators)
        + (SELECT count(*) FROM recovery_codes) + (SELECT count(*) FROM outside_identities)
        + (SELECT count(*) FROM api_grants WHERE revoked_at IS NULL) AS n";
    desk.studio.count(left)
}

#[test]
fn an_account_that_was_joined_before_the_first_role_does_not_open_it() {
    let desk = first_day();
    let own = desk.sign_in(OTHER);
    let join = JoinRecords {
        keep_id: id(EVE),
        other_id: desk.who(&own),
    };
    assert_eq!(code(desk.staff(CY, "join", &join)), None);
    assert_eq!(desk.signs_in(OTHER), Some(id(EVE)));
    desk.hires();
    assert_eq!(desk.signs_in(OTHER), None);
    assert_eq!(desk.signs_in(HERS), Some(id(EVE)));
}

#[test]
fn a_later_address_of_someone_who_works_here_waits_until_they_are_let_in() {
    let desk = first_day();
    desk.hires();
    let refused = desk.staff(CY, "desk", &new_address(EVE, OTHER));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let added: ContactAdded = read(desk.staff(DEE, "admin", &new_address(EVE, OTHER)));
    assert_eq!(desk.signs_in(OTHER), None);
    let let_in = LetClientIn {
        person_id: id(EVE),
        contact_point_id: added.contact_point_id,
    };
    let refused = desk.staff(BO, "manager", &let_in);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert_eq!(code(desk.staff(DEE, "let-in", &let_in)), None);
    assert_eq!(desk.signs_in(OTHER), Some(id(EVE)));
}

#[test]
fn a_record_that_goes_into_that_of_a_colleague_brings_no_way_in() {
    let desk = first_day();
    desk.hires();
    let own = desk.sign_in(OTHER);
    desk.set_password(&own, GOOD).unwrap();
    let join = JoinRecords {
        keep_id: id(EVE),
        other_id: desk.who(&own),
    };
    assert_eq!(code(desk.staff(DEE, "join", &join)), None);
    assert!(desk.me(&own).is_err());
    assert_eq!(desk.signs_in(OTHER), None);
    assert!(desk.password(OTHER, GOOD).is_err());
    assert_eq!(desk.signs_in(HERS), Some(id(EVE)));
}

#[test]
fn only_an_owner_changes_how_an_owner_is_reached() {
    let desk = first_day();
    let client = desk.who(&desk.sign_in(OTHER));
    let theirs: Id<ContactPoint> = "cnt_00000000910000000000000000".parse().unwrap();
    let remove = RemoveContact {
        person_id: id(ANA),
        contact_point_id: theirs.clone(),
    };
    let make_main = MakeMainContact {
        person_id: id(ANA),
        contact_point_id: theirs.clone(),
    };
    let let_in = LetClientIn {
        person_id: id(ANA),
        contact_point_id: theirs,
    };
    let join = JoinRecords {
        keep_id: id(ANA),
        other_id: client,
    };
    let looks_after = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(ANA),
        can_book: true,
        can_pay: true,
    };
    let add = new_address(ANA, "more@example.com");
    let refused = [
        desk.staff(DEE, "add", &add),
        desk.staff(DEE, "remove", &remove),
        desk.staff(DEE, "main", &make_main),
        desk.staff(DEE, "let-in", &let_in),
        desk.staff(DEE, "join", &join),
        desk.staff(DEE, "guardian", &looks_after),
    ];
    for one in refused {
        assert_eq!(code(one), Some(ProblemCode::NotAllowed));
    }
    assert_eq!(code(desk.staff(ANA, "own", &add)), None);
}

#[test]
fn an_owner_starts_with_one_way_in_too() {
    let desk = first_day();
    desk.hires();
    let added: ContactAdded = read(desk.staff(DEE, "add", &new_address(EVE, OTHER)));
    let let_in = LetClientIn {
        person_id: id(EVE),
        contact_point_id: added.contact_point_id,
    };
    assert_eq!(code(desk.staff(DEE, "let-in", &let_in)), None);
    desk.deliver();
    let before = desk.sign_in(OTHER);
    let refused = desk.staff(ANA, "none", &role(Role::Owner, None));
    assert_eq!(wrong(refused), [("email".to_owned(), FieldCode::Missing)]);
    let given = desk.staff(ANA, "owner", &role(Role::Owner, Some(HERS)));
    assert_eq!(code(given), None);
    assert!(desk.me(&before).is_err());
    assert_eq!(desk.signs_in(OTHER), None);
    assert_eq!(desk.signs_in(HERS), Some(id(EVE)));
}

#[test]
fn someone_with_a_guardian_can_start_to_work_here() {
    let desk = first_day();
    desk.studio.script(
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
         VALUES ('per_00000000030000000000000000', 'per_00000000050000000000000000', 1, 1)",
    );
    assert_eq!(desk.signs_in(HERS), None);
    desk.hires();
    assert_eq!(desk.signs_in(HERS), Some(id(EVE)));
}

#[test]
fn an_email_that_opened_nothing_before_opens_no_saved_card() {
    let desk = first_day();
    // It came with the record, and another one is proven since.
    desk.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in)
         VALUES ('cnt_00000000960000000000000000', 'per_00000000050000000000000000', 'email',
           'other@example.com', 1)",
    );
    desk.studio.script(
        "INSERT INTO payment_customers (person_id, merchant_id, provider_customer)
         VALUES ('per_00000000050000000000000000', 'mer_00000000010000000000000000', 'cus_1')",
    );
    let customers = "SELECT count(*) AS n FROM payment_customers";
    let given = desk.staff(ANA, "hire", &role(Role::Manager, Some(HERS)));
    assert_eq!(code(given), None);
    assert_eq!(desk.studio.count(customers), 0);
}

#[test]
fn an_email_of_someone_archived_is_taken() {
    let desk = first_day();
    desk.sign_in("bea@example.com");
    desk.studio.script(
        "UPDATE people SET state = 'archived' WHERE person_id IN (
           SELECT person_id FROM contact_points WHERE value = 'bea@example.com')",
    );
    let refused = desk.staff(ANA, "bea", &role(Role::Manager, Some("bea@example.com")));
    assert_eq!(code(refused), Some(ProblemCode::AddressTaken));
}

#[test]
fn a_colleague_comes_before_a_client_with_the_same_address() {
    let desk = first_day();
    desk.hires();
    desk.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', -1, 0);",
    );
    assert!(desk.staff(CY, "desk", &new_address(6, HERS)).is_ok());
    assert_eq!(desk.signs_in(HERS), Some(id(EVE)));
}

/// What is added with the mailbox alone would still open the account after the second factor.
#[test]
fn nobody_changes_their_addresses_before_the_first_second_factor() {
    let desk = first_day();
    desk.hires();
    desk.deliver();
    let session = desk.sign_in(HERS);
    let contact_point_id = desk.email_id(&session, HERS);
    let refused = [
        desk.starts(&session, OTHER),
        desk.act(Some(&session), &FinishMyEmail::example()),
        desk.act(
            Some(&session),
            &MakeMyMainEmail {
                contact_point_id: contact_point_id.clone(),
            },
        ),
        desk.act(Some(&session), &RemoveMyEmail { contact_point_id }),
    ];
    for answer in refused {
        assert_eq!(code(answer), Some(ProblemCode::NeedsSecondFactor));
    }
    desk.add_app(&session);
    assert!(desk.adds(&session, OTHER).is_ok());
}

#[test]
fn a_colleague_without_their_phone_comes_in_by_the_email_they_name_alone() {
    let desk = first_day();
    desk.hires();
    desk.deliver();
    let session = desk.sign_in(HERS);
    desk.add_app(&session);
    desk.set_password(&session, GOOD).unwrap();
    desk.deliver();
    desk.adds(&session, OTHER).unwrap();
    desk.studio.script(
        "INSERT INTO outside_identities (provider, subject, person_id, added_at)
         VALUES ('google', 'g-5', 'per_00000000050000000000000000', 0)",
    );
    let reset = ResetSecondFactor {
        person_id: id(EVE),
        email: Some(HERS.into()),
    };
    assert_eq!(code(desk.staff(ANA, "reset", &reset)), None);
    for address in [HERS, OTHER] {
        let told = desk.subjects_to(address);
        assert!(told.last().unwrap().contains("took away"), "{told:?}");
    }
    assert!(desk.me(&session).is_err());
    assert_eq!(desk.signs_in(OTHER), None);
    for email in [HERS, OTHER] {
        let tried = code(desk.password(email, GOOD));
        assert_eq!(tried, Some(ProblemCode::WrongPassword), "{email}");
    }
    let services = "SELECT count(*) AS n FROM outside_identities";
    assert_eq!(desk.studio.count(services), 0);
    let again = desk.sign_in(HERS);
    let me = desk.me(&again).unwrap();
    assert_eq!((me.person_id, me.needs_second_factor), (id(EVE), true));
}

/// Whoever read the mailbox of a colleague may have added the first factor, and an address of their
/// own as the main one.
fn a_reader_who_took_over(desk: &Desk) -> String {
    desk.hires();
    desk.deliver();
    let reader = desk.sign_in(HERS);
    desk.add_app(&reader);
    desk.deliver();
    desk.adds(&reader, OTHER).unwrap();
    let contact_point_id = desk.email_id(&reader, OTHER);
    let main = MakeMyMainEmail { contact_point_id };
    desk.act(Some(&reader), &main).unwrap();
    reader
}

fn reset_for(email: Option<&str>) -> ResetSecondFactor {
    ResetSecondFactor {
        person_id: id(EVE),
        email: email.map(Into::into),
    }
}

#[test]
fn a_reset_gives_the_account_back_to_the_email_that_the_colleague_names() {
    let desk = first_day();
    let reader = a_reader_who_took_over(&desk);
    desk.staff(ANA, "reset", &reset_for(Some(HERS))).unwrap();
    assert!(desk.me(&reader).is_err());
    assert_eq!(desk.signs_in(OTHER), None);
    let hers = desk.sign_in(HERS);
    assert_eq!(desk.me(&hers).unwrap().person_id, id(EVE));
    for address in [HERS, OTHER] {
        let told = desk.subjects_to(address).concat();
        assert!(told.contains("took away"), "{told:?}");
    }
}

#[test]
fn an_email_typed_wrong_in_a_reset_is_set_right_by_another_reset() {
    let desk = first_day();
    a_reader_who_took_over(&desk);
    let wrong = "typed@wrong.example";
    desk.staff(ANA, "wrong", &reset_for(Some(wrong))).unwrap();
    assert_eq!(desk.signs_in(HERS), None);
    desk.staff(ANA, "right", &reset_for(Some(HERS))).unwrap();
    assert_eq!(desk.signs_in(wrong), None);
    let hers = desk.sign_in(HERS);
    assert_eq!(desk.me(&hers).unwrap().person_id, id(EVE));
}

/// The email of another person is no way in.
#[test]
fn a_reset_for_a_colleague_changes_nothing_without_an_email_of_theirs() {
    let desk = first_day();
    let reader = a_reader_who_took_over(&desk);
    for (press, email, expected) in [
        ("unnamed", None, ProblemCode::WrongFields),
        ("taken", Some("ana@example.com"), ProblemCode::AddressTaken),
    ] {
        let tried = desk.staff(ANA, press, &reset_for(email));
        assert_eq!(code(tried), Some(expected));
        assert!(desk.me(&reader).is_ok());
    }
}

fn a_reader_who_removed_her_email(desk: &Desk) -> String {
    let reader = a_reader_who_took_over(desk);
    let contact_point_id = desk.email_id(&reader, HERS);
    desk.act(Some(&reader), &RemoveMyEmail { contact_point_id })
        .unwrap();
    reader
}

/// A card of theirs is being paid with, and whoever is in could keep that so.
#[test]
fn keeping_a_colleague_out_first_makes_way_for_a_reset() {
    let desk = first_day();
    let reader = a_reader_who_removed_her_email(&desk);
    desk.studio.script(
        "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         VALUES ('eff_pays', 'RemoveCard', '{}', 'background', 'pays', 'safe',
           'cards:mer_00000000010000000000000000:per_00000000050000000000000000', 'running', 0, 1, 0)",
    );
    let early = desk.staff(ANA, "early", &reset_for(Some(HERS)));
    assert_eq!(code(early), Some(ProblemCode::WrongMoment));
    desk.staff(ANA, "out", &block(id(EVE))).unwrap();
    assert!(desk.me(&reader).is_err());
    desk.studio
        .script("UPDATE effects SET state = 'done' WHERE effect_id = 'eff_pays'");
    desk.staff(ANA, "reset", &reset_for(Some(HERS))).unwrap();
    let person_id = id(EVE);
    desk.staff(ANA, "in", &AllowSignIn { person_id }).unwrap();
    assert_eq!(desk.signs_in(OTHER), None);
    assert_eq!(desk.who(&desk.sign_in(HERS)), id(EVE));
}

#[test]
fn a_reset_takes_an_email_that_was_taken_away_from_a_client() {
    let desk = first_day();
    a_reader_who_removed_her_email(&desk);
    let client = desk.sign_in(HERS);
    let person_id = desk.who(&client);
    assert_ne!(person_id, id(EVE));
    let taken = desk.staff(ANA, "early", &reset_for(Some(HERS)));
    assert_eq!(code(taken), Some(ProblemCode::AddressTaken));
    let contact_point_id = desk.email_id(&client, HERS);
    let away = RemoveContact {
        person_id,
        contact_point_id,
    };
    desk.staff(ANA, "away", &away).unwrap();
    desk.staff(ANA, "reset", &reset_for(Some(HERS))).unwrap();
    assert_eq!(desk.who(&desk.sign_in(HERS)), id(EVE));
}
