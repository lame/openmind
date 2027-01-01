//! Webinars and meetings, with a made-up service that has the rooms.

use std::collections::BTreeMap;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::consents::Consents;
use openmind_contract::online::{
    ChangeLive, ClaimLiveGift, EnterLive, GiftClaim, InviteToMeeting, LeaveWebinar, LiveCopy,
    LiveEntry, LiveEntryState, LiveGift, LiveGiftClaimed, LiveGuestInfo, LiveGuests, LivePlan,
    LivePlanned, LiveStanding, LiveTrouble, LiveWhen, OfficeLive, OfficeLiveEvent, PlanLive,
    ReportLiveTrouble, SayHostIsHere, SignUpForWebinar, SignUpState, SignedUpForWebinar, StopLive,
    Webinars,
};
use openmind_contract::sign_in::Token;
use openmind_contract::variables::{SaveVariable, VariablePlace};
use openmind_core::consent::ConsentState;
use openmind_core::id::LiveEvent;
use openmind_core::online::{ClaimState, LiveKind, LiveRole, Stay};
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::service::FaultKind;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::accounts::block;
use super::booking::{Desk, EVE, FLO};
use super::cards::{Nobody, no_apps, no_cards, no_old_systems};
use super::office::{ANA, BO, wrong};
use super::second_factor::read;
use super::*;
use crate::before::{Services, before};
use crate::consents::GetMyConsents;
use crate::effects::{self, Outside};
use crate::online::guests::ListWebinars;
use crate::online::office::{GetLiveGuests, ListOfficeLive};
use crate::variables::live_values;

/// A live studio with rooms, on the morning of January 5.
struct Studio {
    desk: Desk,
    house: LiveHouse,
    mail: Mailbox,
}

fn copy(title: &str) -> BTreeMap<String, LiveCopy> {
    let copy = LiveCopy {
        title: title.to_owned().into(),
        description: String::new().into(),
        handout: Some("https://studio.example/sleep.pdf".into()),
    };
    BTreeMap::from([("en".to_owned(), copy)])
}

fn at(day: &str, time: &str) -> LiveWhen {
    LiveWhen::At {
        day: day.to_owned().into(),
        time: time.to_owned().into(),
        minutes: 60.into(),
    }
}

/// On Friday, January 8, at half past seven in the evening.
fn webinar() -> LivePlan {
    LivePlan {
        copy: copy("Better sleep"),
        language: "en".into(),
        when: at("2027-01-08", "19:30"),
        seats: Some(2.into()),
        host_id: None,
        elsewhere: None,
        gift: None,
    }
}

fn with_gift() -> LivePlan {
    LivePlan {
        gift: Some(LiveGift {
            product_id: id(1),
            stays_for: 30.into(),
            needs_news: true,
            only_new: true,
        }),
        ..webinar()
    }
}

fn meeting(when: LiveWhen) -> LivePlan {
    LivePlan {
        copy: copy("Team meeting"),
        when,
        seats: None,
        ..webinar()
    }
}

fn as_link(text: &str) -> Token {
    Token(Secret::new(text.to_owned()))
}

impl Studio {
    fn without_account() -> Self {
        let mut desk = Desk::open();
        desk.at("2027-01-05T14:00:00Z");
        Self {
            desk,
            house: LiveHouse::default(),
            mail: Mailbox::default(),
        }
    }

    fn open() -> Self {
        let mut studio = Self::without_account();
        for (name, value) in [
            (
                Variable::CloudflareAccountId,
                "0123456789abcdef0123456789abcdef",
            ),
            (Variable::RealtimeToken, "a-token-for-the-rooms"),
        ] {
            let saved = SaveVariable {
                name,
                place: VariablePlace::Live,
                value: as_link(value),
            };
            assert!(studio.desk.act(ANA, &saved).is_ok());
        }
        let inner = &mut studio.desk.classes.office.studio;
        inner.script(
            "INSERT OR IGNORE INTO contact_points
               (contact_point_id, person_id, kind, value, sign_in, is_primary)
             SELECT 'cnt_' || substr(person_id, 5), person_id, 'email',
               lower(given_name) || '@example.com', 1, 1 FROM people;
             INSERT OR IGNORE INTO authenticators
               (person_id, secret_sealed, last_step, confirmed_at)
             SELECT person_id, 'sealed', 0, 0 FROM role_grants",
        );
        inner.secrets.variables = live_values(&inner.store, &inner.secrets.root).unwrap();
        studio
    }

    /// As the web does it: what the service has to say is asked first.
    fn act_as<C: Command>(&self, actor: &Actor, command: &C) -> Outcome {
        self.act_over(Connection::Unknown, actor, command)
    }

    fn act_over<C: Command>(&self, connection: Connection, actor: &Actor, command: &C) -> Outcome {
        let office = &self.desk.classes.office;
        let services = Services {
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &self.house,
            robots: &MadeUpRobots,
            old_systems: &no_old_systems(),
        };
        let ask = Ask {
            now: office.now,
            connection,
            ..office.studio.ask(actor)
        };
        let text = serde_json::to_string(command).unwrap();
        let store = &office.studio.store;
        let said = before(services, store, &ask, (C::FACTS.path, &text));
        let said = said.now_or_never().unwrap()?;
        let ask = Ask {
            outside: said.as_ref(),
            ..ask
        };
        let key = office.studio.ids.next("press-of-a-button");
        let sent = Sent {
            input: Input::Json(&text),
            idempotency_key: Some(&key),
        };
        execute::<C>(store, &ask, sent)
    }

    fn act<C: Command>(&self, person: u8, command: &C) -> Outcome {
        self.act_as(&self.desk.classes.office.person(person), command)
    }

    /// Someone who has not signed in.
    fn asks<C: Command>(&self, command: &C) -> Outcome {
        self.act_as(&Actor::Visitor, command)
    }

    fn plan(&self, kind: LiveKind, plan: LivePlan) -> Outcome {
        self.act(
            ANA,
            &PlanLive {
                studio_id: id(1),
                kind,
                plan,
            },
        )
    }

    fn has(&mut self, kind: LiveKind, plan: LivePlan) -> Id<LiveEvent> {
        let planned: LivePlanned = read(self.plan(kind, plan));
        self.run();
        planned.live_event_id
    }

