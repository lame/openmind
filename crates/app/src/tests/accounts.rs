//! What staff can do about how someone signs in, and what people do about it themselves.

mod first_role;

use openmind_contract::accounts::{
    Account, Accounts, AllowSignIn, BlockSignIn, FinishMyEmail, GetAccount, ListAccounts,
    MakeMyMainEmail, MyEmails, RemoveMyEmail, RemoveMyService, ResetSecondFactor, SignOutElsewhere,
    SignOutPerson, StartMyEmail,
};
use openmind_contract::people::ContactAddress;
use openmind_contract::sign_in::CodeSent;
use openmind_core::id::{ContactPoint, Person};
use openmind_core::outside::Provider;
use openmind_core::sign_in::Client;
use openmind_ports::ambient::Clock;
use openmind_ports::repos::Store;

use super::office::wrong;
use super::schedule::pairs;
use super::second_factor::{GOOD, read};
use super::sign_in::Desk;
use super::*;
use crate::sign_in::addresses::ListMyEmails;

const ANA: u8 = 1;
const BO: u8 = 2;
const CY: u8 = 3;
const DEE: u8 = 4;

/// Ana owns the studio, Dee runs it, Bo manages it, and Cy is at the front desk. Everybody else signs in.
fn open() -> Desk {
    let desk = Desk::open();
    desk.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
           ('per_00000000020000000000000000', 'Bo', 'Eng', 'active', 0, 0),
           ('per_00000000030000000000000000', 'Cy', 'Fox', 'active', 0, 0),
           ('per_00000000040000000000000000', 'Dee', 'Gil', 'active', 0, 0);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary) VALUES
           ('cnt_00000000910000000000000000', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1, 1);
         INSERT INTO role_grants (role_grant_id, person_id, role, granted_at) VALUES
           ('rol_00000000010000000000000000', 'per_00000000010000000000000000', 'owner', 0),
           ('rol_00000000020000000000000000', 'per_00000000020000000000000000', 'manager', 0),
           ('rol_00000000030000000000000000', 'per_00000000030000000000000000', 'front_desk', 0),
           ('rol_00000000040000000000000000', 'per_00000000040000000000000000', 'admin', 0);",
    );
    desk
}

impl Desk {
    fn as_staff<T>(&self, person: u8, strength: Strength, work: impl FnOnce(&Ask<'_>) -> T) -> T {
        let mut roles = Vec::new();
        let found = self.studio.store.look(&mut |repos| {
            roles = repos.people().roles(&id(person))?;
            Ok(())
        });
        found.unwrap();
        let actor = Actor::Person {
            id: id(person),
            roles,
            held_back: Vec::new(),
            strength,
        };
        let ask = Ask {
            now: self.clock.now(),
            ..self.studio.ask(&actor)
        };
        work(&ask)
    }

    fn staff<C: Command>(&self, person: u8, key: &str, command: &C) -> Outcome {
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(command).unwrap()),
            idempotency_key: Some(&format!("{key}-one-press-of-it")),
        };
        self.as_staff(person, Strength::Strong, |ask| {
            execute::<C>(&self.studio.store, ask, sent)
        })
    }

    fn accounts(&self, asked: &str) -> Accounts {
        read(self.as_staff(BO, Strength::Strong, |ask| {
            answer::<ListAccounts>(&self.studio.store, ask, pairs(asked))
        }))
    }

    fn account(&self, by: u8, person: &Id<Person>) -> Account {
        let asked = format!("person_id={person}");
        read(self.as_staff(by, Strength::Strong, |ask| {
            answer::<GetAccount>(&self.studio.store, ask, pairs(&asked))
        }))
    }

    fn who(&self, session: &str) -> Id<Person> {
        self.me(session).unwrap().person_id
    }

    fn emails(&self, session: &str) -> Vec<(String, bool, bool)> {
        let own: MyEmails = read(self.read::<ListMyEmails>(Some(session)));
        let own = own.items.into_iter();
        own.filter_map(|contact| match contact.address {
            ContactAddress::Email { email } => {
                Some((email.into_typed(), contact.signs_in, contact.main))
            }
            ContactAddress::Phone { .. } => None,
        })
        .collect()
    }

    fn email_id(&self, session: &str, wanted: &str) -> Id<ContactPoint> {
        let own: MyEmails = read(self.read::<ListMyEmails>(Some(session)));
        let found = own.items.into_iter().find(
            |contact| matches!(&contact.address, ContactAddress::Email { email } if email.as_typed() == wanted),
        );
        found.unwrap().contact_point_id
    }

    fn starts(&self, session: &str, email: &str) -> Outcome {
        let start = StartMyEmail {
            email: email.to_owned().into(),
            language: None,
        };
        self.act(Some(session), &start)
    }

    fn adds(&self, session: &str, email: &str) -> Outcome {
        let sent: CodeSent = read(self.starts(session, email));
        let finish = FinishMyEmail {
            challenge_id: sent.challenge_id,
            code: self.code().into(),
        };
        self.act(Some(session), &finish)
    }

    fn subjects_to(&self, email: &str) -> Vec<String> {
        self.deliver();
        let sent = self.mail.sent.borrow();
        let to_them = sent.iter().filter(|mail| mail.to.as_str() == email);
        to_them.map(|mail| mail.subject.clone()).collect()
    }
}

