//! Apps that a studio connects: the same trial for each, and then what each is for.

use std::rc::Rc;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_adapters::linked::AllApps;
use openmind_contract::consents::SetMyConsents;
use openmind_contract::instructors::SetInstructor;
use openmind_contract::linked::{
    AppInfo, Connected, ConnectionInfo, ConnectionStarted, Connections, DisconnectApp,
    FinishConnection, GetMyCalendar, StartConnection,
};
use openmind_contract::sign_in::Token;
use openmind_core::access::OwnWork;
use openmind_core::id::AuthSession;
use openmind_core::linked::{LinkState, LinkTrouble, LinkedApp};
use openmind_core::variable::Values;
use openmind_ports::ambient::Clock;
use openmind_ports::effects::Lanes;
use openmind_ports::http::{Http, Limits, Request};
use openmind_ports::repos::{Ending, Store};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::google::FakeGoogle;
use openmind_testkit::http::Reply;
use openmind_testkit::mailchimp::FakeMailchimp;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::stripe::Mishap;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{Nobody, apps_through, no_cards, no_old_systems};
use super::office::{ANA, BO};
use super::schedule::{Classes, cancel, change};
use super::second_factor::read;
use super::*;
use crate::before::{Services, before};
use crate::effects::{self, Outside};
use crate::jobs;
use crate::linked::ListConnections;

const MINE: &str = "studio@example.com";
const OTHER: &str = "someone@example.com";
const CALENDAR: LinkedApp = LinkedApp::GoogleCalendar;
const MAILCHIMP: LinkedApp = LinkedApp::Mailchimp;
const DRIVE: LinkedApp = LinkedApp::GoogleDrive;
const OWN: LinkedApp = LinkedApp::OwnCalendar;

mod google_calendar;
mod google_drive;
mod mailchimp;
mod own_calendar;

/// What the trial needs to know of a stand-in.
trait Provider {
    fn yes(&self, address: &str, account: &str, but_not: Option<&str>) -> String;
    fn down(&self, is_down: bool);
    fn takes_back_all(&self);
    fn requests(&self) -> u32;
    /// How many accounts still allow us something. `None` where only the person can end it.
    fn allowing(&self) -> Option<usize>;
}

impl Provider for FakeGoogle {
    fn yes(&self, address: &str, account: &str, but_not: Option<&str>) -> String {
        self.says_yes(address, account, but_not)
    }

    fn down(&self, is_down: bool) {
        self.is_down(is_down);
    }

    fn takes_back_all(&self) {
        self.takes_back();
    }

    fn requests(&self) -> u32 {
        self.asked()
    }

    fn allowing(&self) -> Option<usize> {
        Some(self.allows())
    }
}

impl Provider for FakeMailchimp {
    fn yes(&self, address: &str, account: &str, _: Option<&str>) -> String {
        self.says_yes(address, account)
    }

    fn down(&self, is_down: bool) {
        self.is_down(is_down);
    }

    fn takes_back_all(&self) {
        self.takes_back();
    }

    fn requests(&self) -> u32 {
        self.asked()
    }

    fn allowing(&self) -> Option<usize> {
        None
    }
}

/// Everyone out there, each at their own address.
struct World {
    google: Rc<FakeGoogle>,
    mailchimp: Rc<FakeMailchimp>,
}

#[async_trait::async_trait(?Send)]
impl Http for World {
    async fn send(&self, request: &Request, _: Limits) -> Reply {
        if request.url.as_str().contains("mailchimp.com/") {
            self.mailchimp.reply(request)
        } else {
            self.google.reply(request)
        }
    }
}

/// The sign-in of a person, one for each number.
fn session(number: u8) -> Id<AuthSession> {
    id(number)
}

/// A studio with classes, and the providers around the corner.
struct Rig {
    classes: Classes,
    clock: Rc<SetClock>,
    google: Rc<FakeGoogle>,
    mailchimp: Rc<FakeMailchimp>,
    apps: AllApps,
}

impl Rig {
    fn open() -> Self {
        Self::beside(Classes::open())
    }

    fn beside(classes: Classes) -> Self {
        let clock = Rc::new(SetClock::at(classes.office.now));
        classes
            .office
            .studio
            .script("UPDATE merchants SET state = 'live', live_from_at = 1");
        let google = Rc::new(FakeGoogle::new(Rc::clone(&clock), []));
        let mailchimp = Rc::new(FakeMailchimp::new(Rc::clone(&clock), []));
        let world = World {
            google: Rc::clone(&google),
            mailchimp: Rc::clone(&mailchimp),
        };
        Self {
            apps: apps_through(Rc::new(world), &clock),
            classes,
            clock,
            google,
            mailchimp,
        }
    }