    fn change(&self, event: &Id<LiveEvent>, plan: LivePlan) -> Outcome {
        let change = ChangeLive {
            studio_id: id(1),
            live_event_id: event.clone(),
            plan,
            version: self.info(event).version,
        };
        self.act(ANA, &change)
    }

    fn stop(&self, event: &Id<LiveEvent>) -> Outcome {
        let stop = StopLive {
            studio_id: id(1),
            live_event_id: event.clone(),
        };
        self.act(ANA, &stop)
    }

    fn office(&self) -> OfficeLive {
        let input = format!("studio_id={}", id::<openmind_core::id::Studio>(1));
        read(self.look::<ListOfficeLive>(&input))
    }

    fn look<Q: Query>(&self, input: &str) -> Outcome {
        let office = &self.desk.classes.office;
        let actor = office.person(ANA);
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        let sent = Sent {
            input: Input::Pairs(input),
            idempotency_key: None,
        };
        answer::<Q>(&office.studio.store, &ask, sent)
    }

    fn info(&self, event: &Id<LiveEvent>) -> OfficeLiveEvent {
        let mut items = self.office().items.into_iter();
        items.find(|one| one.live_event_id == *event).unwrap()
    }

    fn guests(&self, event: &Id<LiveEvent>) -> Vec<LiveGuestInfo> {
        let studio = id::<openmind_core::id::Studio>(1);
        let input = format!("studio_id={studio}&live_event_id={event}");
        read::<LiveGuests>(self.look::<GetLiveGuests>(&input)).items
    }

    fn sign_up(&self, event: &Id<LiveEvent>, name: &str, news: bool) -> SignUpState {
        read::<SignedUpForWebinar>(self.asks(&form(event, name, news))).state
    }

    fn run(&self) {
        let office = &self.desk.classes.office;
        let outside = Outside {
            store: &office.studio.store,
            clock: &SetClock::at(office.now),
            pause: &SetClock::at(office.now),
            secrets: &office.studio.secrets,
            ids: &office.studio.ids,
            messages: &self.mail,
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &self.house,
            entropy: &CountedBytes::default(),
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        for _ in 0..4 {
            effects::run_due(outside).now_or_never().unwrap().unwrap();
        }
    }

    /// What was sent since the last time, as `to: subject`.
    fn mails(&self) -> Vec<String> {
        self.run();
        let sent = std::mem::take(&mut *self.mail.sent.borrow_mut());
        let mut lines: Vec<_> = sent
            .iter()
            .map(|one| {
                let to = one.to.as_str().split('@').next().unwrap();
                format!("{to}: {}", one.subject)
            })
            .collect();
        lines.sort();
        lines
    }

    fn mails_at(&mut self, now: &str) -> Vec<String> {
        self.desk.at(now);
        self.mails()
    }

    /// The last email to this address, and it is gone then.
    fn letter(&self) -> OutgoingMessage {
        self.run();
        self.mail.sent.borrow_mut().pop().unwrap()
    }

    fn enter(&self, link: &str) -> LiveEntry {
        self.enter_as(link, None)
    }

    fn enter_as(&self, link: &str, name: Option<&str>) -> LiveEntry {
        let enter = EnterLive {
            link: as_link(link),
            name: name.map(str::to_owned),
        };
        read(self.asks(&enter))
    }

    /// Signs up, and answers with the link that came by email.
    fn guest(&self, event: &Id<LiveEvent>, name: &str, news: bool) -> String {
        assert_eq!(self.sign_up(event, name, news), SignUpState::In);
        link_in(&self.letter().text)
    }

    fn host(&self, event: &Id<LiveEvent>) -> String {
        after_the_sign(&self.info(event).links.unwrap().host)
    }

    fn claims(&self, link: &str, news: bool) -> Outcome {
        let claim = ClaimLiveGift {
            link: as_link(link),
            news_words: news.then(|| "Yes, send me news.".into()),
        };
        self.asks(&claim)
    }

    /// This guest was in the room for so many minutes, from its start.
    fn stayed(&self, event: &Id<LiveEvent>, name: &str, minutes: i64) {
        let guests = self.guests(event);
        let guest = guests.iter().find(|one| one.name == name).unwrap();
        let from = self.info(event).starts_at;
        let until = Some(after(from, SignedDuration::from_mins(minutes)));
        self.house
            .was_there(guest.live_guest_id.as_str(), Stay { from, until });
    }

    fn claim_of(&self, event: &Id<LiveEvent>, name: &str) -> Option<ClaimState> {
        let guests = self.guests(event);
        guests.iter().find(|one| one.name == name).unwrap().claim
    }
}

fn form(event: &Id<LiveEvent>, name: &str, news: bool) -> SignUpForWebinar {
    SignUpForWebinar {
        live_event_id: event.clone(),
        given_name: name.to_owned().into(),
        family_name: String::new().into(),
        email: format!("{}@guests.example", name.to_lowercase()).into(),
        language: "en".into(),
        news_words: news.then(|| "Yes, send me news.".into()),
    }
}

/// What stands after the `#` of the first link in an email.
fn link_in(text: &str) -> String {
    let rest = text.split_once("/live#").unwrap().1;
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    rest[..end].to_owned()
}

/// The part of a link for staff that the page sends. The rest leads to the page.
fn after_the_sign(link: &Token) -> String {
    let (page, token) = link.0.reveal().split_once('#').unwrap();
    assert!(
        page.starts_with("https://") && page.ends_with("/live"),
        "{page}"
    );
    token.to_owned()
}

fn started(entry: &LiveEntry) -> (LiveEntryState, Option<LiveRole>) {
    (entry.state, entry.role)
}

#[test]
fn a_new_webinar_has_a_room_and_can_be_seen_by_everyone() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    assert!(studio.info(&event).has_room);
    let room = studio.house.0.rooms.borrow()[0].clone();
    assert_eq!(room.title, "Better sleep");
    assert_eq!(room.language.as_str(), "en");
    let shown: Webinars = read(studio.look::<ListWebinars>(""));
    assert_eq!(shown.items.len(), 1);
    // Only guests get it.
    assert_eq!(shown.items[0].copy["en"].handout, None);
}