pub fn block(person_id: Id<Person>) -> BlockSignIn {
    BlockSignIn {
        person_id,
        reason: "Someone else reads their email".into(),
    }
}

#[test]
fn staff_see_who_signs_in() {
    let desk = open();
    desk.sign_in("bea@example.com");
    desk.pass(2);
    let cleo = desk.sign_in("cleo@example.com");
    let accounts = desk.accounts("");
    let emails: Vec<_> = accounts
        .items
        .iter()
        .map(|one| one.email.clone().unwrap_or_default())
        .collect();
    assert_eq!(&emails[..2], ["cleo@example.com", "bea@example.com"]);
    assert!(accounts.items[0].signed_in && !accounts.items[0].blocked);
    // Ana could sign in, and has not.
    assert_eq!(
        (accounts.accounts, accounts.signed_in, accounts.blocked),
        (3, 2, 0)
    );
    assert_eq!(desk.accounts("limit=1").items.len(), 1);
    // Nobody who only signs in sees any of it.
    let refused = desk.read::<ListAccounts>(Some(&cleo));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_list_has_a_length() {
    let desk = open();
    for wrong_limit in ["limit=0", "limit=201"] {
        let refused = desk.as_staff(BO, Strength::Strong, |ask| {
            answer::<ListAccounts>(&desk.studio.store, ask, pairs(wrong_limit))
        });
        assert_eq!(wrong(refused), [("limit".to_owned(), FieldCode::WrongForm)]);
    }
}

#[test]
fn staff_see_how_someone_signs_in() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    desk.set_password(&bea, GOOD).unwrap();
    desk.add_app(&bea);
    let account = desk.account(BO, &desk.who(&bea));
    assert_eq!(account.emails, ["bea@example.com"]);
    assert!(account.has_password && account.may_change);
    assert_eq!(account.second_ways.len(), 2);
    assert_eq!(account.sessions.items.len(), 1);
    assert_eq!(account.blocked, None);
}

#[test]
fn whoever_is_kept_out_stays_out_until_staff_let_them_in() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    desk.set_password(&bea, GOOD).unwrap();
    let person = desk.who(&bea);
    assert_eq!(code(desk.staff(CY, "a", &block(person.clone()))), None);
    assert_eq!(code(desk.me(&bea)), Some(ProblemCode::NeedsSignIn));
    let refused = desk.password("bea@example.com", GOOD);
    assert_eq!(code(refused), Some(ProblemCode::SignInBlocked));
    // Someone who only guesses does not learn of it.
    let guessed = desk.password("bea@example.com", "three red teapots");
    assert_eq!(code(guessed), Some(ProblemCode::WrongPassword));
    let sent = desk.start("bea@example.com").unwrap();
    let refused = desk.finish(&sent, &desk.code(), Client::Web);
    assert_eq!(code(refused), Some(ProblemCode::SignInBlocked));
}

