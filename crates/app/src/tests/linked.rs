//! Apps that a studio connects: the same trial for each, and then what each is for.

use std::rc::Rc;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_adapters::linked::AllApps;
use openmind_contract::instructors::SetInstructor;
use openmind_contract::linked::{
    AppInfo, Connected, ConnectionInfo, ConnectionStarted, Connections, DisconnectApp,
    FinishConnection, StartConnection,
};
use openmind_contract::sign_in::Token;
use openmind_core::access::OwnWork;
use openmind_core::id::AuthSession;
use openmind_core::linked::{LinkState, LinkTrouble, LinkedApp};
use openmind_core::variable::Values;
use openmind_ports::ambient::Clock;
use openmind_ports::effects::Lanes;
use openmind_ports::repos::{Ending, Store};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::google::FakeGoogle;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::stripe::Mishap;

use super::booking::EVE;
use super::cards::{Nobody, apps_through, no_cards};
use super::office::{ANA, BO};
use super::private::{NINE, Private};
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

/// The sign-in of a person, one for each number.
fn session(number: u8) -> Id<AuthSession> {
    id(number)
}

/// A studio with classes, and the providers around the corner.
struct Rig {
    classes: Classes,
    clock: Rc<SetClock>,
    google: Rc<FakeGoogle>,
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
        Self {
            apps: apps_through(Rc::<FakeGoogle>::clone(&google), &clock),
            classes,
            clock,
            google,
        }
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
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &no_cards(),
            apps: &self.apps,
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
        let code = self.google.says_yes(&started.address, account, but_not);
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
            store: &studio.store,
            clock: &*self.clock,
            secrets: &studio.secrets,
            ids: &studio.ids,
            messages: &Mailbox::default(),
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &self.apps,
            entropy: &studio.bytes,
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
        jobs::run_due(&studio.store, &ask).unwrap();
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
    rig.classes.planned("2027-01-06", "18:00");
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
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
}

/// It stays connected, and goes on by itself.
fn outlasts_a_provider_that_is_down(rig: &Rig, app: LinkedApp) {
    rig.classes.planned("2027-01-07", "18:00");
    rig.google.is_down(true);
    rig.works_later();
    let down = (LinkState::Working, Some(LinkTrouble::NotReached));
    assert_eq!(rig.how(app), down);
    rig.google.is_down(false);
    rig.works_later();
    assert_eq!(rig.how(app), (LinkState::Working, None));
}

/// Once they connect again, all goes on where it was.
fn waits_for_a_person_when_the_right_is_gone(rig: &Rig, app: LinkedApp) {
    let id = rig.state(app).unwrap().connection_id;
    rig.google.takes_back();
    rig.classes.planned("2027-01-08", "18:00");
    rig.works_later();
    let out = (LinkState::NeedsSignIn, Some(LinkTrouble::SignedOut));
    assert_eq!(rig.how(app), out);
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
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
    assert_eq!(rig.google.allows(), 0);
    let kept = "SELECT count(*) AS n FROM connections WHERE credentials_sealed IS NOT NULL";
    assert_eq!(rig.classes.office.studio.count(kept), 0);
    let kept = "SELECT count(*) AS n FROM effects WHERE effect_json LIKE '%sealed%'";
    assert_eq!(rig.classes.office.studio.count(kept), 0);
    rig.classes.planned("2027-01-09", "18:00");
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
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
        ["Google Calendar 1: https://www.googleapis.com/auth/calendar.app.created"]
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
    jobs::run_due(&studio.store, &ask).unwrap();
    let mut taken = Vec::new();
    let change = studio.store.change(&mut |repos| {
        for lanes in [Lanes::AllOthers, Lanes::Apps] {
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

// Google Calendar

fn shows_bo(rig: &Rig) {
    let shown = SetInstructor {
        person_id: id(BO),
        ..SetInstructor::example()
    };
    rig.act(&shown).unwrap();
}

#[test]
fn the_calendar_has_what_the_public_schedule_shows() {
    let rig = Rig::open();
    shows_bo(&rig);
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 1)]);
    let event = &rig.google.events()[0];
    let title = event["summary"].as_str().unwrap();
    assert!(title.contains(" with "), "{title}");
    assert!(
        event["location"]
            .as_str()
            .unwrap()
            .starts_with("Big room, ")
    );
    assert_eq!(event["start"]["dateTime"], "2027-01-06T23:00:00Z");
    assert_eq!(event["end"]["dateTime"], "2027-01-07T00:00:00Z");
    assert_eq!(event["start"]["timeZone"], "America/New_York");
}

#[test]
fn the_calendar_follows_the_schedule() {
    let rig = Rig::open();
    let first = rig.classes.planned("2027-01-06", "18:00");
    let second = rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.titles().len(), 2);
    let later = change(first, "2027-01-06", rig.classes.plan("19:30"), 1);
    rig.classes.office.act(ANA, &later).unwrap();
    rig.classes.office.act(ANA, &cancel(second)).unwrap();
    rig.works_later();
    let events = rig.google.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["start"]["dateTime"], "2027-01-07T00:30:00Z");
}

#[test]
fn what_is_over_stays_in_the_calendar() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.clock.pass(SignedDuration::from_hours(72));
    rig.works();
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
}