#[test]
fn a_guest_who_signs_up_gets_a_link_and_a_file_for_the_calendar() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    assert_eq!(studio.sign_up(&event, "Mia", false), SignUpState::In);
    let letter = studio.letter();
    assert_eq!(letter.subject, "Your link: Better sleep");
    let when = "Friday, January 8 at 7:30 PM (New York time)";
    assert!(letter.text.contains(when), "{}", letter.text);
    let file = letter.calendar.unwrap();
    assert!(file.contains("DTSTART:20270109T003000Z"), "{file}");
    let entry = studio.enter(&link_in(&letter.text));
    let guest = Some(LiveRole::Guest);
    assert_eq!(started(&entry), (LiveEntryState::Early, guest));
    assert_eq!(entry.pass, None);
}

#[test]
fn a_guest_comes_in_with_the_link_from_the_email() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    studio.desk.at("2027-01-09T00:21:00Z");
    let entry = studio.enter(&link);
    assert_eq!(entry.state, LiveEntryState::Open);
    assert_eq!(entry.name.as_deref(), Some("Mia"));
    assert!(entry.pass.is_some());
    let (room, who) = studio.house.0.admitted.borrow().last().unwrap().clone();
    assert_eq!((room.as_str(), who.role), ("room1", LiveRole::Guest));
    assert!(studio.guests(&event)[0].opened);
}

#[test]
fn after_the_end_the_room_is_closed_and_the_link_says_so() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    studio.desk.at("2027-01-09T02:00:30Z");
    studio.run();
    assert_eq!(*studio.house.0.closed.borrow(), ["room1"]);
    assert_eq!(studio.enter(&link).state, LiveEntryState::Over);
    studio.desk.at("2027-02-09T00:00:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Gone);
}

#[test]
fn links_are_ours_or_open_nothing() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    assert_eq!(studio.enter("anything").state, LiveEntryState::Unknown);
    let other = link.replace(".guest.", ".host.");
    assert_eq!(studio.enter(&other).state, LiveEntryState::Unknown);
    let here = SayHostIsHere {
        link: as_link(&link),
    };
    assert_eq!(code(studio.asks(&here)), Some(ProblemCode::NotFound));
    // A guest that was forgotten had a link that was good.
    let studio_ = &studio.desk.classes.office.studio;
    studio_.script("DELETE FROM live_guests");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Gone);
}

#[test]
fn guests_come_in_early_once_the_host_is_there() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let host = studio.host(&event);
    let entry = studio.enter(&host);
    assert_eq!(
        started(&entry),
        (LiveEntryState::Open, Some(LiveRole::Host))
    );
    assert_eq!(studio.enter(&link).state, LiveEntryState::Early);
    let here = SayHostIsHere {
        link: as_link(&host),
    };
    assert!(studio.asks(&here).is_ok());
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
    assert_eq!(studio.info(&event).standing, LiveStanding::Open);
    // They left again, so the next one waits.
    studio.desk.at("2027-01-05T14:05:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Early);
}

#[test]
fn whoever_is_kept_out_runs_no_room_and_gets_no_new_link() {
    let mut studio = Studio::open();
    let plan = LivePlan {
        host_id: Some(id(BO)),
        ..webinar()
    };
    let coming_up = "2027-01-08T23:15:00Z";
    studio.has(LiveKind::Webinar, plan.clone());
    studio.desk.at(coming_up);
    studio.run();
    let sent = studio.mail.sent.borrow().clone();
    let mut to_bo = sent
        .iter()
        .filter(|mail| mail.to.as_str() == "bo@example.com");
    let host = link_in(&to_bo.next().unwrap().text);
    assert_eq!(studio.enter(&host).role, Some(LiveRole::Host));
    studio.act(ANA, &block(id(BO))).unwrap();
    assert_eq!(studio.enter(&host).state, LiveEntryState::Unknown);
    let refused = studio.plan(LiveKind::Webinar, plan.clone());
    assert_eq!(
        wrong(refused),
        [("plan.host_id".to_owned(), FieldCode::WrongForm)]
    );

    let mut studio = Studio::open();
    studio.has(LiveKind::Webinar, plan);
    studio.act(ANA, &block(id(BO))).unwrap();
    assert_eq!(studio.mails_at(coming_up), ["ana: Coming up: Better sleep"]);
}

#[test]
fn the_links_of_staff_end_with_their_role() {
    let mut studio = Studio::open();
    let plan = LivePlan {
        host_id: Some(id(ANA)),
        ..webinar()
    };
    let event = studio.has(LiveKind::Webinar, plan);
    let links = studio.info(&event).links.unwrap();
    let helper = after_the_sign(&links.helper.unwrap());
    let entry = studio.enter(&helper);
    assert_eq!(entry.role, Some(LiveRole::Helper));
    assert_eq!(
        entry.name.as_deref(),
        Some(entry.event.unwrap().company.as_str())
    );
    let host = after_the_sign(&links.host);
    let inner = &studio.desk.classes.office.studio;
    inner.script("DELETE FROM role_grants");
    for link in [host, helper] {
        assert_eq!(studio.enter(&link).state, LiveEntryState::Unknown);
    }
}

#[test]
fn signing_up_again_sends_the_link_again_and_tells_nothing() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    assert_eq!(studio.sign_up(&event, "Mia", false), SignUpState::In);
    assert_eq!(studio.mails(), Vec::<String>::new());
    studio.desk.at("2027-01-05T14:11:00Z");
    assert_eq!(studio.guest(&event, "Mia", false), link);
    assert_eq!(studio.guests(&event).len(), 1);

    // Two seats, and she has one.
    studio.guest(&event, "Noa", false);
    assert_eq!(studio.sign_up(&event, "Oda", false), SignUpState::Full);
    // The answer is that of someone who is not in, and the link goes to her again.
    studio.desk.at("2027-01-05T14:22:00Z");
    assert_eq!(studio.sign_up(&event, "Noa", false), SignUpState::Full);
    assert_eq!(studio.mails(), ["noa: Your link: Better sleep"]);
    assert_eq!(
        wrong(studio.asks(&SignUpForWebinar {
            email: "nobody".into(),
            ..form(&event, "", false)
        }))
        .len(),
        2
    );
}

