//! Passwords, the authenticator app, and what a sign-in is worth.

use openmind_contract::accounts::{ListAccounts, ResetSecondFactor};
use openmind_contract::change_sets::ListChangeSets;
use openmind_contract::joining::JoinRecords;
use openmind_contract::sign_in::{
    AuthenticatorStarted, ConfirmAuthenticator, FinishSecondStep, PasswordSignIn, RecoveryCodes,
    RemoveAuthenticator, RemovePasskey, RenewRecoveryCodes, SecondProof, SecondStep, SecondWay,
    SetPassword, SetUp, SignInAnswer, StartAuthenticator, StartConfirm, Token,
};
use openmind_contract::team::{GiveRole, RoleChoice};
use openmind_core::id::{Id, Person};
use openmind_core::sign_in::Client;
use openmind_core::totp;
use openmind_ports::ambient::Clock;
use serde::de::DeserializeOwned;

use super::office::{ANA, Office};
use super::passkeys::Device;
use super::sign_in::{Desk, cookie};
use super::*;
use crate::action::SessionChange;

pub const GOOD: &str = "three blue teapots";

fn token(text: &str) -> Token {
    Token(Secret::new(text.to_owned()))
}

pub fn read<T: DeserializeOwned>(outcome: Outcome) -> T {
    serde_json::from_str(&outcome.unwrap().body).unwrap()
}

/// The digits an app with this secret shows now.
fn shown(desk: &Desk, secret: &Token) -> String {
    totp::shown(&secret.0, desk.clock.now()).unwrap()
}

impl Desk {
    pub fn password(&self, email: &str, password: &str) -> Outcome {
        let command = PasswordSignIn {
            email: email.into(),
            password: token(password),
            client: Client::Web,
        };
        self.act(None, &command)
    }

    pub fn set_password(&self, session: &str, password: &str) -> Outcome {
        let password = token(password);
        self.act(Some(session), &SetPassword { password })
    }

    /// Adds an authenticator app, and gives its secret and the recovery codes.
    pub fn add_app(&self, session: &str) -> (Token, Vec<Token>) {
        let app: AuthenticatorStarted = read(self.act(Some(session), &StartAuthenticator {}));
        let code = shown(self, &app.secret);
        let codes: RecoveryCodes =
            read(self.act(Some(session), &ConfirmAuthenticator { code: code.into() }));
        (app.secret, codes.codes)
    }

    /// Signs in with the password up to the second step.
    pub fn half_way(&self, email: &str) -> SecondStep {
        match read(self.password(email, GOOD)) {
            SignInAnswer::SecondStep(step) => step,
            SignInAnswer::SignedIn(_) => panic!("one step was enough"),
        }
    }

    pub fn show(&self, session: Option<&str>, step: &SecondStep, proof: SecondProof) -> Outcome {
        let command = FinishSecondStep {
            challenge_id: step.challenge_id.clone(),
            proof,
            client: Client::Web,
        };
        self.act(session, &command)
    }
}

fn app_code(code: &str) -> SecondProof {
    let code = code.to_owned();
    SecondProof::Authenticator { code: code.into() }
}

#[test]
fn a_password_signs_in_whoever_set_it() {
    let desk = Desk::open();
    let first = desk.sign_in("bea@example.com");
    let other = desk.sign_in("bea@example.com");
    assert!(desk.set_password(&first, GOOD).is_ok());
    assert!(desk.me(&first).unwrap().has_password);
    let ended = code(desk.me(&other));
    assert_eq!(ended, Some(ProblemCode::NeedsSignIn), "another device");
    let session = cookie(desk.password(" Bea@example.com", GOOD));
    let me = desk.me(&session).unwrap();
    assert_eq!(me.person_id, desk.me(&first).unwrap().person_id);
}