#[test]
fn staff_see_who_keeps_someone_out_and_let_them_in_again() {
    let desk = open();
    let person = desk.who(&desk.sign_in("bea@example.com"));
    desk.staff(CY, "a", &block(person.clone())).unwrap();
    let shown = desk.account(BO, &person).blocked.unwrap();
    assert_eq!(shown.by, "Cy Fox");
    assert_eq!(shown.reason, "Someone else reads their email");
    let blocked = desk.accounts("show=blocked");
    assert_eq!((blocked.items.len(), blocked.blocked), (1, 1));

    let allow = AllowSignIn {
        person_id: person.clone(),
    };
    assert_eq!(code(desk.staff(BO, "b", &allow)), None);
    let again = desk.staff(BO, "c", &allow);
    assert_eq!(code(again), Some(ProblemCode::NotFound));
    desk.sign_in("bea@example.com");
    assert_eq!(desk.accounts("show=blocked").items, []);
}

#[test]
fn a_reason_is_needed_and_a_fresh_sign_in() {
    let desk = open();
    let person = desk.who(&desk.sign_in("bea@example.com"));
    let without = BlockSignIn {
        reason: "  ".into(),
        ..block(person.clone())
    };
    let refused = wrong(desk.staff(BO, "a", &without));
    assert_eq!(refused, [("reason".to_owned(), FieldCode::Missing)]);
    let command = serde_json::to_string(&block(person)).unwrap();
    let sent = Sent {
        input: Input::Json(&command),
        idempotency_key: Some("one-press-of-the-button"),
    };
    let refused = desk.as_staff(BO, Strength::Usual, |ask| {
        execute::<BlockSignIn>(&desk.studio.store, ask, sent)
    });
    assert_eq!(code(refused), Some(ProblemCode::NeedsFreshSignIn));
    // Who takes a second factor away shows their own.
    let reset = serde_json::to_string(&ResetSecondFactor {
        person_id: id(CY),
        email: None,
    })
    .unwrap();
    let sent = Sent {
        input: Input::Json(&reset),
        idempotency_key: Some("another-press-of-the-button"),
    };
    let refused = desk.as_staff(ANA, Strength::Fresh, |ask| {
        execute::<ResetSecondFactor>(&desk.studio.store, ask, sent)
    });
    assert_eq!(code(refused), Some(ProblemCode::NeedsStrongSignIn));
}

#[test]
fn only_who_gives_roles_touches_a_colleague_and_only_an_owner_an_owner() {
    let desk = open();
    for (index, (by, to, expected)) in [
        (CY, BO, Some(ProblemCode::NotAllowed)),
        (CY, ANA, Some(ProblemCode::NotAllowed)),
        (BO, ANA, Some(ProblemCode::NotAllowed)),
        (BO, CY, Some(ProblemCode::NotAllowed)),
        (ANA, CY, None),
        (DEE, BO, None),
        (DEE, ANA, Some(ProblemCode::NotAllowed)),
        // Nobody keeps themselves out.
        (ANA, ANA, Some(ProblemCode::NotAllowed)),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            desk.account(by, &id(to)).may_change,
            expected.is_none() || by == to
        );
        let tried = code(desk.staff(by, &format!("b{index}"), &block(id(to))));
        assert_eq!(tried, expected, "{by} {to}");
        let sign_out = SignOutPerson { person_id: id(to) };
        let tried = code(desk.staff(by, &format!("s{index}"), &sign_out));
        assert_eq!(tried.is_none(), expected.is_none() || by == to, "{by} {to}");
    }
}