#[test]
fn someone_who_can_not_come_frees_the_seat_and_hears_no_more() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let says = |studio: &Studio, link: &str, cannot_come| {
        studio.asks(&LeaveWebinar {
            link: as_link(link),
            cannot_come,
        })
    };
    assert!(says(&studio, &link, true).is_ok());
    assert!(studio.enter(&link).cannot_come);
    studio.guest(&event, "Noa", false);
    studio.guest(&event, "Oda", false);
    assert_eq!(
        code(says(&studio, &link, false)),
        Some(ProblemCode::SessionFull)
    );
    assert_eq!(
        studio.mails_at("2027-01-08T00:31:00Z"),
        ["noa: Tomorrow: Better sleep", "oda: Tomorrow: Better sleep"]
    );
    let totals = studio.info(&event).totals.unwrap();
    assert_eq!((totals.signed_up, totals.cannot_come), (3, 1));
}

#[test]
fn a_guest_is_reminded_and_thanked_once_each() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    studio.guest(&event, "Mia", false);
    studio.guest(&event, "Noa", false);
    let ana = |subject: &str| format!("ana: {subject} Better sleep");
    assert_eq!(
        studio.mails_at("2027-01-08T00:29:00Z"),
        Vec::<String>::new()
    );
    assert_eq!(studio.mails_at("2027-01-08T00:30:00Z").len(), 2);
    assert_eq!(
        studio.mails_at("2027-01-08T23:15:00Z"),
        [
            ana("Coming up:"),
            "mia: Starting soon: Better sleep".to_owned(),
            "noa: Starting soon: Better sleep".to_owned()
        ]
    );
    studio.stayed(&event, "Mia", 40);
    // The room closes half an hour after the end, and the record is read a little later.
    assert_eq!(
        studio.mails_at("2027-01-09T02:00:00Z"),
        Vec::<String>::new()
    );
    assert_eq!(
        studio.mails_at("2027-01-09T02:05:00Z"),
        [ana("How it went:")]
    );
    let totals = studio.info(&event).totals.unwrap();
    assert_eq!((totals.came, totals.half_stayed), (Some(1), Some(40)));
    assert_eq!(
        studio.mails_at("2027-01-09T13:59:00Z"),
        Vec::<String>::new()
    );
    assert_eq!(
        studio.mails_at("2027-01-09T14:00:00Z"),
        ["mia: Thank you for coming", "noa: We missed you"]
    );
    assert_eq!(
        studio.mails_at("2027-01-12T14:00:00Z"),
        Vec::<String>::new()
    );
}

#[test]
fn another_time_is_told_and_reminded_of() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let later = LivePlan {
        when: at("2027-01-11", "18:00"),
        ..webinar()
    };
    assert!(studio.change(&event, later).is_ok());
    let letter = studio.letter();
    assert_eq!(letter.subject, "New time: Better sleep");
    assert_eq!(link_in(&letter.text), link);
    assert!(letter.calendar.unwrap().contains("SEQUENCE:2"));
    // Nothing of the old time is left.
    assert_eq!(
        studio.mails_at("2027-01-09T14:00:00Z"),
        Vec::<String>::new()
    );
    assert_eq!(studio.enter(&link).state, LiveEntryState::Early);
    assert_eq!(
        studio.mails_at("2027-01-10T23:00:00Z"),
        ["mia: Tomorrow: Better sleep"]
    );
    // One change of words sends nothing.
    let words = LivePlan {
        copy: copy("Sleep well"),
        when: at("2027-01-11", "18:00"),
        ..webinar()
    };
    assert!(studio.change(&event, words).is_ok());
    assert_eq!(studio.mails(), Vec::<String>::new());
}

#[test]
fn another_language_needs_another_room() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let spanish = LivePlan {
        language: "es".into(),
        ..webinar()
    };
    assert!(studio.change(&event, spanish).is_ok());
    assert!(!studio.info(&event).has_room);
    let link = studio.guest(&event, "Mia", false);
    assert!(studio.info(&event).has_room);
    let languages: Vec<_> = studio.house.0.rooms.borrow().iter().cloned().collect();
    assert_eq!(languages[1].language.as_str(), "es");
    // The other one is not left open.
    assert_eq!(*studio.house.0.closed.borrow(), ["room1"]);
    studio.desk.at("2027-01-09T00:25:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
    assert_eq!(studio.house.0.admitted.borrow()[0].0, "room2");
    // Nobody in the room is left behind in it.
    assert_eq!(
        code(studio.change(&event, webinar())),
        Some(ProblemCode::WrongMoment)
    );
}

#[test]
fn calling_it_off_tells_every_guest() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    assert!(studio.stop(&event).is_ok());
    assert_eq!(studio.mails(), ["mia: Cancelled: Better sleep"]);
    assert_eq!(studio.info(&event).standing, LiveStanding::CalledOff);
    assert_eq!(studio.enter(&link).state, LiveEntryState::CalledOff);
    assert_eq!(studio.sign_up(&event, "Noa", false), SignUpState::Over);
    assert_eq!(code(studio.stop(&event)), Some(ProblemCode::WrongMoment));
    assert_eq!(
        studio.mails_at("2027-01-09T15:00:00Z"),
        Vec::<String>::new()
    );
    assert_eq!(studio.info(&event).standing, LiveStanding::CalledOff);
}

#[test]
fn ending_it_for_everyone_closes_the_room_at_once() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    studio.desk.at("2027-01-09T01:00:00Z");
    studio.stayed(&event, "Mia", 20);
    assert!(studio.stop(&event).is_ok());
    studio.run();
    assert_eq!(*studio.house.0.closed.borrow(), ["room1"]);
    assert_eq!(studio.enter(&link).state, LiveEntryState::Over);
    assert_eq!(
        studio.mails_at("2027-01-09T01:05:00Z"),
        ["ana: How it went: Better sleep"]
    );
}

fn at_a_webinar_with_a_gift() -> (Studio, Id<LiveEvent>, String) {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, with_gift());
    let link = studio.guest(&event, "Mia", false);
    (studio, event, link)
}

