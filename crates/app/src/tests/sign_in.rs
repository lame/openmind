use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::me::{Me, Sessions, SignOut};
use openmind_contract::sign_in::{
    CodeSent, FinishEmailSignIn, SetUp, SignInAnswer, StartEmailSignIn,
};
use openmind_core::sign_in::Client;
use openmind_ports::ambient::Clock;
use openmind_ports::messages::{MailNews, Reached};
use openmind_ports::repos::Store;
use openmind_ports::service::FaultKind;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{no_apps, no_cards};
use super::office::wrong;
use super::*;
use crate::action::SessionChange;
use crate::effects::{Outside, run_due};
use crate::marketing::returned;
use crate::me::{GetMe, ListSessions};
use crate::sign_in::caller;

/// A studio with a clock and a mailbox, used only as the outside can: by requests.
pub struct Desk {
    pub studio: Studio,
    pub clock: SetClock,
    pub mail: Mailbox,
    presses: std::cell::Cell<u32>,
    /// Where the requests come from.
    pub network: std::cell::Cell<&'static str>,
    /// What the browser keeps, if the studio trusts it at its desk.
    pub computer: std::cell::RefCell<Option<Secret>>,
}

impl Desk {
    pub fn of(studio: Studio) -> Self {
        Self {
            studio,
            clock: SetClock::at("2027-01-05T14:00:00Z".parse().unwrap()),
            mail: Mailbox::default(),
            presses: std::cell::Cell::default(),
            network: std::cell::Cell::new("192.0.2.1"),
            computer: std::cell::RefCell::default(),
        }
    }

    pub fn open() -> Self {
        Self::of(Studio::set_up())
    }

    pub fn with<T>(&self, token: Option<&str>, work: impl FnOnce(&Ask<'_>) -> T) -> T {
        let caller = caller(
            &self.studio.store,
            token,
            (self.clock.now(), "https://studio.example"),
        )
        .unwrap();
        let computer = self.computer.borrow();
        let ask = Ask {
            session: caller.session.as_ref(),
            desk: computer.as_ref(),
            now: self.clock.now(),
            network: self.network.get(),
            ..self.studio.ask(&caller.actor)
        };
        work(&ask)
    }

    pub fn act<C: Command>(&self, token: Option<&str>, command: &C) -> Outcome {
        self.presses.set(self.presses.get().saturating_add(1));
        let key = format!("press-number-{:05}", self.presses.get());
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(command).unwrap()),
            idempotency_key: Some(&key),
        };
        self.with(token, |ask| execute::<C>(&self.studio.store, ask, sent))
    }

    pub fn read<Q: Query>(&self, token: Option<&str>) -> Outcome {
        self.with(token, |ask| answer::<Q>(&self.studio.store, ask, NOTHING))
    }

    pub fn me(&self, token: &str) -> Result<Me, Failed> {
        let answer = self.read::<GetMe>(Some(token))?;
        Ok(serde_json::from_str(&answer.body).unwrap())
    }

    pub fn deliver(&self) -> Timestamp {
        let outside = Outside {
            store: &self.studio.store,
            clock: &self.clock,
            pause: &self.clock,
            secrets: &self.studio.secrets,
            ids: &self.studio.ids,
            messages: &self.mail,
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            entropy: &CountedBytes::default(),
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        run_due(outside).now_or_never().unwrap().unwrap()
    }

    pub fn hears_that_it_came_back(&self, email: &str, minutes_ago: i64) {
        let ago = SignedDuration::from_mins(minutes_ago);
        let news = MailNews::CameBack(Reached {
            to: vec![email.parse().unwrap()],
            at: self.clock.now().checked_sub(ago).unwrap(),
        });
        let ask = self.studio.ask(&Actor::Visitor);
        returned::hear(&self.studio.store, &ask, &news).unwrap();
    }

    pub fn returned(&self) -> i64 {
        let noted = "SELECT count(*) AS n FROM returned_mail";
        self.studio.count(noted)
    }

    pub fn start(&self, email: &str) -> Result<CodeSent, Failed> {
        let start = StartEmailSignIn {
            email: email.into(),
            language: None,
        };
        let answer = self.act(None, &start)?;
        Ok(serde_json::from_str(&answer.body).unwrap())
    }

    /// The code of the last email.
    pub fn code(&self) -> String {
        self.deliver();
        let sent = self.mail.sent.borrow();
        // A code goes before other news that is due at the same time.
        let is_code = |subject: &&str| subject.starts_with(|first: char| first.is_ascii_digit());
        let mut subjects = sent.iter().rev().map(|message| message.subject.as_str());
        subjects.find(is_code).unwrap().chars().take(9).collect()
    }

    pub fn finish(&self, sent: &CodeSent, code: &str, client: Client) -> Outcome {
        let finish = FinishEmailSignIn {
            challenge_id: sent.challenge_id.clone(),
            code: code.into(),
            client,
        };
        self.act(None, &finish)
    }

    /// Signs in on a phone and gives the token.
    pub fn sign_in(&self, email: &str) -> String {
        let sent = self.start(email).unwrap();
        let answer = self.finish(&sent, &self.code(), Client::Ios).unwrap();
        let done: SignInAnswer = serde_json::from_str(&answer.body).unwrap();
        let SignInAnswer::SignedIn(done) = done else {
            panic!("asked for a second step");
        };
        done.token.unwrap().0.reveal().to_owned()
    }

    pub fn pass(&self, minutes: i64) {
        self.clock.pass(SignedDuration::from_mins(minutes));
    }
}