#[test]
fn whoever_lost_their_phone_gets_in_without_it_and_hears_of_it() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    desk.set_password(&bea, GOOD).unwrap();
    desk.add_app(&bea);
    let person_id = desk.who(&bea);
    let reset = ResetSecondFactor {
        person_id: person_id.clone(),
        email: None,
    };
    desk.half_way("bea@example.com");
    // A client keeps their own addresses, so staff name none.
    let named = ResetSecondFactor {
        email: Some("bea@example.com".into()),
        ..reset.clone()
    };
    let named = desk.staff(CY, "named", &named);
    assert_eq!(code(named), Some(ProblemCode::WrongFields));
    assert_eq!(code(desk.staff(CY, "a", &reset)), None);
    assert_eq!(code(desk.me(&bea)), Some(ProblemCode::NeedsSignIn));
    let session = super::sign_in::cookie(desk.password("bea@example.com", GOOD));
    assert!(desk.me(&session).unwrap().has_password);
    assert_eq!(desk.account(BO, &person_id).second_ways, []);
    let again = desk.staff(CY, "b", &reset);
    assert_eq!(code(again), Some(ProblemCode::NotFound));
    let told = desk.subjects_to("bea@example.com");
    assert!(told.last().unwrap().contains("Harbour Yoga"), "{told:?}");
    let own = ResetSecondFactor {
        person_id: id(CY),
        email: None,
    };
    let own = desk.staff(CY, "c", &own);
    assert_eq!(code(own), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_person_signs_out_everywhere_but_here() {
    let desk = open();
    let phone = desk.sign_in("bea@example.com");
    let laptop = desk.sign_in("bea@example.com");
    assert_eq!(code(desk.act(Some(&phone), &SignOutElsewhere {})), None);
    assert!(desk.me(&phone).is_ok());
    assert_eq!(code(desk.me(&laptop)), Some(ProblemCode::NeedsSignIn));
    let staff = SignOutPerson {
        person_id: desk.who(&phone),
    };
    assert_eq!(code(desk.staff(BO, "a", &staff)), None);
    assert!(desk.me(&phone).is_err());
    desk.sign_in("bea@example.com");
}

#[test]
fn an_address_counts_once_it_is_proven() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    let sent: CodeSent = read(desk.starts(&bea, "Bea@Work.example"));
    let right = desk.code();
    assert_eq!(desk.emails(&bea).len(), 1);
    let finish = |session: &str, typed: &str| {
        let finish = FinishMyEmail {
            challenge_id: sent.challenge_id.clone(),
            code: typed.into(),
        };
        desk.act(Some(session), &finish)
    };
    assert_eq!(
        code(finish(&bea, "0000 0000")),
        Some(ProblemCode::WrongCode)
    );
    // Nobody else can use it, nor sign in with it.
    let cleo = desk.sign_in("cleo@example.com");
    assert_eq!(code(finish(&cleo, &right)), Some(ProblemCode::CodeOver));
    let as_sign_in = desk.finish(&sent, &right, Client::Web);
    assert_eq!(code(as_sign_in), Some(ProblemCode::CodeOver));
    assert_eq!(code(finish(&bea, &right)), None);
    assert_eq!(code(finish(&bea, &right)), Some(ProblemCode::CodeOver));
}

#[test]
fn a_proven_address_signs_in_and_the_first_one_hears_of_it() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    desk.adds(&bea, "Bea@Work.example").unwrap();
    assert_eq!(
        desk.emails(&bea),
        [
            ("bea@example.com".to_owned(), true, true),
            ("bea@work.example".to_owned(), true, false)
        ]
    );
    let told = desk.subjects_to("bea@example.com");
    assert!(told.last().unwrap().contains("Harbour Yoga"), "{told:?}");
    let other = desk.sign_in("bea@work.example");
    assert_eq!(desk.who(&other), desk.who(&bea));
    let twice = desk.starts(&bea, "bea@work.example");
    assert_eq!(code(twice), Some(ProblemCode::AlreadyThere));
}