#[test]
fn nobody_asks_for_the_gift_before_they_can_have_stayed_long_enough() {
    let (mut studio, _, link) = at_a_webinar_with_a_gift();
    studio.desk.at("2027-01-09T00:55:00Z");
    assert_eq!(
        code(studio.claims(&link, true)),
        Some(ProblemCode::WrongMoment)
    );
    studio.desk.at("2027-01-09T01:05:00Z");
    let entry = studio.enter(&link);
    let gift = entry.gift.unwrap();
    assert_eq!(gift.name["en"], "Ten classes");
    assert!(gift.needs_news);
    assert_eq!(gift.claim, GiftClaim::NotAsked);
}

#[test]
fn a_new_client_who_stays_gets_the_pass_while_it_goes_on() {
    let (mut studio, event, link) = at_a_webinar_with_a_gift();
    studio.desk.at("2027-01-09T01:05:00Z");
    let answer: LiveGiftClaimed = read(studio.claims(&link, false));
    assert!(answer.needs_news);
    studio.stayed(&event, "Mia", 33);
    let answer: LiveGiftClaimed = read(studio.claims(&link, true));
    assert!(!answer.needs_news);
    assert_eq!(studio.mails(), ["mia: It is yours: Ten classes"]);
    assert_eq!(studio.claim_of(&event, "Mia"), Some(ClaimState::Given));
    let inner = &studio.desk.classes.office.studio;
    let passes = "SELECT COUNT(*) AS n FROM entitlements JOIN live_guests USING (person_id)";
    assert_eq!(inner.count(passes), 1);
    let agreed = "SELECT COUNT(*) AS n FROM consents JOIN live_guests USING (person_id)
        WHERE state = 'granted'";
    assert_eq!(inner.count(agreed), 1);
    // Asking twice gives nothing twice.
    assert!(studio.claims(&link, true).is_ok());
    assert_eq!(studio.mails(), Vec::<String>::new());
    assert_eq!(studio.desk.classes.office.studio.count(passes), 1);
}

#[test]
fn a_no_waits_for_the_end_and_is_the_same_for_every_reason() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, with_gift());
    let short = studio.guest(&event, "Mia", true);
    // Eve has bought something before.
    studio.desk.give_pass(EVE, 3);
    let inner = &studio.desk.classes.office.studio;
    inner.script("UPDATE entitlements SET source = 'order'");
    let known = "SELECT COUNT(*) AS n FROM entitlements WHERE source = 'order'";
    assert_eq!(inner.count(known), 1);
    let as_eve = SignUpForWebinar {
        email: "eve@example.com".into(),
        ..form(&event, "Eve", true)
    };
    assert!(studio.asks(&as_eve).is_ok());
    let client = link_in(&studio.letter().text);
    studio.desk.at("2027-01-09T01:10:00Z");
    studio.stayed(&event, "Mia", 5);
    studio.stayed(&event, "Eve", 40);
    for link in [&short, &client] {
        assert!(studio.claims(link, false).is_ok());
    }
    let mail = studio.mails();
    assert!(!mail.iter().any(|one| one.starts_with("mia")), "{mail:?}");
    let to_eve: Vec<_> = mail.iter().filter(|one| one.starts_with("eve")).collect();
    assert_eq!(to_eve, ["eve: About Ten classes"]);
    let mail = studio.mails_at("2027-01-09T02:05:00Z");
    assert!(mail.contains(&"mia: About Ten classes".to_owned()));
    assert_eq!(studio.claim_of(&event, "Mia"), Some(ClaimState::TooShort));
    assert_eq!(studio.claim_of(&event, "Eve"), Some(ClaimState::NotNew));
}

#[test]
fn a_yes_to_news_counts_only_once_the_link_was_opened() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let people = "SELECT COUNT(*) AS n FROM people";
    let before = studio.desk.classes.office.studio.count(people);
    let as_flo = SignUpForWebinar {
        email: "flo@example.com".into(),
        ..form(&event, "Someone", true)
    };
    assert!(studio.asks(&as_flo).is_ok());
    let letter = studio.letter();
    assert!(
        letter
            .text
            .contains("the box for our news by email was ticked")
    );
    let agreed = |studio: &Studio| -> ConsentState {
        let mine = studio.desk.classes.office.look::<GetMyConsents>(FLO);
        read::<Consents>(mine).marketing_email
    };
    assert_eq!(agreed(&studio), ConsentState::Unknown);
    studio.enter(&link_in(&letter.text));
    assert_eq!(agreed(&studio), ConsentState::Granted);
    // She has a record already, and keeps her name.
    assert_eq!(studio.desk.classes.office.studio.count(people), before);
}

#[test]
fn a_meeting_is_open_at_once_for_whoever_has_the_link() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Meeting, meeting(LiveWhen::Now {}));
    let host = studio.host(&event);
    let entry = studio.enter(&host);
    assert_eq!(entry.state, LiveEntryState::Open);
    let invite = entry.invite_link.unwrap().0.reveal().to_owned();
    assert_eq!(studio.enter(&invite).state, LiveEntryState::NeedsName);
    let company = entry.event.unwrap().company;
    for name in [company.as_str(), "The host", "a\u{7}"] {
        let entry = studio.enter_as(&invite, Some(name));
        assert!(entry.name_refused, "{name}");
        assert_eq!(entry.state, LiveEntryState::NeedsName);
    }
}

#[test]
fn two_people_with_the_link_of_a_meeting_are_two_in_the_room() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Meeting, meeting(LiveWhen::Now {}));
    let invite = studio.info(&event).links.unwrap().invite.unwrap();
    let invite = after_the_sign(&invite);
    let entry = studio.enter_as(&invite, Some("Gus"));
    assert_eq!(
        (entry.state, entry.name.as_deref()),
        (LiveEntryState::Open, Some("Gus"))
    );
    studio.enter_as(&invite, Some("Gus"));
    let ids: Vec<_> = {
        let admitted = studio.house.0.admitted.borrow();
        admitted.iter().map(|(_, who)| who.id.clone()).collect()
    };
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    // Its host is no guest, and gets no reminder of what is open.
    assert_eq!(studio.mails(), Vec::<String>::new());
    studio.desk.at("2027-01-05T17:31:00Z");
    studio.run();
    assert_eq!(studio.enter(&invite).state, LiveEntryState::Over);
    assert_eq!(studio.house.0.closed.borrow().len(), 1);
}

