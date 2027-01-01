//! A server of the studio's own is told what happens, in order, and nobody else can.

use futures_util::FutureExt;
use openmind_contract::erasing::ErasePerson;
use openmind_contract::webhooks::{
    AddWebhook, ListEvents, PublicEvent, PublicEventKind, PublicEvents, ReplaceWebhookSecret,
    ResumeWebhook, WebhookInfo, WebhookSecret, Webhooks,
};
use openmind_core::signed::signed_by;
use openmind_ports::service::FaultKind;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::booking::{Desk, EVE};
use super::cards::{no_apps, no_cards};
use super::office::{ANA, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::effects::{Outside, run_apps};
use crate::webhooks::ListWebhooks;

struct Told {
    desk: Desk,
    websites: SomeWebsites,
    made: WebhookSecret,
}

impl Told {
    fn of(kinds: &[PublicEventKind]) -> Self {
        let desk = Desk::open();
        let add = AddWebhook {
            kinds: kinds.to_vec(),
            ..AddWebhook::example()
        };
        Self {
            made: read(desk.act(ANA, &add)),
            websites: SomeWebsites::default(),
            desk,
        }
    }

    /// What is due then goes out.
    fn sends_at(&self, now: &str) -> usize {
        self.runs_at(now);
        self.websites.told.borrow().len()
    }

    /// Answers when it wants to run again.
    fn runs_at(&self, now: &str) -> Timestamp {
        let studio = &self.desk.classes.office.studio;
        let outside = Outside {
            store: &studio.store,
            clock: &SetClock::at(now.parse().unwrap()),
            pause: &SetClock::at(now.parse().unwrap()),
            secrets: &studio.secrets,
            ids: &studio.ids,
            messages: &Mailbox::default(),
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            entropy: &CountedBytes::default(),
            websites: &self.websites,
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        run_apps(outside).now_or_never().unwrap().unwrap()
    }

    fn heard(&self) -> Vec<PublicEvent> {
        let told = self.websites.told.borrow();
        let told = told.iter();
        told.map(|(_, news)| serde_json::from_str(&news.body).unwrap())
            .collect()
    }

    fn info(&self) -> WebhookInfo {
        let office = &self.desk.classes.office;
        read::<Webhooks>(office.look::<ListWebhooks>(ANA))
            .items
            .remove(0)
    }

    /// Whether this secret signed the last message.
    fn is_signed_with(&self, made: &WebhookSecret) -> bool {
        let told = self.websites.told.borrow();
        let (_, news) = told.last().unwrap();
        let mut parts = news.signature.split(',');
        let at = parts.next().and_then(|at| at.strip_prefix("t=")).unwrap();
        let said = [at.as_bytes(), b".", news.body.as_bytes()];
        let marks = parts.filter_map(|part| part.strip_prefix("v1="));
        signed_by(&made.secret.0, &said, marks)
    }
}

const FIRST: &str = "2027-01-05T14:00:01Z";

fn is_booked(event: &PublicEvent, (session, person): (&str, &str)) {
    assert_eq!(event.kind, PublicEventKind::BookingChanged);
    assert_eq!(event.state.as_deref(), Some("booked"));
    assert_eq!(event.ids["session_id"], session);
    assert_eq!(event.ids["person_id"], person);
}

#[test]
fn a_server_hears_of_what_it_asked_for_and_of_nothing_before() {
    let told = Told::of(&[PublicEventKind::BookingChanged]);
    let class = told.desk.class("2027-01-06", 10);
    told.desk.give_pass(EVE, 5);
    assert_eq!(told.sends_at(FIRST), 0);
    assert!(told.desk.book(EVE, &class).is_ok());
    assert_eq!(told.sends_at(FIRST), 1);
    assert_eq!(told.sends_at("2027-01-05T15:00:00Z"), 1);

    let person = id::<openmind_core::id::Person>(EVE);
    is_booked(&told.heard()[0], (class.as_str(), person.as_str()));
    assert!(told.is_signed_with(&told.made));
    assert!(told.info().last_heard_at.is_some());
}

#[test]
fn what_failed_is_told_again_in_order_until_a_day_is_over() {
    let told = Told::of(&[PublicEventKind::ClassChanged]);
    let first = told.desk.class("2027-01-06", 10);
    let second = told.desk.class("2027-01-07", 10);
    told.websites.faults.borrow_mut().push(FaultKind::Refused);
    assert_eq!(told.sends_at(FIRST), 1);
    assert!(told.info().failing_since.is_some());
    assert_eq!(told.sends_at("2027-01-05T14:10:00Z"), 3);
    let heard = told.heard();
    let ids: Vec<_> = heard.iter().map(|event| &event.ids["session_id"]).collect();
    assert_eq!(ids, [first.as_str(), first.as_str(), second.as_str()]);
    assert_eq!(told.info().failing_since, None);
}

#[test]
fn a_server_that_breaks_halfway_does_not_keep_us_awake() {
    let told = Told::of(&[PublicEventKind::ClassChanged]);
    told.desk.class("2027-01-06", 10);
    assert_eq!(told.sends_at(FIRST), 1);
    told.desk.class("2027-01-07", 10);
    told.desk.class("2027-01-08", 10);
    let down = [FaultKind::Down; 9];
    told.websites.faults.borrow_mut().extend(down);
    told.websites.yes_first.set(1);
    told.runs_at("2027-01-05T14:01:00Z");
    // By now it waits for minutes from one try to the next.
    let mut now: Timestamp = "2027-01-05T14:01:10Z".parse().unwrap();
    for _ in 0..5 {
        now = told.runs_at(&now.to_string());
    }
    assert!(now > "2027-01-05T14:05:00Z".parse().unwrap(), "{now}");
}

#[test]
fn a_server_that_is_gone_is_left_alone_until_someone_resumes_it() {
    let told = Told::of(&[PublicEventKind::ClassChanged]);
    told.desk.class("2027-01-06", 10);
    let down = [FaultKind::Down, FaultKind::Down];
    told.websites.faults.borrow_mut().extend(down);
    assert_eq!(told.sends_at(FIRST), 1);
    let resume = ResumeWebhook {
        webhook_target_id: told.made.webhook_target_id.clone(),
    };
    assert!(told.desk.act(ANA, &resume).is_err());
    assert_eq!(told.sends_at("2027-01-06T14:10:00Z"), 2);
    assert!(told.info().paused);
    assert_eq!(told.sends_at("2027-01-06T20:00:00Z"), 2);
    assert!(told.desk.act(ANA, &resume).is_ok());
    assert_eq!(told.sends_at("2027-01-06T20:01:00Z"), 3);
    assert!(!told.info().paused);
}

#[test]
fn both_secrets_sign_for_a_week() {
    let told = Told::of(&[PublicEventKind::ClassChanged]);
    let replace = ReplaceWebhookSecret {
        webhook_target_id: told.made.webhook_target_id.clone(),
    };
    let new: WebhookSecret = read(told.desk.act(ANA, &replace));
    assert_ne!(new.secret, told.made.secret);
    assert!(told.desk.act(ANA, &replace).is_err());
    assert!(told.info().both_sign_until.is_some());
    let days = [
        (FIRST, "2027-01-20", true),
        ("2027-01-12T14:00:02Z", "2027-01-21", false),
    ];
    for (now, day, old) in days {
        told.desk.class(day, 10);
        told.sends_at(now);
        assert!(told.is_signed_with(&new), "{now}");
        assert_eq!(told.is_signed_with(&told.made), old, "{now}");
    }
}

#[test]
fn a_server_that_asked_hears_when_a_client_was_erased() {
    let told = Told::of(&[PublicEventKind::PersonErased]);
    told.desk.classes.office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000080000000000000000', 'Nia', 'Park', 'active', 0, 0);",
    );
    let erase = ErasePerson {
        person_id: id::<openmind_core::id::Person>(8),
        typed_name: "Nia Park".into(),
    };
    told.desk.act(ANA, &erase).unwrap();
    assert_eq!(told.sends_at(FIRST), 1);
    let heard = told.heard();
    let event = &heard[0];
    assert_eq!(event.kind, PublicEventKind::PersonErased);
    let person = id::<openmind_core::id::Person>(8);
    assert_eq!(event.ids["person_id"], person.as_str());
}

#[test]
fn whoever_missed_something_asks_for_it() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    let after = |seq: i64| {
        let asked = format!("after={seq}");
        read::<PublicEvents>(office.ask::<ListEvents>(ANA, pairs(&asked))).items
    };
    let known = after(0).last().map_or(0, |event| event.seq);
    let class = desk.class("2027-01-06", 10);
    let [event] = &after(known)[..] else {
        panic!("one event");
    };
    assert_eq!(event.ids["session_id"], class.as_str());

    let nothing = AddWebhook {
        kinds: Vec::new(),
        ..AddWebhook::example()
    };
    let odd = AddWebhook {
        address: "https://localhost/hook".into(),
        ..AddWebhook::example()
    };
    for (asked, field) in [(nothing, "kinds"), (odd, "address")] {
        assert_eq!(wrong(desk.act(ANA, &asked))[0].0, field);
    }
}

#[test]
fn an_agent_sees_only_the_host_of_an_address() {
    let told = Told::of(&[PublicEventKind::OrderPaid]);
    let office = &told.desk.classes.office;
    let whole = AddWebhook::example().address;
    assert_eq!(told.info().address, whole.as_typed());
    let Actor::Person { roles, .. } = office.person(ANA) else {
        panic!("Ana is a person");
    };
    let agent = Actor::Agent {
        person: id(ANA),
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::ReadStudio],
    };
    let ask = office.studio.ask(&agent);
    let listed = answer::<ListWebhooks>(&office.studio.store, &ask, pairs(""));
    let seen = read::<Webhooks>(listed).items.remove(0);
    assert_eq!(seen.address, "www.example.com");
}
