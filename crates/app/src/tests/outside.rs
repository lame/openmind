//! Signing in with another service, with a service made of code.

use std::cell::RefCell;

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::FutureExt;
use openmind_contract::outside::{
    FinishOutsideSignIn, OutsideStarted, RemoveSignInProvider, ServiceSecret, SetSignInProvider,
    SignInProviders, StartOutsideSignIn,
};
use openmind_contract::sign_in::{SetUp, SignInAnswer, Token};
use openmind_core::agent::Program;
use openmind_core::outside::{Provider, code_challenge};
use openmind_core::sign_in::{CODE_LASTS, Client, after};
use openmind_ports::ambient::Clock;
use openmind_ports::http::Url;
use openmind_ports::outside_sign_in::{CodeExchange, OutsideSignIn};
use openmind_ports::programs::Programs;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use serde_json::{Value, json};

use super::cards::{no_apps, no_cards, no_old_systems};
use super::second_factor::read;
use super::sign_in::{Desk, cookie};
use super::*;
use crate::before::{Services, before};
use crate::sign_in::ListSignInProviders;
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

/// Answers with these claims, or with a fault, and keeps what it was asked.
struct Elsewhere {
    answer: Result<Value, FaultKind>,
    asked: RefCell<Vec<CodeExchange>>,
}

#[async_trait(?Send)]
impl OutsideSignIn for Elsewhere {
    async fn exchange(&self, exchange: &CodeExchange) -> Result<Secret, ServiceFault> {
        self.asked.borrow_mut().push(exchange.clone());
        let claims = self.answer.clone().map_err(|kind| ServiceFault {
            service: Service::SignInProvider,
            step: Step("sign_in.exchange_code"),
            kind,
            status: None,
            code: None,
            retry_after: None,
        })?;
        let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
        Ok(Secret::new(format!("e30.{claims}.c2ln")))
    }
}

struct NoPrograms;

#[async_trait(?Send)]
impl Programs for NoPrograms {
    async fn describe(&self, _address: Url) -> Result<Program, ServiceFault> {
        unreachable!("no program takes part in a sign-in")
    }
}

/// One part of the address that the person was sent to.
fn part(started: &OutsideStarted, name: &str) -> String {
    let (_, parts) = started.address.split_once('?').unwrap();
    let mut parts = parts.split('&').filter_map(|part| part.split_once('='));
    parts
        .find(|(other, _)| *other == name)
        .unwrap()
        .1
        .to_owned()
}

impl Desk {
    fn with_google() -> Self {
        let desk = Self::open();
        let done = desk.with(None, |ask| {
            let boss = owner(1);
            let ask = Ask {
                actor: &boss,
                ..*ask
            };
            let input = serde_json::to_string(&SetSignInProvider::example()).unwrap();
            let sent = Sent {
                input: Input::Json(&input),
                idempotency_key: Some(KEY),
            };
            execute::<SetSignInProvider>(&desk.studio.store, &ask, sent)
        });
        assert!(done.is_ok());
        desk
    }

    fn go(&self) -> OutsideStarted {
        let provider = Provider::Google;
        read(self.act(None, &StartOutsideSignIn { provider }))
    }

    /// What Google says of someone who went there.
    fn says(&self, started: &OutsideStarted, subject: &str, email: &str) -> Value {
        let soon = after(self.clock.now(), CODE_LASTS);
        json!({
            "iss": "https://accounts.google.com",
            "aud": "the-company-at-google",
            "exp": soon.as_second(),
            "sub": subject,
            "nonce": part(started, "nonce"),
            "email": email,
            "email_verified": true,
            "hd": "example.com",
            "given_name": "Bea",
            "family_name": "Lee",
        })
    }

    fn come_back(&self, elsewhere: &Elsewhere, finish: &FinishOutsideSignIn) -> Outcome {
        let input = serde_json::to_string(finish).unwrap();
        self.with(None, |ask| {
            let path = FinishOutsideSignIn::FACTS.path;
            let services = Services {
                sign_in: elsewhere,
                programs: &NoPrograms,
                accounts: &no_cards(),
                apps: &no_apps(),
                old_systems: &no_old_systems(),
                texting: &Phones::default(),
                videos: &VideoShelf::default(),
                rooms: &LiveHouse::default(),
                robots: &MadeUpRobots,
            };
            let said = before(services, &self.studio.store, ask, (path, &input));
            let said = said.now_or_never().unwrap()?;
            let ask = Ask {
                outside: said.as_ref(),
                ..*ask
            };
            let sent = Sent {
                input: Input::Json(&input),
                idempotency_key: Some(KEY),
            };
            execute::<FinishOutsideSignIn>(&self.studio.store, &ask, sent)
        })
    }

    fn sign_in_as(&self, subject: &str, email: &str) -> Outcome {
        let started = self.go();
        let said = self.says(&started, subject, email);
        self.come_back(&answers(said), &finish(&started))
    }
}