    fn at(&self, app: LinkedApp) -> &dyn Provider {
        match app {
            LinkedApp::GoogleCalendar | LinkedApp::GoogleDrive | LinkedApp::OwnCalendar => {
                &*self.google
            }
            LinkedApp::Mailchimp => &*self.mailchimp,
        }
    }

    /// Something happens in the studio that this app has to follow. Another number is another thing.
    fn changes(&self, app: LinkedApp, number: u8) {
        match app {
            LinkedApp::GoogleCalendar => {
                let day = format!("2027-01-{:02}", number.saturating_add(5));
                self.classes.planned(&day, "18:00");
            }
            LinkedApp::GoogleDrive => self.closes_a_month(number),
            LinkedApp::OwnCalendar => {
                self.has_to_do(ANA, &format!("Task {number}"), "2027-01-20", 60);
            }
            LinkedApp::Mailchimp => {
                let person = number.saturating_add(30);
                self.comes(person, &format!("client{number}@example.com"));
                self.says(person, true);
            }
        }
    }

    /// Someone becomes a client.
    fn comes(&self, person: u8, address: &str) {
        let id = self::id::<openmind_core::id::Person>(person);
        let add =
            "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
            VALUES (?, 'Eve', 'Ash', 'active', 0, 0)";
        let reach =
            "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
            VALUES (replace(?1, 'per_', 'cnt_'), ?1, 'email', ?2, 1)";
        let added: Result<_, DbFault> = self.classes.office.studio.store.0.transact(|tx| {
            tx.run(add, &[id.as_str().into()])?;
            tx.run(reach, &[id.as_str().into(), address.into()])?;
            Ok(())
        });
        added.unwrap();
    }

    /// They choose in their own account whether they get news.
    fn says(&self, person: u8, marketing_email: bool) {
        self.act_in((person, 1), &SetMyConsents { marketing_email })
            .unwrap();
    }

    fn act_in<C: Command>(&self, (person, session): (u8, u8), command: &C) -> Outcome {
        let studio = &self.classes.office.studio;
        let input = serde_json::to_string(command).unwrap();
        let actor = self.classes.office.person(person);
        let signed_in = self::session(session);
        let ask = Ask {
            now: self.clock.now(),
            session: Some(&signed_in),
            ..studio.ask(&actor)
        };
        let services = Services {
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            robots: &MadeUpRobots,
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &no_cards(),
            apps: &self.apps,
            old_systems: &no_old_systems(),
        };
        let said = before(services, &studio.store, &ask, (C::FACTS.path, &input));
        let said = said.now_or_never().unwrap()?;
        let ask = Ask {
            outside: said.as_ref(),
            ..ask
        };
        let key = studio.ids.next("press-of-a-button");
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        execute::<C>(&studio.store, &ask, sent)
    }

    fn act<C: Command>(&self, command: &C) -> Outcome {
        self.act_in((ANA, 1), command)
    }

    fn starts(&self, app: LinkedApp) -> ConnectionStarted {
        read(self.act(&StartConnection { apps: vec![app] }))
    }

    /// Goes to the provider, says yes with this account, and comes back.
    fn connects_as(&self, app: LinkedApp, account: &str, but_not: Option<&str>) -> Outcome {
        let started = self.starts(app);
        let code = self.at(app).yes(&started.address, account, but_not);
        self.act(&brings(&started, &code))
    }

    fn connects(&self, app: LinkedApp) {
        let connected: Connected = read(self.connects_as(app, MINE, None));
        assert_eq!(connected.apps, [app]);
    }

    fn list(&self) -> Vec<AppInfo> {
        let list: Connections = read(self.classes.office.look::<ListConnections>(ANA));
        list.items
    }

    fn state(&self, app: LinkedApp) -> Option<ConnectionInfo> {
        if app.facts().is_personal {
            return self.own(ANA).connection;
        }
        let mut list = self.list().into_iter();
        list.find(|info| info.app == app).unwrap().connection
    }

    fn how(&self, app: LinkedApp) -> (LinkState, Option<LinkTrouble>) {
        let info = self.state(app).unwrap();
        (info.state, info.trouble)
    }