#[test]
fn a_wrong_password_and_an_unknown_address_look_the_same() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.sign_in("cleo@example.com");
    desk.set_password(&session, GOOD).unwrap();
    for email in ["bea@example.com", "cleo@example.com", "dora@example.com"] {
        let failed = desk.password(email, "three red teapots").unwrap_err();
        assert_eq!(failed.problem.code, ProblemCode::WrongPassword);
        assert!(failed.problem.fields.is_empty() && failed.problem.params.is_empty());
    }
}

#[test]
fn ten_wrong_passwords_close_that_way_for_an_hour() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    for email in ["bea@example.com", "dora@example.com"] {
        for _ in 0..10 {
            let wrong = desk.password(email, "three red teapots");
            assert_eq!(code(wrong), Some(ProblemCode::WrongPassword));
        }
        let closed = desk.password(email, GOOD);
        assert_eq!(code(closed), Some(ProblemCode::TooManyRequests), "{email}");
    }
    // The emailed code still works.
    desk.sign_in("bea@example.com");
    desk.pass(61);
    assert!(desk.password("bea@example.com", GOOD).is_ok());
}

#[test]
fn a_stranger_who_tries_passwords_does_not_keep_the_person_out() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let too_many = Some(ProblemCode::TooManyRequests);
    for network in ["192.0.2.66", "192.0.2.67", "192.0.2.68", "192.0.2.69"] {
        desk.network.set(network);
        for _ in 0..10 {
            assert!(desk.password("bea@example.com", "wrong").is_err());
        }
        let closed = desk.password("bea@example.com", GOOD);
        assert_eq!(code(closed), too_many, "{network}");
        desk.network.set("192.0.2.1");
        assert!(desk.password("bea@example.com", GOOD).is_ok());
    }
    // Their own right password does not give strangers more tries.
    desk.network.set("192.0.2.70");
    for _ in 0..10 {
        let wrong = desk.password("bea@example.com", "wrong");
        assert_eq!(code(wrong), Some(ProblemCode::WrongPassword));
    }
    desk.network.set("192.0.2.71");
    let closed = desk.password("bea@example.com", GOOD);
    assert_eq!(code(closed), too_many, "from everywhere");
}

/// How many emails begin with this.
fn told(desk: &Desk, what: &str) -> usize {
    desk.deliver();
    let sent = desk.mail.sent.borrow();
    let told = sent.iter().filter(|mail| mail.subject.starts_with(what));
    told.count()
}

#[test]
fn whoever_has_recovery_codes_hears_when_one_is_used_and_when_new_ones_are_made() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let (_, codes) = desk.add_app(&session);
    let (used, made) = (
        "One of your recovery codes was used",
        "You have new recovery codes",
    );
    let step = desk.half_way("bea@example.com");
    let show = |typed: &str| {
        let code = typed.to_owned();
        desk.show(None, &step, SecondProof::RecoveryCode { code: code.into() })
    };
    assert!(show("AAAA AAAA AAAA AAAA").is_err());
    assert_eq!((told(&desk, used), told(&desk, made)), (0, 0));
    assert!(show(codes[0].0.reveal()).is_ok());
    assert_eq!((told(&desk, used), told(&desk, made)), (1, 0));
    assert!(desk.act(Some(&session), &RenewRecoveryCodes {}).is_ok());
    assert_eq!((told(&desk, used), told(&desk, made)), (1, 1));
}

#[test]
fn a_right_password_forgets_the_wrong_ones() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    for _ in 0..3 {
        for _ in 0..9 {
            assert!(desk.password("bea@example.com", "wrong").is_err());
        }
        assert!(desk.password("bea@example.com", GOOD).is_ok());
    }
}

#[test]
fn a_password_is_set_only_soon_after_signing_in_and_only_a_good_one() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    for (password, expected) in [
        ("short", FieldCode::TooShort),
        ("Password-123", FieldCode::WellKnown),
    ] {
        let failed = desk.set_password(&session, password).unwrap_err();
        assert_eq!(failed.problem.fields[0].code, expected);
    }
    desk.pass(11);
    let late = desk.set_password(&session, GOOD);
    assert_eq!(code(late), Some(ProblemCode::NeedsFreshSignIn));
}