pub fn cookie(outcome: Outcome) -> String {
    let SessionChange::Start(secret) = outcome.unwrap().session else {
        panic!("no cookie");
    };
    secret.reveal().to_owned()
}

#[test]
fn a_new_instance_is_set_up_once_and_its_owner_is_signed_in() {
    let desk = Desk::of(Studio::empty());
    let done = desk.act(None, &SetUp::example());
    let body = done.as_ref().unwrap().body.clone();
    let token = cookie(done);
    assert!(!body.contains(&token), "scripts of the page could read it");
    let me = desk.me(&token).unwrap();
    assert_eq!(me.given_name.as_str(), "Ana");
    assert!(me.needs_second_factor);
    assert!(me.roles.is_empty() && me.permissions.is_empty());
    assert_eq!(desk.studio.instance().unwrap().name, "Harbour Yoga");
    let again = desk.act(None, &SetUp::example());
    assert_eq!(code(again), Some(ProblemCode::AlreadySetUp));
}

#[test]
fn five_wrong_set_up_codes_close_the_set_up_until_there_is_a_new_code() {
    let mut desk = Desk::of(Studio::empty());
    let wrong = SetUp {
        code: "some-other-long-code".into(),
        ..SetUp::example()
    };
    for _ in 0..5 {
        assert_eq!(code(desk.act(None, &wrong)), Some(ProblemCode::WrongCode));
    }
    let right = desk.act(None, &SetUp::example());
    assert_eq!(code(right), Some(ProblemCode::CodeOver));
    let new = "a-new-and-long-code";
    desk.studio.secrets.set_up_code = Some(Secret::new(new.to_owned()));
    let right = SetUp {
        code: new.into(),
        ..SetUp::example()
    };
    assert!(desk.act(None, &right).is_ok());
}

#[test]
fn without_a_long_set_up_code_nobody_can_set_up() {
    let mut desk = Desk::of(Studio::empty());
    for own in [None, Some(""), Some("short")] {
        desk.studio.secrets.set_up_code = own.map(|code| Secret::new(code.to_owned()));
        let typed = SetUp {
            code: own.filter(|code| !code.is_empty()).unwrap_or("any").into(),
            ..SetUp::example()
        };
        assert_eq!(code(desk.act(None, &typed)), Some(ProblemCode::CodeOver));
    }
}