    fn disconnects(&self, app: LinkedApp) {
        let connection_id = self.state(app).unwrap().connection_id;
        self.act(&DisconnectApp { connection_id }).unwrap();
    }

    fn does_effects(&self) {
        let studio = &self.classes.office.studio;
        let outside = Outside {
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            store: &studio.store,
            clock: &*self.clock,
            pause: &*self.clock,
            secrets: &studio.secrets,
            ids: &studio.ids,
            messages: &Mailbox::default(),
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &self.apps,
            entropy: &studio.bytes,
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        effects::run_apps(outside).now_or_never().unwrap().unwrap();
    }

    /// Our own work, as often as it takes until nothing is left to do at once.
    fn works(&self) {
        let studio = &self.classes.office.studio;
        let actor = Actor::Job(OwnWork::TimedJobs);
        let ask = Ask {
            now: self.clock.now(),
            ..studio.ask(&actor)
        };
        jobs::run_at_once(&studio.store, &ask).unwrap();
        self.does_effects();
    }

    /// The same, five minutes later.
    fn works_later(&self) {
        self.clock.pass(SignedDuration::from_mins(5));
        self.works();
    }

    fn titles(&self) -> Vec<String> {
        let events = self.google.events().into_iter();
        events
            .map(|event| event["summary"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn brings(started: &ConnectionStarted, code: &str) -> FinishConnection {
    FinishConnection {
        challenge_id: started.challenge_id.clone(),
        browser_secret: started.browser_secret.clone(),
        code: Token(Secret::new(code.to_owned())),
    }
}

/// What must be true of each app, and of each version that studios may still have. A new app that
/// passes it needs no code of its own for any of this.
#[test]
fn every_version_of_every_app_passes_the_same_trial() {
    for app in LinkedApp::ALL {
        for version in app.versions() {
            trial(app, version.number);
        }
    }
}

fn trial(app: LinkedApp, version: u16) {
    let rig = Rig::open();
    works_and_then_rests(&rig, app, version);
    outlasts_a_provider_that_is_down(&rig, app);
    waits_for_a_person_when_the_right_is_gone(&rig, app);
    leaves_nothing_behind(&rig, app);
}

fn works_and_then_rests(rig: &Rig, app: LinkedApp, version: u16) {
    rig.changes(app, 1);
    assert_eq!(rig.state(app), None);
    rig.connects(app);
    let set = "UPDATE connections SET app_version = ? WHERE state = 'working'";
    let set: Result<_, DbFault> = rig.classes.office.studio.store.0.transact(|tx| {
        tx.run(set, &[i64::from(version).into()])?;
        Ok(())
    });
    set.unwrap();
    rig.works();
    let info = rig.state(app).unwrap();
    assert_eq!((info.state, info.trouble), (LinkState::Working, None));
    assert_eq!(info.last_ok_at, Some(rig.clock.now()));
    assert_eq!(info.newer_version, version < app.facts().newest.number);

    // It asks nothing of the provider when nothing changed.
    let asked = rig.at(app).requests();
    rig.works_later();
    assert_eq!(rig.at(app).requests(), asked);
}

/// It stays connected, and goes on by itself.
fn outlasts_a_provider_that_is_down(rig: &Rig, app: LinkedApp) {
    rig.changes(app, 2);
    rig.at(app).down(true);
    rig.works_later();
    let down = (LinkState::Working, Some(LinkTrouble::NotReached));
    assert_eq!(rig.how(app), down);
    rig.at(app).down(false);
    rig.works_later();
    assert_eq!(rig.how(app), (LinkState::Working, None));
}

/// Once they connect again, all goes on where it was.
fn waits_for_a_person_when_the_right_is_gone(rig: &Rig, app: LinkedApp) {
    let id = rig.state(app).unwrap().connection_id;
    rig.at(app).takes_back_all();
    rig.changes(app, 3);
    rig.works_later();
    let out = (LinkState::NeedsSignIn, Some(LinkTrouble::SignedOut));
    assert_eq!(rig.how(app), out);
    let asked = rig.at(app).requests();
    rig.works_later();
    assert_eq!(rig.at(app).requests(), asked);
    rig.connects(app);
    rig.works_later();
    assert_eq!(rig.how(app), (LinkState::Working, None));
    assert_eq!(rig.state(app).unwrap().connection_id, id);
}

/// After disconnecting we hold nothing, may nothing, and do nothing.
fn leaves_nothing_behind(rig: &Rig, app: LinkedApp) {
    rig.disconnects(app);
    rig.does_effects();
    assert_eq!(rig.state(app), None);
    assert!(rig.at(app).allowing().is_none_or(|left| left == 0));
    let kept = "SELECT count(*) AS n FROM connections WHERE credentials_sealed IS NOT NULL";
    assert_eq!(rig.classes.office.studio.count(kept), 0);
    let kept = "SELECT count(*) AS n FROM effects WHERE effect_json LIKE '%sealed%'";
    assert_eq!(rig.classes.office.studio.count(kept), 0);
    rig.changes(app, 4);
    let asked = rig.at(app).requests();
    rig.works_later();
    assert_eq!(rig.at(app).requests(), asked);
}

/// What was written of a version stays. Whoever changes a line here changes what connected studios
/// agreed to: make a new version instead.
#[test]
fn a_version_never_changes() {
    let mut lines = Vec::new();
    for app in LinkedApp::ALL {
        for version in app.versions() {
            let rights = version.rights.join(" ");
            lines.push(format!("{} {}: {rights}", app.facts().name, version.number));
            assert!(crate::linked::knows(app, version.number));
        }
    }
    assert_eq!(
        lines,
        [
            "Google Calendar 1: https://www.googleapis.com/auth/calendar.app.created",
            "Mailchimp 1: ",
            "Google Drive 1: https://www.googleapis.com/auth/drive.file",
            "Own calendar 1: https://www.googleapis.com/auth/calendar.app.created https://www.googleapis.com/auth/calendar.freebusy",
        ]
    );
}

/// The apps other than its own that a file in `linked/apps` names in any way of writing.
fn named_by_mistake(file: &str, text: &str, apps: &[&str]) -> Vec<String> {
    let flat = |text: &str| text.to_lowercase().replace(['_', ' '], "");
    let (file, text) = (flat(file), flat(text));
    let others = apps.iter().map(|app| flat(app));
    let others = others.filter(|app| !file.starts_with(app));
    others.filter(|app| text.contains(app)).collect()
}

/// So that a change to one can break no other.
#[test]
fn no_app_knows_of_another() {
    let names = LinkedApp::ALL.map(|app| app.facts().name);
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/linked/apps");
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let file = path.file_stem().unwrap().to_str().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(named_by_mistake(file, &text, &names), [""; 0], "{file}");
    }
}

#[test]
fn an_app_that_knows_of_another_is_found() {
    let apps = ["Google Calendar", "Google Drive"];
    let bad = "turn.apps.google_calendar()";
    assert_eq!(
        named_by_mistake("google_drive", bad, &apps),
        ["googlecalendar"]
    );
    let bad = "use super::google_drive::First;";
    assert_eq!(
        named_by_mistake("google_calendar_2", bad, &apps),
        ["googledrive"]
    );
    let fine = "Google Calendar, version 2";
    assert_eq!(named_by_mistake("google_calendar_2", fine, &apps), [""; 0]);
}

/// After going back to an older program, a connection of a newer one is left as it is.
#[test]
fn a_version_from_the_future_is_left_alone() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE connections SET app_version = 999");
    let asked = rig.google.asked();
    rig.works();
    assert_eq!(rig.google.asked(), asked);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

#[test]
fn keys_are_sealed_and_never_shown() {
    let rig = Rig::open();
    let answer = body(rig.connects_as(CALENDAR, MINE, None)).unwrap();
    let list = body(rig.classes.office.look::<ListConnections>(ANA)).unwrap();
    for text in [answer, list] {
        assert!(!text.contains("ya29") && !text.contains("1//"), "{text}");
    }
    let open = "SELECT count(*) AS n FROM connections
      WHERE credentials_sealed LIKE '%ya29%' OR credentials_sealed LIKE '%1//%'";
    assert_eq!(rig.classes.office.studio.count(open), 0);
}

#[test]
fn only_who_began_can_finish() {
    let rig = Rig::open();
    let started = rig.starts(CALENDAR);
    let code = rig.google.says_yes(&started.address, MINE, None);
    let asked = rig.google.asked();
    let other_browser = FinishConnection {
        browser_secret: Token(Secret::new("another".to_owned())),
        ..brings(&started, &code)
    };
    let gone = Some(ProblemCode::CodeOver);
    assert_eq!(super::code(rig.act(&other_browser)), gone);
    let mine = brings(&started, &code);
    assert_eq!(super::code(rig.act_in((ANA, 2), &mine)), gone);
    let not = Some(ProblemCode::NotAllowed);
    assert_eq!(super::code(rig.act_in((BO, 1), &mine)), not);
    // Nobody was asked about any of it, so the code is still good.
    assert_eq!(rig.google.asked(), asked);
    assert!(rig.act(&mine).is_ok());
    assert_eq!(super::code(rig.act(&mine)), gone);
}

#[test]
fn a_visit_that_takes_too_long_is_over() {
    let rig = Rig::open();
    let started = rig.starts(CALENDAR);
    let code = rig.google.says_yes(&started.address, MINE, None);
    rig.clock.pass(SignedDuration::from_hours(1));
    let late = rig.act(&brings(&started, &code));
    assert_eq!(super::code(late), Some(ProblemCode::CodeOver));
}

#[test]
fn a_code_that_the_provider_refuses_connects_nothing() {
    let rig = Rig::open();
    let started = rig.starts(CALENDAR);
    let wrong = rig.act(&brings(&started, "4/made-up"));
    assert_eq!(super::code(wrong), Some(ProblemCode::WrongCode));
    let started = rig.starts(CALENDAR);
    let code = rig.google.says_yes(&started.address, MINE, None);
    rig.google.is_down(true);
    let down = rig.act(&brings(&started, &code));
    assert_eq!(super::code(down), Some(ProblemCode::ServiceUnavailable));
    assert_eq!(rig.state(CALENDAR), None);
}

#[test]
fn without_the_right_it_needs_an_app_is_not_connected() {
    let rig = Rig::open();
    let outcome = rig.connects_as(CALENDAR, MINE, Some("calendar"));
    assert_eq!(super::code(outcome), Some(ProblemCode::RightsNotGiven));
    assert_eq!(rig.state(CALENDAR), None);
    // We keep no right that we make no use of.
    assert_eq!(rig.google.allows(), 0);
}

#[test]
fn a_second_account_waits_until_the_first_is_disconnected() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    let first = rig.state(CALENDAR).unwrap();
    let second = rig.connects_as(CALENDAR, OTHER, None);
    assert_eq!(super::code(second), Some(ProblemCode::AlreadyThere));
    assert_eq!(rig.state(CALENDAR), Some(first.clone()));
    assert_eq!(rig.google.allows(), 1);
    rig.disconnects(CALENDAR);
    rig.connects_as(CALENDAR, OTHER, None).unwrap();
    let second = rig.state(CALENDAR).unwrap();
    assert_eq!(second.account, OTHER);
    assert_ne!(second.connection_id, first.connection_id);
}

#[test]
fn who_connects_again_at_once_keeps_the_new_right() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.disconnects(CALENDAR);
    // The old right was not given back yet. Google would end the new one with it.
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    assert!(rig.google.allows() > 0);
}

/// Google is down when the person disconnects, and they connect again before it is back.
#[test]
fn giving_back_never_holds_up_a_new_connection() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    rig.disconnects(CALENDAR);
    rig.google.is_down(true);
    rig.does_effects();
    rig.google.is_down(false);
    rig.connects(CALENDAR);
    rig.classes.planned("2027-01-06", "18:00");
    rig.works();
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    assert!(rig.google.allows() > 0);
}

#[test]
fn keys_are_forgotten_even_if_nobody_takes_the_right_back() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.disconnects(CALENDAR);
    rig.google.is_down(true);
    let kept = "SELECT count(*) AS n FROM connections WHERE credentials_sealed IS NOT NULL";
    rig.works();
    assert_eq!(rig.classes.office.studio.count(kept), 1);
    for _ in 0..30 {
        rig.clock.pass(SignedDuration::from_hours(2));
        rig.works();
    }
    assert_eq!(rig.classes.office.studio.count(kept), 0);
}