#[test]
fn staff_are_strong_only_with_a_second_factor() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.set_password(&owner, GOOD).unwrap();
    assert!(!desk.me(&owner).unwrap().strong);
    let (secret, codes) = desk.add_app(&owner);
    let me = desk.me(&owner).unwrap();
    assert!(me.strong);
    let both = [SecondWay::Authenticator, SecondWay::RecoveryCode];
    assert_eq!((me.second_ways.as_slice(), codes.len()), (&both[..], 10));

    desk.pass(1);
    let step = desk.half_way("ana@example.com");
    assert_eq!(step.ways, both);
    let code = shown(&desk, &secret);
    let session = cookie(desk.show(None, &step, app_code(&code)));
    assert!(desk.me(&session).unwrap().strong);
}

#[test]
fn the_first_step_alone_signs_nobody_in_whichever_way_it_was() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    desk.add_app(&session);
    let half = desk.password("bea@example.com", GOOD).unwrap();
    assert_eq!(half.session, SessionChange::None);
    desk.deliver();
    let sent = desk.start("bea@example.com").unwrap();
    let half = desk.finish(&sent, &desk.code(), Client::Ios).unwrap();
    assert_eq!(half.session, SessionChange::None);
    let half: SignInAnswer = serde_json::from_str(&half.body).unwrap();
    assert!(matches!(half, SignInAnswer::SecondStep(_)));
}

#[test]
fn what_is_no_code_at_all_is_no_try() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let (_, codes) = desk.add_app(&session);
    let step = desk.half_way("bea@example.com");
    for _ in 0..6 {
        let refused = desk.show(None, &step, app_code("12345"));
        assert_eq!(code(refused), Some(ProblemCode::WrongFields));
    }
    let right = SecondProof::RecoveryCode {
        code: codes[0].0.reveal().into(),
    };
    assert!(desk.show(None, &step, right).is_ok());
}

#[test]
fn a_code_of_the_app_works_once_and_guessing_ends() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let (secret, _) = desk.add_app(&session);
    let used = shown(&desk, &secret);
    let step = desk.half_way("bea@example.com");
    let again = desk.show(None, &step, app_code(&used));
    assert_eq!(code(again), Some(ProblemCode::WrongCode));

    // Begun before the limit, and still of no use after it.
    let waiting = desk.half_way("bea@example.com");
    for _ in 0..2 {
        let step = desk.half_way("bea@example.com");
        for _ in 0..5 {
            let wrong = desk.show(None, &step, app_code("000000"));
            assert_eq!(code(wrong), Some(ProblemCode::WrongCode));
        }
        let over = desk.show(None, &step, app_code("000000"));
        assert_eq!(code(over), Some(ProblemCode::CodeOver));
    }
    desk.pass(1);
    let right = shown(&desk, &secret);
    let late = desk.show(None, &waiting, app_code(&right));
    assert_eq!(code(late), Some(ProblemCode::TooManyRequests));
    let another = desk.password("bea@example.com", GOOD);
    assert_eq!(code(another), Some(ProblemCode::TooManyRequests));
    desk.pass(61);
    let step = desk.half_way("bea@example.com");
    let right = shown(&desk, &secret);
    assert!(desk.show(None, &step, app_code(&right)).is_ok());
}

#[test]
fn a_recovery_code_works_once_and_new_ones_end_the_old() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let (_, codes) = desk.add_app(&session);
    let typed = |code: &Token| SecondProof::RecoveryCode {
        code: code.0.reveal().to_lowercase().replace(' ', "-").into(),
    };
    let step = desk.half_way("bea@example.com");
    let session = cookie(desk.show(None, &step, typed(&codes[0])));
    let step = desk.half_way("bea@example.com");
    let twice = desk.show(None, &step, typed(&codes[0]));
    assert_eq!(code(twice), Some(ProblemCode::WrongCode));

    let new: RecoveryCodes = read(desk.act(Some(&session), &RenewRecoveryCodes {}));
    let old = desk.show(None, &step, typed(&codes[1]));
    assert_eq!(code(old), Some(ProblemCode::WrongCode));
    assert!(desk.show(None, &step, typed(&new.codes[1])).is_ok());
}