fn waits(desk: &Desk) -> bool {
    let email = "late@example.com".parse().unwrap();
    let mut waits = false;
    let looked = desk.studio.store.look(&mut |repos| {
        waits = repos.people().waits_for_studio(&email)?;
        Ok(())
    });
    looked.unwrap();
    waits
}

/// They would find an empty account, and the address would be taken for their own.
#[test]
fn an_address_that_waits_for_the_studio_begins_no_second_account() {
    let desk = Desk::open();
    desk.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000020000000000000000', 'Bo', 'Eng', 'active', 0, 0);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, added_later)
         VALUES ('cnt_00000000910000000000000000', 'per_00000000020000000000000000', 'email',
           'late@example.com', 1);
         INSERT INTO payment_customers (person_id, merchant_id, provider_customer)
         VALUES ('per_00000000020000000000000000', 'mer_00000000010000000000000000', 'cus_1');",
    );
    let people = desk.studio.count("SELECT count(*) AS n FROM people");
    let sent = desk.start("late@example.com").unwrap();
    let refused = desk.finish(&sent, &desk.code(), Client::Ios);
    assert_eq!(code(refused), Some(ProblemCode::SignInBlocked));
    assert_eq!(
        desk.studio.count("SELECT count(*) AS n FROM people"),
        people
    );
    // Someone who has another way in does not stand in the way of whoever reads this.
    let other_way = "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in)
        VALUES ('cnt_00000000920000000000000000', 'per_00000000020000000000000000', 'email',
          'bo@example.com', 1)";
    assert!(waits(&desk));
    desk.studio.script(other_way);
    assert!(!waits(&desk));
    desk.studio
        .script("DELETE FROM contact_points WHERE sign_in = 1");
    // Once they are let in, the same address opens their own.
    desk.studio
        .script("UPDATE contact_points SET added_later = 0");
    let me = desk.me(&desk.sign_in("late@example.com")).unwrap();
    assert_eq!(me.person_id, id(2));
}

#[test]
fn a_currency_without_cents_is_refused() {
    let desk = Desk::of(Studio::empty());
    let of = |currency: &str| SetUp {
        currency: currency.into(),
        ..SetUp::example()
    };
    for no in ["JPY", "KWD", "usd"] {
        let refused = wrong(desk.act(None, &of(no)));
        assert_eq!(refused, [("currency".to_owned(), FieldCode::WrongForm)]);
    }
    assert!(desk.act(None, &of("COP")).is_ok());
}

#[test]
fn someone_new_signs_in_with_the_code_of_the_email() {
    let desk = Desk::open();
    let sent = desk.start(" Bea@Example.com").unwrap();
    let typed = desk.code();
    assert_eq!(desk.mail.sent.borrow()[0].to.as_str(), "bea@example.com");
    let token = cookie(desk.finish(&sent, &typed, Client::Web));
    let me = desk.me(&token).unwrap();
    assert_eq!((me.given_name.as_str(), me.roles.len()), ("", 0));
    desk.hears_that_it_came_back("bea@example.com", 0);
    assert_eq!(desk.returned(), 1);
    // The next time it is the same person.
    let again = desk.me(&desk.sign_in("bea@example.com")).unwrap();
    assert_eq!(again.person_id, me.person_id);
    // The code did arrive, so emails to that address do.
    assert_eq!(desk.returned(), 0);
    // This happened before the code was typed in, and is told only now.
    desk.hears_that_it_came_back("bea@example.com", 1);
    assert_eq!(desk.returned(), 0);
    // A code works once.
    let twice = desk.finish(&sent, &typed, Client::Web);
    assert_eq!(code(twice), Some(ProblemCode::CodeOver));
}

#[test]
fn a_wrong_code_counts_and_five_end_it() {
    let desk = Desk::open();
    let sent = desk.start("bea@example.com").unwrap();
    let right = desk.code();
    for _ in 0..5 {
        let wrong = desk.finish(&sent, "0000 0000", Client::Web);
        assert_eq!(code(wrong), Some(ProblemCode::WrongCode));
    }
    let late = desk.finish(&sent, &right, Client::Web);
    assert_eq!(code(late), Some(ProblemCode::CodeOver));
}