/// Each account has its own row, so what was made there is found again.
#[test]
fn who_comes_back_to_an_earlier_account_gets_its_calendar_back() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    for account in [OTHER, MINE] {
        rig.disconnects(CALENDAR);
        rig.connects_as(CALENDAR, account, None).unwrap();
        rig.works();
        rig.works_later();
    }
    assert_eq!(rig.state(CALENDAR).unwrap().account, MINE);
    assert_eq!(rig.google.calendars().len(), 2);
}

#[test]
fn a_key_that_ends_before_its_time_needs_nobody() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    rig.google.ends_access();
    rig.classes.planned("2027-01-06", "18:00");
    rig.works_later();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    assert_eq!(rig.titles().len(), 1);
}

#[test]
fn trouble_goes_away_with_its_cause() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    let session = rig.classes.planned("2027-01-06", "18:00");
    rig.google.is_down(true);
    rig.works_later();
    let down = (LinkState::Working, Some(LinkTrouble::NotReached));
    assert_eq!(rig.how(CALENDAR), down);
    // Now nothing is left to send, so no turn would clear it.
    rig.classes.office.act(ANA, &cancel(session)).unwrap();
    rig.works_later();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

#[test]
fn it_says_when_the_registered_app_was_taken_out_here() {
    let mut rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    rig.clock.pass(SignedDuration::from_hours(5));
    rig.classes.planned("2027-01-06", "18:00");
    rig.classes.office.studio.secrets.variables = Values::default();
    rig.works();
    let out = (LinkState::Working, Some(LinkTrouble::NotRegistered));
    assert_eq!(rig.how(CALENDAR), out);
}