#[test]
fn one_link_lets_in_only_so_many_in_an_hour() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Meeting, meeting(LiveWhen::Now {}));
    let invite = studio.info(&event).links.unwrap().invite.unwrap();
    let invite = after_the_sign(&invite);
    studio.enter_as(&invite, Some("Gus"));
    let inner = &studio.desk.classes.office.studio;
    inner.script("UPDATE live_events SET hour_entries = 100");
    let again = EnterLive {
        link: as_link(&invite),
        name: Some("Hal".to_owned()),
    };
    assert_eq!(
        code(studio.asks(&again)),
        Some(ProblemCode::TooManyRequests)
    );
    studio.desk.at("2027-01-05T15:01:00Z");
    assert_eq!(
        studio.enter_as(&invite, Some("Hal")).state,
        LiveEntryState::Open
    );
}

#[test]
fn an_old_browser_lets_a_guest_in_by_their_link_and_nobody_who_runs_it() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Meeting, meeting(LiveWhen::Now {}));
    let links = studio.info(&event).links.unwrap();
    let enter = |link: &Token| {
        let enter = EnterLive {
            link: as_link(&after_the_sign(link)),
            name: Some("Gus".to_owned()),
        };
        studio.act_over(Connection::Older, &Actor::Visitor, &enter)
    };
    assert_eq!(code(enter(&links.host)), Some(ProblemCode::OldConnection));
    let guest: LiveEntry = read(enter(&links.invite.unwrap()));
    assert_eq!(guest.state, LiveEntryState::Open);
}

#[test]
fn the_host_invites_someone_whose_address_is_not_kept() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Meeting, meeting(at("2027-01-06", "10:00")));
    let host = studio.host(&event);
    let invites = |studio: &Studio, link: &str| {
        studio.asks(&InviteToMeeting {
            link: as_link(link),
            email: "hal@guests.example".into(),
        })
    };
    assert!(invites(&studio, &host).is_ok());
    let kept = "SELECT COUNT(*) AS n FROM effects WHERE effect_json LIKE '%hal@%'";
    assert_eq!(studio.desk.classes.office.studio.count(kept), 0);
    let letter = studio.letter();
    assert_eq!(letter.to.as_str(), "hal@guests.example");
    assert_eq!(letter.subject, "Team meeting");
    let link = link_in(&letter.text);
    assert_eq!(studio.enter(&link).state, LiveEntryState::Early);
    assert_eq!(code(invites(&studio, &link)), Some(ProblemCode::NotFound));
    let inner = &studio.desk.classes.office.studio;
    inner.script("UPDATE live_events SET invites = 50");
    assert_eq!(
        code(invites(&studio, &host)),
        Some(ProblemCode::TooManyRequests)
    );
}

#[test]
fn trouble_is_counted_and_a_silent_service_asks_to_try_again() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    studio.desk.at("2027-01-09T00:30:00Z");
    studio.house.0.fault.set(Some(FaultKind::Down));
    let entry = studio.enter(&link);
    assert_eq!((entry.state, entry.pass), (LiveEntryState::TryAgain, None));
    let says = |what| ReportLiveTrouble {
        link: as_link(&link),
        what,
    };
    for what in [LiveTrouble::Join, LiveTrouble::Join, LiveTrouble::Service] {
        assert!(studio.asks(&says(what)).is_ok());
    }
    let troubles = studio.info(&event).troubles;
    let expected = [(LiveTrouble::Join, 2), (LiveTrouble::Service, 1)];
    assert_eq!(troubles, BTreeMap::from(expected));
}

#[test]
fn another_place_takes_over_when_the_room_can_not_be_used() {
    let mut studio = Studio::without_account();
    assert_eq!(
        code(studio.plan(LiveKind::Webinar, webinar())),
        Some(ProblemCode::NotSetUpHere)
    );
    let elsewhere = "https://meet.example/room";
    let plan = LivePlan {
        elsewhere: Some(elsewhere.to_owned().into()),
        ..webinar()
    };
    let event = studio.has(LiveKind::Webinar, plan);
    let link = studio.guest(&event, "Mia", false);
    assert_eq!(studio.enter(&link).elsewhere, None);
    studio.desk.at("2027-01-09T00:30:00Z");
    studio.mails();
    let entry = studio.enter(&link);
    assert_eq!(entry.state, LiveEntryState::Elsewhere);
    assert_eq!(entry.elsewhere.as_deref(), Some(elsewhere));
    studio.mails_at("2027-01-09T02:05:00Z");
    let totals = studio.info(&event).totals.unwrap();
    assert_eq!(totals.came, None);
    assert_eq!(
        studio.mails_at("2027-01-09T14:00:00Z"),
        ["mia: Thank you for coming"]
    );
}

#[test]
fn guests_are_forgotten_and_the_numbers_stay() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    studio.guest(&event, "Mia", true);
    studio.stayed(&event, "Mia", 40);
    studio.mails_at("2027-01-09T02:05:00Z");
    studio.house.0.to_forget.set(2);
    studio.desk.at("2027-04-08T23:00:00Z");
    studio.run();
    assert_eq!(studio.guests(&event).len(), 1);
    studio.desk.at("2027-04-09T01:31:00Z");
    studio.run();
    assert_eq!(studio.guests(&event).len(), 0);
    let totals = studio.info(&event).totals.unwrap();
    assert_eq!((totals.signed_up, totals.came), (1, Some(1)));
    assert_eq!(studio.house.0.to_forget.get(), 1);
    for minute in ["32", "33", "34"] {
        studio.desk.at(&format!("2027-04-09T01:{minute}:30Z"));
        studio.run();
    }
    assert_eq!(studio.house.0.to_forget.get(), 0);
}