#[test]
fn a_code_ends_after_ten_minutes() {
    let desk = Desk::open();
    let sent = desk.start("bea@example.com").unwrap();
    let right = desk.code();
    desk.pass(10);
    let late = desk.finish(&sent, &right, Client::Web);
    assert_eq!(code(late), Some(ProblemCode::CodeOver));
}

#[test]
fn one_address_gets_five_codes_an_hour() {
    let desk = Desk::open();
    for _ in 0..5 {
        assert!(desk.start("bea@example.com").is_ok());
    }
    let sixth = desk.start("bea@example.com");
    assert_eq!(code(sixth), Some(ProblemCode::TooManyRequests));
    assert!(desk.start("cleo@example.com").is_ok());
    desk.pass(61);
    assert!(desk.start("bea@example.com").is_ok());
}

#[test]
fn an_address_that_a_family_shares_signs_in_the_parent() {
    let desk = Desk::open();
    desk.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
           ('per_00000000020000000000000000', 'Kit', 'Lee', 'active', 1, 1),
           ('per_00000000030000000000000000', 'Lou', 'Lee', 'active', 2, 2);
         INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
           ('per_00000000030000000000000000', 'per_00000000020000000000000000', 1, 1);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value) VALUES
           ('cnt_1', 'per_00000000020000000000000000', 'email', 'lee@example.com'),
           ('cnt_2', 'per_00000000030000000000000000', 'email', 'lee@example.com');",
    );
    let me = desk.me(&desk.sign_in("lee@example.com")).unwrap();
    assert_eq!(me.given_name, "Lou");
}