/// What a newer program wrote there hides neither this app nor the others.
#[test]
fn a_word_that_nobody_knows_hides_no_app() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE connections SET last_fault_json = '\"from_the_future\"'");
    let ours = (LinkState::Working, Some(LinkTrouble::OurFault));
    assert_eq!(rig.how(CALENDAR), ours);
    rig.works();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

/// A code to sign in with never waits for an app.
#[test]
fn apps_have_a_runner_of_their_own() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    let studio = &rig.classes.office.studio;
    let actor = Actor::Job(OwnWork::TimedJobs);
    let now = rig.clock.now();
    let ask = Ask {
        now,
        ..studio.ask(&actor)
    };
    jobs::run_at_once(&studio.store, &ask).unwrap();
    let mut taken = Vec::new();
    let change = studio.store.change(&mut |repos| {
        for lanes in [Lanes::Others, Lanes::Apps] {
            taken.push(repos.effects().claim_due(now, now, 5, lanes)?.len());
        }
        Ok(Ending::Undo)
    });
    change.unwrap();
    assert_eq!(taken, [0, 1]);
}

#[test]
fn nothing_can_be_connected_before_an_app_is_registered() {
    let mut rig = Rig::open();
    rig.classes.office.studio.secrets.variables = Values::default();
    assert!(rig.list().iter().all(|info| !info.registered));
    let apps = vec![CALENDAR];
    let start = rig.act(&StartConnection { apps });
    assert_eq!(super::code(start), Some(ProblemCode::AppNotRegistered));
    let none = rig.act(&StartConnection { apps: vec![] });
    assert_eq!(super::code(none), Some(ProblemCode::WrongFields));
}