#[test]
fn an_address_of_someone_else_stays_theirs() {
    let desk = open();
    let cleo = desk.sign_in("cleo@example.com");
    let bea = desk.sign_in("bea@example.com");
    let refused = desk.adds(&bea, "cleo@example.com");
    assert_eq!(code(refused), Some(ProblemCode::AddressTaken));
    assert_eq!(desk.emails(&cleo).len(), 1);
    let theirs = RemoveMyEmail {
        contact_point_id: desk.email_id(&cleo, "cleo@example.com"),
    };
    let refused = desk.act(Some(&bea), &theirs);
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
}

#[test]
fn an_old_address_goes_once_there_is_another() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    let old = RemoveMyEmail {
        contact_point_id: desk.email_id(&bea, "bea@example.com"),
    };
    let last = desk.act(Some(&bea), &old);
    assert_eq!(code(last), Some(ProblemCode::InUse));
    desk.adds(&bea, "bea@work.example").unwrap();
    let main = MakeMyMainEmail {
        contact_point_id: desk.email_id(&bea, "bea@work.example"),
    };
    assert_eq!(code(desk.act(Some(&bea), &main)), None);
    assert_eq!(code(desk.act(Some(&bea), &old)), None);
    let left = [("bea@work.example".to_owned(), true, true)];
    assert_eq!(desk.emails(&bea), left);
    let told = desk.subjects_to("bea@example.com");
    assert_eq!(told.len(), 4, "the code and three changes: {told:?}");
    let person = desk.who(&bea);
    let new = desk.sign_in("bea@example.com");
    assert_ne!(desk.who(&new), person);
}

#[test]
fn an_address_needs_a_fresh_sign_in_and_there_are_not_endless_ones() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    for number in 1..10 {
        desk.adds(&bea, &format!("bea{number}@example.com"))
            .unwrap();
    }
    let more = desk.starts(&bea, "bea10@example.com");
    assert_eq!(code(more), Some(ProblemCode::TooManyAddresses));
    desk.pass(60);
    let late = desk.starts(&bea, "bea11@example.com");
    assert_eq!(code(late), Some(ProblemCode::NeedsFreshSignIn));
}

#[test]
fn how_a_colleague_signs_in_is_only_told_to_who_may_change_it() {
    let desk = open();
    desk.sign_in("ana@example.com");
    let told = desk.account(CY, &id(ANA));
    assert_eq!((told.emails.len(), told.sessions.items.len()), (0, 0));
    assert_eq!((told.last_seen_at, told.may_change), (None, false));
    assert_eq!(desk.accounts("").items, []);
    assert_eq!(desk.account(ANA, &id(ANA)).emails, ["ana@example.com"]);
}

#[test]
fn every_address_hears_that_the_second_factor_is_gone() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    desk.adds(&bea, "bea@work.example").unwrap();
    desk.add_app(&bea);
    let reset = ResetSecondFactor {
        person_id: desk.who(&bea),
        email: None,
    };
    desk.staff(CY, "a", &reset).unwrap();
    for address in ["bea@example.com", "bea@work.example"] {
        let told = desk.subjects_to(address);
        assert!(told.last().unwrap().contains("took away"), "{told:?}");
    }
}

#[test]
fn a_person_stops_signing_in_with_another_service() {
    let desk = open();
    let bea = desk.sign_in("bea@example.com");
    desk.studio.script(
        "INSERT INTO outside_identities (provider, subject, person_id, added_at)
         SELECT 'google', 'g-1', person_id, 0 FROM contact_points WHERE value = 'bea@example.com'",
    );
    let services = || {
        let own: MyEmails = read(desk.read::<ListMyEmails>(Some(&bea)));
        own.services
    };
    assert_eq!(services(), [Provider::Google]);
    let google = RemoveMyService {
        provider: Provider::Google,
    };
    assert_eq!(code(desk.act(Some(&bea), &google)), None);
    assert_eq!(services(), []);
    let again = desk.act(Some(&bea), &google);
    assert_eq!(code(again), Some(ProblemCode::NotFound));
    let told = desk.subjects_to("bea@example.com");
    assert!(told.last().unwrap().contains("service"), "{told:?}");
}