#[test]
fn a_session_ends_by_signing_out_by_disuse_or_with_its_person() {
    let desk = Desk::open();
    let token = desk.sign_in("bea@example.com");
    let other = desk.sign_in("bea@example.com");
    let sessions = desk.read::<ListSessions>(Some(&token)).unwrap();
    let sessions: Sessions = serde_json::from_str(&sessions.body).unwrap();
    let current = sessions.items.iter().filter(|session| session.current);
    assert_eq!((sessions.items.len(), current.count()), (2, 1));

    let out = desk.act(Some(&other), &SignOut {}).unwrap();
    assert_eq!(out.session, SessionChange::End);
    assert_eq!(code(desk.me(&other)), Some(ProblemCode::NeedsSignIn));

    // Used on day 29, so day 31 still finds it. Then a month without use ends it.
    for (days, open) in [(29, true), (2, true), (31, false)] {
        desk.pass(days * 24 * 60);
        assert_eq!(desk.me(&token).is_ok(), open, "after {days} days");
    }

    let token = desk.sign_in("bea@example.com");
    desk.studio
        .script("UPDATE people SET state = 'archived' WHERE given_name = ''");
    assert_eq!(code(desk.me(&token)), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn nobody_ends_the_session_of_another() {
    let desk = Desk::open();
    let bea = desk.sign_in("bea@example.com");
    let cleo = desk.sign_in("cleo@example.com");
    let sessions = desk.read::<ListSessions>(Some(&bea)).unwrap();
    let sessions: Sessions = serde_json::from_str(&sessions.body).unwrap();
    let end = openmind_contract::me::EndSession {
        session_id: sessions.items[0].session_id.clone(),
    };
    let tried = desk.act(Some(&cleo), &end);
    assert_eq!(code(tried), Some(ProblemCode::NotFound));
    assert!(desk.act(Some(&bea), &end).is_ok());
    assert_eq!(code(desk.me(&bea)), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn a_code_by_email_is_strong_for_a_client_and_never_for_staff() {
    let desk = Desk::open();
    let client = desk.sign_in("bea@example.com");
    assert!(desk.me(&client).unwrap().strong);
    desk.pass(11);
    assert!(!desk.me(&client).unwrap().strong);

    let desk = Desk::of(Studio::empty());
    let owner = cookie(desk.act(None, &SetUp::example()));
    assert!(!desk.me(&owner).unwrap().strong);
}

#[test]
fn an_email_that_fails_is_tried_again_and_a_missing_service_waits_for_a_person() {
    let desk = Desk::open();
    desk.mail.faults.borrow_mut().push(FaultKind::Down);
    desk.start("bea@example.com").unwrap();
    let next = desk.deliver();
    assert_eq!(desk.mail.sent.borrow().len(), 0);
    assert_eq!(next.duration_since(desk.clock.now()).as_secs(), 10);
    desk.pass(1);
    desk.deliver();
    assert_eq!(desk.mail.sent.borrow().len(), 1);

    desk.mail.faults.borrow_mut().push(FaultKind::SignIn);
    desk.start("bea@example.com").unwrap();
    desk.deliver();
    let waiting = "SELECT count(*) AS n FROM effects WHERE state = 'needs_person'";
    assert_eq!(desk.studio.count(waiting), 1);
}

/// Whoever asks on purpose uses up only what their own network gets.
#[test]
fn a_stranger_who_asks_for_codes_does_not_keep_the_person_out() {
    let desk = Desk::open();
    let too_many = Some(ProblemCode::TooManyRequests);
    let strangers = ["192.0.2.66", "2001:db8:1:2::1", "192.0.2.68"];
    for network in strangers {
        desk.network.set(network);
        for _ in 0..5 {
            desk.start("bea@example.com").unwrap();
        }
        assert_eq!(code(desk.start("bea@example.com")), too_many);
    }
    // Whoever has one of the newer addresses can have a whole range of them.
    desk.network.set("2001:db8:1:3::2");
    assert_eq!(code(desk.start("bea@example.com")), too_many);

    desk.network.set("192.0.2.1");
    desk.sign_in("bea@example.com");
    for _ in 0..4 {
        desk.start("bea@example.com").unwrap();
    }
    // Twenty went there, and no mailbox gets more.
    desk.network.set("192.0.2.69");
    assert_eq!(code(desk.start("bea@example.com")), too_many);
    desk.start("cleo@example.com").unwrap();
    desk.pass(61);
    desk.start("bea@example.com").unwrap();
}

#[test]
fn a_code_that_is_over_is_not_sent() {
    let desk = Desk::open();
    desk.start("bea@example.com").unwrap();
    desk.pass(10);
    desk.deliver();
    assert_eq!(desk.mail.sent.borrow().len(), 0);
    let dropped = "SELECT count(*) AS n FROM effects WHERE state = 'dropped'";
    assert_eq!(desk.studio.count(dropped), 1);
}

#[test]
fn no_address_token_or_code_is_kept_in_the_open() {
    let desk = Desk::open();
    let sent = desk.start("bea@example.com").unwrap();
    let typed = desk.code().replace(' ', "");
    let dump = |sql| -> String {
        let rows: Result<Vec<String>, DbFault> = desk
            .studio
            .store
            .0
            .look(|tx| tx.rows(sql, &[], |row| row.text("all_of_it")));
        rows.unwrap().concat()
    };
    let kept = dump(
        "SELECT data_json || subject_hash || from_hash AS all_of_it FROM auth_challenges
         UNION ALL SELECT effect_json || once_key || lane FROM effects",
    );
    assert!(!kept.is_empty() && !kept.contains("192.0.2"));
    assert!(!kept.contains("bea") && !kept.contains(&typed));
    let token = cookie(desk.finish(&sent, &typed, Client::Web));
    let kept = dump(
        "SELECT token_hash AS all_of_it FROM auth_sessions
         UNION ALL SELECT event_json FROM events UNION ALL SELECT answer_json FROM command_receipts",
    );
    assert!(!kept.contains(&token) && !kept.contains("bea"));
}