fn answers(claims: Value) -> Elsewhere {
    Elsewhere {
        answer: Ok(claims),
        asked: RefCell::default(),
    }
}

fn finish(started: &OutsideStarted) -> FinishOutsideSignIn {
    FinishOutsideSignIn {
        challenge_id: started.challenge_id.clone(),
        browser_secret: started.browser_secret.clone(),
        code: Token(Secret::new("the-code".to_owned())),
        client: Client::Web,
    }
}

#[test]
fn someone_new_comes_in_with_their_name_and_is_known_the_next_time() {
    let desk = Desk::with_google();
    let started = desk.go();
    assert_eq!(part(&started, "state"), started.challenge_id.as_str());
    let google = answers(desk.says(&started, "77", "bea@example.com"));
    let session = cookie(desk.come_back(&google, &finish(&started)));
    let asked = google.asked.borrow();
    let verifier = asked[0].verifier.reveal();
    assert_eq!(part(&started, "code_challenge"), code_challenge(verifier));
    assert_eq!(asked[0].client_secret.reveal(), "from-the-service");
    assert_eq!(
        asked[0].return_address,
        "https://studio.example/sign-in/return"
    );
    let bea = desk.me(&session).unwrap();
    assert_eq!(
        (bea.given_name.as_str(), bea.family_name.as_str()),
        ("Bea", "Lee")
    );

    // The same person there, whatever their address is by now.
    let session = cookie(desk.sign_in_as("77", "new@example.com"));
    assert_eq!(desk.me(&session).unwrap().person_id, bea.person_id);
    // Their emailed code opens the same account.
    let session = desk.sign_in("bea@example.com");
    assert_eq!(desk.me(&session).unwrap().person_id, bea.person_id);
}

#[test]
fn an_address_opens_what_is_here_only_if_it_is_surely_theirs() {
    let desk = Desk::with_google();
    let bea = desk.me(&desk.sign_in("bea@example.com")).unwrap();
    let session = cookie(desk.sign_in_as("77", "bea@example.com"));
    assert_eq!(desk.me(&session).unwrap().person_id, bea.person_id);

    desk.deliver();
    let told = desk.mail.sent.borrow().last().unwrap().subject.clone();
    assert!(told.starts_with("Another service, such as Google, now signs you in"));
}

/// It may have a new owner, who would share an account that the one before began.
#[test]
fn an_old_address_at_google_opens_nothing_and_begins_nothing() {
    let desk = Desk::with_google();
    desk.sign_in("cleo@example.com");
    let try_with = |email: &str| {
        let started = desk.go();
        let mut said = desk.says(&started, "99", email);
        said["hd"] = Value::Null;
        code(desk.come_back(&answers(said), &finish(&started)))
    };
    let use_code = Some(ProblemCode::UseEmailCode);
    assert_eq!(try_with("cleo@example.com"), use_code);
    assert_eq!(try_with("dora@example.com"), use_code);
    let known =
        "SELECT (SELECT count(*) FROM people) + (SELECT count(*) FROM outside_identities) AS n";
    let before = desk.studio.count(known);
    // Whoever reads the mailbox now begins the account, and Google still does not open it.
    desk.sign_in("dora@example.com");
    assert_eq!(desk.studio.count(known), before.saturating_add(1));
    assert_eq!(try_with("dora@example.com"), use_code);
}

#[test]
fn someone_with_a_second_factor_is_asked_for_it_here_too() {
    let desk = Desk::with_google();
    let session = desk.sign_in("bea@example.com");
    desk.add_app(&session);
    let answer: SignInAnswer = read(desk.sign_in_as("77", "bea@example.com"));
    assert!(matches!(answer, SignInAnswer::SecondStep(_)));
}

#[test]
fn only_the_browser_that_left_can_come_back_and_only_once() {
    let desk = Desk::with_google();
    let started = desk.go();
    let google = answers(desk.says(&started, "77", "bea@example.com"));
    let stolen = FinishOutsideSignIn {
        browser_secret: desk.go().browser_secret,
        ..finish(&started)
    };
    let stolen = desk.come_back(&google, &stolen);
    assert_eq!(code(stolen), Some(ProblemCode::CodeOver));
    assert!(google.asked.borrow().is_empty(), "nobody was asked");
    assert!(desk.come_back(&google, &finish(&started)).is_ok());
    let twice = desk.come_back(&google, &finish(&started));
    assert_eq!(code(twice), Some(ProblemCode::CodeOver));

    let started = desk.go();
    let google = answers(desk.says(&started, "77", "bea@example.com"));
    desk.pass(10);
    let late = desk.come_back(&google, &finish(&started));
    assert_eq!(code(late), Some(ProblemCode::CodeOver));
}