#[test]
fn a_private_session_never_leaves_the_studio() {
    let private = Private::open();
    private.desk.give_pass(EVE, 1);
    private.book(EVE, NINE).unwrap();
    let rig = Rig::beside(private.desk.classes);
    let all = "SELECT count(*) AS n FROM sessions WHERE appointment_option_id IS NOT NULL";
    assert_eq!(rig.classes.office.studio.count(all), 1);
    rig.connects(CALENDAR);
    rig.works();
    let events = rig.google.events();
    let is_then = |event: &serde_json::Value| event["start"]["dateTime"] == NINE;
    assert!(!events.iter().any(is_then), "{events:?}");
}

#[test]
fn a_draft_and_a_closed_studio_are_not_in_the_calendar() {
    let rig = Rig::open();
    let mut draft = rig.classes.on("2027-01-06", rig.classes.plan("18:00"));
    draft.draft = true;
    rig.classes.office.act(ANA, &draft).unwrap();
    rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.titles().len(), 1);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE studios SET state = 'closed'");
    rig.works_later();
    assert_eq!(rig.titles().len(), 0);
}

#[test]
fn a_class_that_left_the_calendar_can_come_back() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    let studio = &rig.classes.office.studio;
    let close = "UPDATE studios SET state = 'closed'";
    let open = "UPDATE studios SET state = 'open'";
    for (change, events) in [(close, 0), (open, 1)] {
        studio.script(change);
        rig.works_later();
        assert_eq!(rig.titles().len(), events);
    }
}

/// Before that its old system shows people the schedule, and during a pause nothing is written.
#[test]
fn only_a_live_studio_fills_the_calendar() {
    let rig = Rig::open();
    let session = rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    rig.works();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 0)]);
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 1");
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
    studio.script("UPDATE merchants SET state = 'paused'");
    rig.classes.planned("2027-01-07", "18:00");
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 1");
    rig.classes.office.act(ANA, &cancel(session)).unwrap();
    rig.works_later();
    assert_eq!(
        rig.google.events()[0]["start"]["dateTime"],
        "2027-01-07T23:00:00Z"
    );
}

#[test]
fn many_classes_go_there_a_few_at_a_time() {
    let rig = Rig::open();
    for day in 6..=31 {
        rig.classes.planned(&format!("2027-01-{day:02}"), "18:00");
    }
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.titles().len(), 26);
}

#[test]
fn a_lost_answer_leaves_one_event() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    rig.classes.planned("2027-01-06", "18:00");
    rig.google.meets(&[Mishap::LoseAnswer; 3]);
    rig.works_later();
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

#[test]
fn a_calendar_that_someone_deleted_is_not_made_again_unasked() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.google.deletes_calendars();
    rig.classes.planned("2027-01-07", "18:00");
    rig.works_later();
    let paused = (LinkState::Paused, Some(LinkTrouble::PlaceGone));
    assert_eq!(rig.how(CALENDAR), paused);
    rig.works_later();
    assert_eq!(rig.google.calendars(), []);
    rig.connects(CALENDAR);
    rig.works_later();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 2)]);
}

#[test]
fn a_calendar_deleted_while_disconnected_is_made_anew() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.disconnects(CALENDAR);
    rig.google.deletes_calendars();
    rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works_later();
    rig.works_later();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 2)]);
}

#[test]
fn one_class_that_google_refuses_does_not_stop_the_others() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    let title = {
        rig.connects(CALENDAR);
        rig.works();
        rig.titles().remove(0)
    };
    rig.google.refuses(&title);
    rig.classes.planned("2027-01-07", "18:00");
    shows_bo(&rig);
    rig.works_later();
    // With the name of the instructor each has another title now.
    assert_eq!(rig.titles().len(), 2);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    rig.google.refuses(&rig.titles()[0]);
    rig.classes.planned("2027-01-08", "18:00");
    rig.works_later();
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(CALENDAR), refused);
}

/// As many as go there in one turn, and all of them before the one that is fine.
#[test]
fn refused_classes_hold_up_none_behind_them() {
    let rig = Rig::open();
    shows_bo(&rig);
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.google.refuses(&rig.titles()[0]);
    for day in 7..=17 {
        rig.classes.planned(&format!("2027-01-{day:02}"), "18:00");
    }
    let mut other_title = rig.classes.plan("18:00");
    other_title.instructor_id = None;
    let last = rig.classes.on("2027-01-18", other_title);
    rig.classes.office.act(ANA, &last).unwrap();
    rig.works_later();
    assert_eq!(rig.titles().len(), 2);
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(CALENDAR), refused);
    // It does not ask again every five minutes, but some hours later it does.
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
    rig.google.takes_all();
    rig.clock.pass(SignedDuration::from_hours(6));
    rig.works();
    assert_eq!(rig.titles().len(), 13);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

#[test]
fn it_says_when_the_calendar_is_turned_off_at_the_registered_app() {
    let rig = Rig::open();
    rig.google.is_turned_off(true);
    rig.connects(CALENDAR);
    rig.works();
    let off = (LinkState::Working, Some(LinkTrouble::TurnedOffThere));
    assert_eq!(rig.how(CALENDAR), off);
    rig.google.is_turned_off(false);
    rig.works_later();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}