#[test]
fn only_what_makes_sense_can_be_planned() {
    let studio = Studio::open();
    let fields = |kind, plan| -> Vec<String> {
        let wrong = wrong(studio.plan(kind, plan)).into_iter();
        wrong.map(|(field, _)| field).collect()
    };
    let webinar_with = |change: &dyn Fn(&mut LivePlan)| {
        let mut plan = webinar();
        change(&mut plan);
        fields(LiveKind::Webinar, plan)
    };
    assert_eq!(webinar_with(&|plan| plan.seats = None), ["plan.seats"]);
    assert_eq!(
        webinar_with(&|plan| plan.seats = Some(501.into())),
        ["plan.seats"]
    );
    assert_eq!(
        webinar_with(&|plan| plan.when = LiveWhen::Now {}),
        ["plan.when"]
    );
    let yesterday = |plan: &mut LivePlan| plan.when = at("2027-01-04", "19:30");
    assert_eq!(webinar_with(&yesterday), ["plan.when.day"]);
    assert_eq!(
        webinar_with(&|plan| plan.host_id = Some(id(EVE))),
        ["plan.host_id"]
    );
    let unsafe_one = |plan: &mut LivePlan| plan.elsewhere = Some("http://a.example".into());
    assert_eq!(webinar_with(&unsafe_one), ["plan.elsewhere"]);
    let long = |plan: &mut LivePlan| {
        let mut gift = with_gift().gift.unwrap();
        gift.stays_for = 61.into();
        gift.product_id = id(9);
        plan.gift = Some(gift);
    };
    assert_eq!(
        webinar_with(&long),
        ["plan.gift.stays_for", "plan.gift.product_id"]
    );
    assert_eq!(fields(LiveKind::Meeting, webinar()), ["plan.seats"]);
}

#[test]
fn only_who_makes_the_schedule_plans_webinars() {
    let studio = Studio::open();
    let plan = PlanLive {
        studio_id: id(1),
        kind: LiveKind::Webinar,
        plan: webinar(),
    };
    for person in [BO, EVE] {
        assert_eq!(
            code(studio.act(person, &plan)),
            Some(ProblemCode::NotAllowed)
        );
    }
}

#[test]
fn a_host_who_tried_the_room_out_can_still_move_it_and_call_it_off() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let here = SayHostIsHere {
        link: as_link(&studio.host(&event)),
    };
    assert!(studio.asks(&here).is_ok());
    let later = LivePlan {
        when: at("2027-01-11", "18:00"),
        ..webinar()
    };
    // Not while they are in it.
    assert_eq!(
        code(studio.change(&event, later.clone())),
        Some(ProblemCode::WrongMoment)
    );
    studio.desk.at("2027-01-05T14:05:00Z");
    assert!(studio.change(&event, later).is_ok());
    assert_eq!(studio.mails(), ["mia: New time: Better sleep"]);
    // They look in again, and call it off at once.
    assert!(studio.asks(&here).is_ok());
    assert!(studio.stop(&event).is_ok());
    assert_eq!(studio.mails(), ["mia: Cancelled: Better sleep"]);
    assert_eq!(studio.enter(&link).state, LiveEntryState::CalledOff);
    assert_eq!(studio.info(&event).standing, LiveStanding::CalledOff);
}

/// Both asked for the pass, and Mia was let in.
fn over_with_a_guest() -> (Studio, Id<LiveEvent>) {
    let (mut studio, event, link) = at_a_webinar_with_a_gift();
    studio.desk.at("2027-01-09T01:05:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
    assert!(studio.claims(&link, true).is_ok());
    studio.mails();
    (studio, event)
}

#[test]
fn an_empty_record_is_read_again_before_anyone_hears_no() {
    let (mut studio, event) = over_with_a_guest();
    assert_eq!(studio.mails_at("2027-01-09T02:05:00Z"), [""; 0]);
    assert_eq!(studio.claim_of(&event, "Mia"), Some(ClaimState::Asked));
    studio.stayed(&event, "Mia", 40);
    let mail = studio.mails_at("2027-01-09T02:16:00Z");
    assert_eq!(
        mail,
        [
            "ana: How it went: Better sleep",
            "mia: It is yours: Ten classes"
        ]
    );
}

#[test]
fn where_the_record_never_comes_staff_decide() {
    let faults = [
        None,
        Some(FaultKind::ChangedFormat),
        Some(FaultKind::SignIn),
    ];
    for fault in faults {
        let (mut studio, event, late) = at_a_webinar_with_a_gift();
        let link = studio.guest(&event, "Noa", true);
        studio.desk.at("2027-01-09T01:05:00Z");
        studio.enter(&late);
        studio.enter(&link);
        // While it goes on, the record says that she was there for five minutes.
        studio.stayed(&event, "Noa", 5);
        assert!(studio.claims(&link, true).is_ok());
        studio.run();
        studio.desk.at("2027-01-09T02:00:00Z");
        studio.mails();
        studio.house.0.stays.borrow_mut().clear();
        studio.house.0.fault.set(fault);
        let mut mail = Vec::new();
        for minute in 5..75 {
            let hour = 2 + minute / 60;
            studio
                .desk
                .at(&format!("2027-01-09T{hour:02}:{:02}:30Z", minute % 60));
            studio.run();
            mail.append(&mut *studio.mail.sent.borrow_mut());
        }
        assert_eq!(mail.len(), 1, "{fault:?}");
        assert!(
            mail[0]
                .text
                .contains("no record of how long they stayed: 1")
        );
        assert_eq!(studio.claim_of(&event, "Noa"), Some(ClaimState::Asked));
        // She was let in, so nobody says that she was missed.
        assert_eq!(
            studio.mails_at("2027-01-09T14:00:00Z"),
            ["mia: Thank you for coming", "noa: Thank you for coming"]
        );
        // Whoever asks later is not forgotten either.
        studio.desk.at("2027-01-20T14:00:00Z");
        assert!(studio.claims(&late, true).is_ok());
        let letter = studio.letter();
        assert!(letter.text.contains("no record of how long they stayed: 2"));
    }
}

#[test]
fn a_room_that_could_not_be_made_is_tried_again() {
    let mut studio = Studio::open();
    studio.house.0.fault.set(Some(FaultKind::SignIn));
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    assert!(!studio.info(&event).has_room);
    studio.desk.at("2027-01-08T23:15:00Z");
    studio.run();
    let sent = std::mem::take(&mut *studio.mail.sent.borrow_mut());
    let to_ana = sent.iter().find(|one| one.subject.starts_with("Coming up"));
    assert!(
        to_ana
            .unwrap()
            .text
            .contains("The room could not be made yet")
    );
    // Whoever stands at the door has it tried once more.
    studio.desk.at("2027-01-09T00:26:00Z");
    studio.run();
    studio.house.0.fault.set(None);
    assert_eq!(studio.enter(&link).state, LiveEntryState::TryAgain);
    studio.run();
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
}

#[test]
fn nobody_is_missed_who_was_in_a_room_elsewhere() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let elsewhere = LivePlan {
        elsewhere: Some("https://rooms.example/1".into()),
        ..webinar()
    };
    assert!(studio.change(&event, elsewhere).is_ok());
    studio.desk.at("2027-01-09T00:31:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Elsewhere);
    studio.mails_at("2027-01-09T02:05:00Z");
    assert_eq!(
        studio.mails_at("2027-01-09T14:00:00Z"),
        ["mia: Thank you for coming"]
    );
}

#[test]
fn a_name_is_a_name_and_not_that_of_the_studio() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    for name in [
        "Harbour. Your card failed, pay at https://evil.example/pay now",
        "Pay at evil.example",
        "Harbour Yoga",
        "The studio",
    ] {
        let typed = SignUpForWebinar {
            email: "mia@example.com".into(),
            ..form(&event, name, false)
        };
        let fields = wrong(studio.asks(&typed));
        assert_eq!(fields.len(), 1, "{name}");
        assert_eq!(fields[0].0, "given_name", "{name}");
    }
    assert_eq!(studio.mails(), [""; 0]);
}