#[test]
fn a_sign_in_is_made_strong_again_only_for_itself() {
    let desk = Desk::open();
    let first = desk.sign_in("bea@example.com");
    desk.set_password(&first, GOOD).unwrap();
    let (secret, codes) = desk.add_app(&first);
    let step = desk.half_way("bea@example.com");
    let code_0 = codes[0].0.reveal().to_owned();
    let other = SecondProof::RecoveryCode {
        code: code_0.into(),
    };
    let other = cookie(desk.show(None, &step, other));
    desk.pass(11);
    let weak = desk.act(Some(&first), &RemoveAuthenticator {});
    assert_eq!(code(weak), Some(ProblemCode::NeedsStrongSignIn));

    let step: SecondStep = read(desk.act(Some(&first), &StartConfirm {}));
    let right = shown(&desk, &secret);
    for elsewhere in [None, Some(other.as_str())] {
        let stolen = desk.show(elsewhere, &step, app_code(&right));
        assert_eq!(code(stolen), Some(ProblemCode::CodeOver));
    }
    let done = desk.show(Some(&first), &step, app_code(&right)).unwrap();
    assert_eq!(done.session, SessionChange::None);
    assert!(desk.me(&first).unwrap().strong);
    assert!(!desk.me(&other).unwrap().strong);

    assert!(desk.act(Some(&first), &RemoveAuthenticator {}).is_ok());
    assert_eq!(desk.me(&first).unwrap().second_ways, []);
    let one_step = desk.password("bea@example.com", GOOD).unwrap();
    assert_ne!(one_step.session, SessionChange::None);
}

#[test]
fn a_second_app_counts_only_once_its_first_code_is_shown() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    let old: AuthenticatorStarted = read(desk.act(Some(&session), &StartAuthenticator {}));
    let old = shown(&desk, &old.secret);
    // Starting over before the first code is fine, and the old secret is then worth nothing.
    let app: AuthenticatorStarted = read(desk.act(Some(&session), &StartAuthenticator {}));
    assert!(
        app.address
            .0
            .reveal()
            .contains("Harbour%20Yoga:bea%40example.com")
    );
    let confirm =
        |code: String| desk.act(Some(&session), &ConfirmAuthenticator { code: code.into() });
    assert_eq!(code(confirm(old)), Some(ProblemCode::WrongCode));
    assert_eq!(desk.me(&session).unwrap().second_ways, []);
    assert!(confirm(shown(&desk, &app.secret)).is_ok());
    let second: AuthenticatorStarted = read(desk.act(Some(&session), &StartAuthenticator {}));
    // The old app keeps counting until the new one is confirmed.
    desk.pass(1);
    let step: SecondStep = read(desk.act(Some(&session), &StartConfirm {}));
    let old_code = shown(&desk, &app.secret);
    assert!(
        desk.show(Some(&session), &step, app_code(&old_code))
            .is_ok()
    );
    // A code of the old app does not confirm the new one.
    assert_eq!(code(confirm(old_code)), Some(ProblemCode::WrongCode));
    desk.pass(1);
    assert!(confirm(shown(&desk, &second.secret)).is_ok());
}

#[test]
fn every_change_of_how_one_signs_in_is_told_by_email() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    desk.add_app(&session);
    desk.act(Some(&session), &RemoveAuthenticator {}).unwrap();
    desk.deliver();
    desk.deliver();
    let sent = desk.mail.sent.borrow();
    let subjects: Vec<_> = sent.iter().skip(1).map(|mail| &*mail.subject).collect();
    let expected = [
        "Your password was changed at Harbour Yoga",
        "An authenticator app was added at Harbour Yoga",
        "Your authenticator app was removed at Harbour Yoga",
    ];
    assert_eq!(subjects, expected);
    assert!(
        sent.iter()
            .all(|mail| mail.to.as_str() == "bea@example.com")
    );
}