#[test]
fn an_answer_for_another_sign_in_or_a_fault_signs_nobody_in() {
    let desk = Desk::with_google();
    let (first, second) = (desk.go(), desk.go());
    let google = answers(desk.says(&second, "77", "bea@example.com"));
    let mixed = desk.come_back(&google, &finish(&first));
    assert_eq!(code(mixed), Some(ProblemCode::ServiceUnavailable));
    for (fault, expected) in [
        (FaultKind::Refused, ProblemCode::WrongCode),
        (FaultKind::Down, ProblemCode::ServiceUnavailable),
        (FaultKind::SignIn, ProblemCode::ServiceUnavailable),
    ] {
        let google = Elsewhere {
            answer: Err(fault),
            asked: RefCell::default(),
        };
        let failed = desk.come_back(&google, &finish(&first));
        assert_eq!(code(failed), Some(expected));
    }
}

#[test]
fn a_service_is_turned_on_with_a_secret_that_works_and_is_never_shown() {
    let desk = Desk::with_google();
    let boss = owner(1);
    let ask = desk.studio.ask(&boss);
    let list = || -> SignInProviders {
        read(answer::<ListSignInProviders>(
            &desk.studio.store,
            &ask,
            NOTHING,
        ))
    };
    let on = list()
        .items
        .into_iter()
        .filter(|item| item.client_id.is_some());
    assert_eq!(on.map(|item| item.name).collect::<Vec<_>>(), ["Google"]);
    let offered = desk.studio.instance().unwrap().sign_in_with;
    assert_eq!(offered[0].name, "Google");
    let sealed: Result<Vec<String>, DbFault> = desk.studio.store.0.look(|tx| {
        let sql = "SELECT secret_sealed FROM sign_in_providers";
        tx.rows(sql, &[], |row| row.text("secret_sealed"))
    });
    assert!(!sealed.unwrap()[0].contains("from-the-service"));

    let run =
        |input: String,
         key: &str,
         run: fn(&dyn openmind_ports::repos::Store, &Ask<'_>, Sent<'_>) -> Outcome| {
            let sent = Sent {
                input: Input::Json(&input),
                idempotency_key: Some(key),
            };
            run(&desk.studio.store, &ask, sent)
        };
    let text = |text: &str| Token(Secret::new(text.to_owned()));
    let key = ServiceSecret::AppleKey {
        team_id: "TEAM".to_owned(),
        key_id: "KEY".to_owned(),
        private_key: text("not a key"),
    };
    for secret in [key, ServiceSecret::Text { secret: text("x") }] {
        let set = SetSignInProvider {
            provider: Provider::Apple,
            client_id: "the-company-at-apple".to_owned(),
            secret,
        };
        let set = serde_json::to_string(&set).unwrap();
        let refused = run(set, "press-number-1111", execute::<SetSignInProvider>);
        assert_eq!(code(refused), Some(ProblemCode::WrongFields));
    }
    let remove = serde_json::to_string(&RemoveSignInProvider::example()).unwrap();
    assert!(run(remove, "press-number-2222", execute::<RemoveSignInProvider>).is_ok());
    assert_eq!(desk.studio.instance().unwrap().sign_in_with, []);
}

#[test]
fn nobody_without_the_role_and_a_second_factor_turns_a_service_on() {
    let desk = Desk::of(Studio::empty());
    let boss = cookie(desk.act(None, &SetUp::example()));
    let client = desk.sign_in("bea@example.com");
    let set = SetSignInProvider::example();
    let tried = desk.act(Some(&client), &set);
    assert_eq!(code(tried), Some(ProblemCode::NotAllowed));
    let tried = desk.act(Some(&boss), &set);
    assert_eq!(code(tried), Some(ProblemCode::NeedsSecondFactor));
    desk.add_app(&boss);
    assert!(desk.act(Some(&boss), &set).is_ok());
}

/// It would still open the account after a colleague has to begin anew.
#[test]
fn a_service_is_linked_to_staff_only_once_they_have_a_second_factor() {
    let desk = Desk::with_google();
    let bea = desk.sign_in("bea@example.com");
    let person = desk.me(&bea).unwrap().person_id;
    desk.studio
        .store
        .0
        .transact(|tx| {
            tx.run(
                "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
                 VALUES ('rol_00000000090000000000000000', ?, 'front_desk', 0)",
                &[person.as_str().into()],
            )
        })
        .unwrap();
    let back = || {
        let started = desk.go();
        let said = desk.says(&started, "g-9", "bea@example.com");
        desk.come_back(&answers(said), &finish(&started))
    };
    assert_eq!(code(back()), Some(ProblemCode::UseEmailCode));
    let linked = "SELECT count(*) AS n FROM outside_identities";
    assert_eq!(desk.studio.count(linked), 0);
    desk.add_app(&bea);
    assert!(matches!(read(back()), SignInAnswer::SecondStep(_)));
    assert_eq!(desk.studio.count(linked), 1);
}