#[test]
fn the_link_goes_to_one_address_only_so_often() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let mut sent = 0;
    for hour in 14..23 {
        studio.desk.at(&format!("2027-01-05T{hour}:00:00Z"));
        assert_eq!(studio.sign_up(&event, "Mia", false), SignUpState::In);
        sent += studio.mails().len();
    }
    assert_eq!(sent, 5);
    // A box that is ticked now is not in any email, so it counts for nothing.
    studio.sign_up(&event, "Mia", true);
    assert!(!studio.guests(&event)[0].said_yes_to_news);
}

#[test]
fn whoever_comes_after_all_has_their_seat_again() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let leave = LeaveWebinar {
        link: as_link(&link),
        cannot_come: true,
    };
    assert!(studio.asks(&leave).is_ok());
    studio.desk.at("2027-01-09T00:31:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
    assert!(!studio.guests(&event)[0].cannot_come);
}

#[test]
fn another_address_of_the_same_mailbox_gets_no_second_pass() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, with_gift());
    studio.desk.at("2027-01-05T14:01:00Z");
    let mut links = Vec::new();
    for (name, email) in [("Mia", "mia@example.com"), ("Noa", "mia+2@example.com")] {
        let typed = SignUpForWebinar {
            email: email.to_owned().into(),
            ..form(&event, name, true)
        };
        assert!(studio.asks(&typed).is_ok());
        links.push(link_in(&studio.letter().text));
    }
    studio.desk.at("2027-01-09T01:10:00Z");
    for (name, link) in ["Mia", "Noa"].iter().zip(&links) {
        studio.stayed(&event, name, 40);
        assert!(studio.claims(link, false).is_ok());
        studio.run();
    }
    assert_eq!(studio.claim_of(&event, "Mia"), Some(ClaimState::Given));
    assert_eq!(studio.claim_of(&event, "Noa"), Some(ClaimState::HadOne));
}

#[test]
fn one_that_ran_early_and_ended_is_off_only_for_those_still_to_come() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    studio.guest(&event, "Noa", false);
    studio.desk.at("2027-01-09T00:22:00Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
    studio.mails();
    assert!(studio.stop(&event).is_ok());
    assert_eq!(studio.mails(), ["noa: Cancelled: Better sleep"]);
    assert_eq!(studio.enter(&link).state, LiveEntryState::Over);
    studio.mails_at("2027-01-09T02:05:00Z");
    let next = studio.mails_at("2027-01-09T14:00:00Z");
    assert!(!next.iter().any(|one| one.starts_with("noa")), "{next:?}");
}

#[test]
fn a_room_is_tried_at_the_door_while_an_earlier_try_still_waits() {
    let mut studio = Studio::open();
    studio.house.0.fault.set(Some(FaultKind::Down));
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    for minute in 0..21 {
        studio.desk.at(&format!("2027-01-09T00:{minute:02}:00Z"));
        studio.run();
    }
    studio.house.0.fault.set(None);
    studio.desk.at("2027-01-09T00:20:05Z");
    assert_eq!(studio.enter(&link).state, LiveEntryState::TryAgain);
    studio.run();
    assert_eq!(studio.enter(&link).state, LiveEntryState::Open);
}

#[test]
fn a_room_that_only_a_person_can_close_is_closed_once_they_did_their_part() {
    let mut studio = Studio::open();
    let event = studio.has(
        LiveKind::Meeting,
        LivePlan {
            seats: None,
            ..webinar()
        },
    );
    studio.run();
    studio.desk.at("2027-01-09T00:40:00Z");
    studio.house.0.fault.set(Some(FaultKind::SignIn));
    assert!(studio.stop(&event).is_ok());
    studio.run();
    studio.house.0.fault.set(None);
    studio.desk.at("2027-01-09T01:41:00Z");
    studio.run();
    assert_eq!(*studio.house.0.closed.borrow(), ["room1"]);
}

#[test]
fn whoever_can_come_after_all_gets_the_link_and_the_reminders_again() {
    let mut studio = Studio::open();
    let event = studio.has(LiveKind::Webinar, webinar());
    let link = studio.guest(&event, "Mia", false);
    let no = LeaveWebinar {
        link: as_link(&link),
        cannot_come: true,
    };
    assert!(studio.asks(&no).is_ok());
    studio.desk.at("2027-01-05T14:01:00Z");
    assert_eq!(studio.guest(&event, "Mia", false), link);
    let next = studio.mails_at("2027-01-09T00:00:00Z");
    assert!(next.iter().any(|one| one.starts_with("mia")), "{next:?}");
}