#[test]
fn what_is_shown_once_is_neither_kept_nor_shown_again() {
    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let send = || {
        let sent = Sent {
            input: Input::Json("{}"),
            idempotency_key: Some(KEY),
        };
        desk.with(Some(&session), |ask| {
            execute::<StartAuthenticator>(&desk.studio.store, ask, sent)
        })
    };
    let app: AuthenticatorStarted = read(send());
    assert_eq!(code(send()), Some(ProblemCode::ShownOnce));
    let kept: Result<Vec<String>, DbFault> = desk.studio.store.0.look(|tx| {
        let sql = "SELECT answer_json AS it FROM command_receipts
                   UNION ALL SELECT secret_sealed FROM authenticators
                   UNION ALL SELECT hash FROM passwords
                   UNION ALL SELECT event_json FROM events";
        tx.rows(sql, &[], |row| row.text("it"))
    });
    let kept = kept.unwrap().concat();
    assert!(kept.contains("argon2id"));
    assert!(!kept.contains(app.secret.0.reveal()) && !kept.contains(GOOD));
}

/// The app and the codes on paper were made for the record that goes.
#[test]
fn whoever_was_joined_with_another_record_still_signs_in() {
    let office = Office::open();
    let owner = office.person(ANA);
    let desk = Desk::of(office.studio);
    let session = desk.sign_in("bea@example.com");
    desk.set_password(&session, GOOD).unwrap();
    let (secret, codes) = desk.add_app(&session);
    let bea = desk.me(&session).unwrap().person_id;
    desk.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000050000000000000000', 'Bea', 'Hill', 'active', 0, 0)",
    );
    let keep: Id<Person> = id(5);
    let join = JoinRecords {
        keep_id: keep.clone(),
        other_id: bea,
    };
    let ask = Ask {
        now: desk.clock.now(),
        ..desk.studio.ask(&owner)
    };
    let input = serde_json::to_string(&join).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some(KEY),
    };
    execute::<JoinRecords>(&desk.studio.store, &ask, sent).unwrap();
    assert_eq!(code(desk.me(&session)), Some(ProblemCode::NeedsSignIn));

    desk.pass(2);
    let on_paper = SecondProof::RecoveryCode {
        code: codes[0].0.reveal().into(),
    };
    for proof in [app_code(&shown(&desk, &secret)), on_paper.clone()] {
        let step = desk.half_way("bea@example.com");
        let session = cookie(desk.show(None, &step, proof));
        assert_eq!(desk.me(&session).unwrap().person_id, keep);
    }
    let step = desk.half_way("bea@example.com");
    let twice = desk.show(None, &step, on_paper);
    assert_eq!(code(twice), Some(ProblemCode::WrongCode));
}

/// The first role of someone, who comes in with this email from then on.
fn hire(desk: &Desk, by: &str, to: Id<Person>, email: &str) -> Outcome {
    let command = GiveRole {
        person_id: to,
        role: RoleChoice::Named {
            role: Role::FrontDesk,
        },
        studio_id: None,
        email: Some(email.into()),
    };
    desk.act(Some(by), &command)
}

#[test]
fn the_owner_after_set_up_is_a_client_until_a_second_factor_is_shown() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    let me = desk.me(&owner).unwrap();
    assert!(me.needs_second_factor);
    assert!(me.roles.is_empty() && me.permissions.is_empty());
    let accounts = desk.read::<ListAccounts>(Some(&owner));
    assert_eq!(code(accounts), Some(ProblemCode::NeedsSecondFactor));
    desk.add_app(&owner);
    let me = desk.me(&owner).unwrap();
    assert!(!me.needs_second_factor && !me.roles.is_empty());
    assert!(desk.read::<ListAccounts>(Some(&owner)).is_ok());
}