#[test]
fn a_key_is_renewed_before_it_ends() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    rig.clock.pass(SignedDuration::from_hours(5));
    rig.classes.planned("2027-01-06", "18:00");
    rig.works();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    assert_eq!(rig.titles().len(), 1);
}

#[test]
fn a_copy_of_the_database_with_another_root_key_opens_nothing() {
    let mut rig = Rig::open();
    rig.connects(CALENDAR);
    let other = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBA";
    rig.classes.office.studio.secrets.root = RootKey::read(other).unwrap();
    let asked = rig.google.asked();
    rig.works();
    let out = (LinkState::NeedsSignIn, Some(LinkTrouble::SignedOut));
    assert_eq!(rig.how(CALENDAR), out);
    assert_eq!(rig.google.asked(), asked);
}

/// What is broken here is written down at that app, and all other work goes on.
#[test]
fn a_fault_of_ours_stays_with_the_app_it_is_in() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    let studio = &rig.classes.office.studio;
    studio.script(
        "INSERT INTO calendar_links SELECT connection_id, 'spoiled', 'x', 'x', 9000000000000, NULL
         FROM connections",
    );
    rig.works_later();
    let ours = (LinkState::Working, Some(LinkTrouble::OurFault));
    assert_eq!(rig.how(CALENDAR), ours);
    let failed = "SELECT count(*) AS n FROM jobs WHERE faults_in_a_row > 0";
    assert_eq!(studio.count(failed), 0);
    studio.script("DELETE FROM calendar_links");
    rig.works_later();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}