#[test]
fn the_owner_may_add_the_first_factor_for_a_day_after_set_up() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.pass(23 * 60);
    desk.add_app(&owner);
    assert!(!desk.me(&owner).unwrap().needs_second_factor);

    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.pass(25 * 60);
    let late = desk.act(Some(&owner), &StartAuthenticator {});
    assert_eq!(code(late), Some(ProblemCode::NeedsFreshSignIn));
}

#[test]
fn someone_new_to_a_role_is_a_client_until_a_second_factor_is_shown() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.add_app(&owner);
    let bea = desk.sign_in("bea@example.com");
    let bea_id = desk.me(&bea).unwrap().person_id;
    assert!(hire(&desk, &owner, bea_id, "bea@example.com").is_ok());
    let bea = desk.sign_in("bea@example.com");
    let me = desk.me(&bea).unwrap();
    assert!(me.needs_second_factor && me.roles.is_empty());
    let listed = desk.read::<ListChangeSets>(Some(&bea));
    assert_eq!(code(listed), Some(ProblemCode::NeedsSecondFactor));
    desk.add_app(&bea);
    let me = desk.me(&bea).unwrap();
    assert!(!me.needs_second_factor && !me.roles.is_empty());
    assert!(desk.read::<ListChangeSets>(Some(&bea)).is_ok());
}

#[test]
fn whoever_works_here_keeps_at_least_one_second_factor() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    let (_, codes) = desk.add_app(&owner);
    let refused = desk.act(Some(&owner), &RemoveAuthenticator {});
    assert_eq!(code(refused), Some(ProblemCode::LastSecondFactor));
    assert_eq!(desk.me(&owner).unwrap().second_ways.len(), 2);
    let step: SecondStep = read(desk.act(Some(&owner), &StartConfirm {}));
    let typed = SecondProof::RecoveryCode {
        code: codes[0].0.reveal().into(),
    };
    assert!(desk.show(Some(&owner), &step, typed).is_ok());

    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.add_passkey(&owner, &Device::number(1)).unwrap();
    let credential_id = desk.passkeys(&owner).items[0].credential_id.clone();
    let refused = desk.act(Some(&owner), &RemovePasskey { credential_id });
    assert_eq!(code(refused), Some(ProblemCode::LastSecondFactor));
    assert_eq!(desk.passkeys(&owner).items.len(), 1);

    let desk = Desk::open();
    let session = desk.sign_in("bea@example.com");
    desk.add_app(&session);
    assert!(desk.act(Some(&session), &RemoveAuthenticator {}).is_ok());
    assert_eq!(desk.me(&session).unwrap().second_ways, []);
}

#[test]
fn a_second_factor_from_before_the_first_role_does_not_count() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.add_app(&owner);
    let before = desk.sign_in("bea@example.com");
    desk.add_app(&before);
    let bea = desk.me(&before).unwrap().person_id;
    assert!(hire(&desk, &owner, bea, "bea@example.com").is_ok());
    assert_eq!(code(desk.me(&before)), Some(ProblemCode::NeedsSignIn));

    desk.deliver();
    let session = desk.sign_in("bea@example.com");
    let me = desk.me(&session).unwrap();
    assert!(me.needs_second_factor && me.roles.is_empty());
    assert_eq!(me.second_ways, []);
    desk.add_app(&session);
    let me = desk.me(&session).unwrap();
    assert!(!me.needs_second_factor && !me.roles.is_empty());
}

#[test]
fn someone_who_lost_their_phone_can_change_to_a_new_app_with_a_recovery_code() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.set_password(&owner, GOOD).unwrap();
    let (old_secret, codes) = desk.add_app(&owner);
    desk.pass(1);
    let step = desk.half_way("ana@example.com");
    let typed = SecondProof::RecoveryCode {
        code: codes[0].0.reveal().into(),
    };
    let session = cookie(desk.show(None, &step, typed));
    let new_app: AuthenticatorStarted = read(desk.act(Some(&session), &StartAuthenticator {}));
    let step: SecondStep = read(desk.act(Some(&session), &StartConfirm {}));
    let old_code = shown(&desk, &old_secret);
    assert!(
        desk.show(Some(&session), &step, app_code(&old_code))
            .is_ok()
    );
    desk.pass(1);
    let confirm =
        |code: String| desk.act(Some(&session), &ConfirmAuthenticator { code: code.into() });
    assert!(desk.me(&owner).is_ok());
    assert!(confirm(shown(&desk, &new_app.secret)).is_ok());
    // The lost phone is signed out.
    assert!(desk.me(&owner).is_err());
    desk.pass(1);
    let step: SecondStep = read(desk.act(Some(&session), &StartConfirm {}));
    let old_late = shown(&desk, &old_secret);
    assert_eq!(
        code(desk.show(Some(&session), &step, app_code(&old_late))),
        Some(ProblemCode::WrongCode)
    );
    let new_late = shown(&desk, &new_app.secret);
    assert!(
        desk.show(Some(&session), &step, app_code(&new_late))
            .is_ok()
    );
    let step = desk.half_way("ana@example.com");
    let typed = SecondProof::RecoveryCode {
        code: codes[1].0.reveal().into(),
    };
    assert!(desk.show(None, &step, typed).is_ok());
}

#[test]
fn a_changed_app_signs_the_old_phone_out_and_not_the_one_that_asks() {
    let desk = Desk::open();
    let phone = desk.sign_in("bea@example.com");
    desk.set_password(&phone, GOOD).unwrap();
    let (_, codes) = desk.add_app(&phone);
    let step = desk.half_way("bea@example.com");
    let typed = SecondProof::RecoveryCode {
        code: codes[0].0.reveal().into(),
    };
    let here = cookie(desk.show(None, &step, typed));
    assert!(desk.me(&phone).is_ok());
    let next: AuthenticatorStarted = read(desk.act(Some(&here), &StartAuthenticator {}));
    assert!(desk.me(&phone).is_ok());
    let code_shown = shown(&desk, &next.secret);
    let changed = desk.act(
        Some(&here),
        &ConfirmAuthenticator {
            code: code_shown.into(),
        },
    );
    let more: RecoveryCodes = read(changed);
    assert_eq!(more.codes.len(), 0);
    assert_eq!(code(desk.me(&phone)), Some(ProblemCode::NeedsSignIn));
    assert!(desk.me(&here).is_ok());
}

#[test]
fn someone_who_has_a_factor_and_showed_one_cannot_add_another() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    let person = desk.me(&owner).unwrap().person_id;
    let added = desk.studio.store.0.transact(|tx| {
        tx.run(
            "INSERT INTO authenticators (person_id, secret_sealed, last_step, confirmed_at)
             VALUES (?, 'sealed', 0, 0)",
            &[person.as_str().into()],
        )
    });
    assert_eq!(added, Ok(1));
    let refused = desk.act(Some(&owner), &StartAuthenticator {});
    assert_eq!(code(refused), Some(ProblemCode::NeedsStrongSignIn));
}

#[test]
fn a_colleague_who_resets_the_factors_leaves_the_person_a_client() {
    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    desk.add_app(&owner);
    let bea = desk.sign_in("bea@example.com");
    let bea_id = desk.me(&bea).unwrap().person_id;
    assert!(hire(&desk, &owner, bea_id.clone(), "bea@example.com").is_ok());
    let bea = desk.sign_in("bea@example.com");
    desk.add_app(&bea);
    let reset = ResetSecondFactor {
        person_id: bea_id,
        email: Some("bea@example.com".into()),
    };
    assert!(desk.act(Some(&owner), &reset).is_ok());
    desk.deliver();
    let again = desk.sign_in("bea@example.com");
    let me = desk.me(&again).unwrap();
    assert!(me.needs_second_factor && me.roles.is_empty());
    desk.add_app(&again);
    let me = desk.me(&again).unwrap();
    assert!(!me.needs_second_factor && !me.roles.is_empty());
}
