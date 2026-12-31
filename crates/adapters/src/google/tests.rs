use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::day_blocks::Span;
use openmind_core::outside::code_challenge;
use openmind_ports::linked::{
    Calendar, CalendarEvent, EventThere, Folder, OurCalendar, OurFolder, OwnTimes, Put,
};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::google::{APP_ID, APP_SECRET, FakeGoogle};
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};
use openmind_testkit::stripe::Mishap;

use super::*;

const BACK: &str = "https://studio.example/connections/return";
const VERIFIER: &str = "a-verifier-that-only-we-know";

struct Scene {
    google: Rc<FakeGoogle>,
    sign_in: GoogleSignIn,
    calendar: GoogleCalendar,
    drive: GoogleDrive,
}

fn outside(clock: &Rc<SetClock>, http: Rc<dyn openmind_ports::http::Http>) -> Outside {
    Outside {
        http,
        clock: Rc::<SetClock>::clone(clock),
        pause: Rc::<SetClock>::clone(clock),
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    }
}

fn clock() -> Rc<SetClock> {
    Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()))
}

fn scene() -> Scene {
    let clock = clock();
    let google = Rc::new(FakeGoogle::new(Rc::clone(&clock), []));
    let outside = outside(&clock, Rc::<FakeGoogle>::clone(&google));
    Scene {
        google,
        sign_in: GoogleSignIn::new(outside.clone()),
        calendar: GoogleCalendar::new(outside.clone()),
        drive: GoogleDrive::new(outside),
    }
}

fn secret(text: &str) -> Secret {
    Secret::new(text.to_owned())
}

fn ours() -> Registration {
    Registration {
        id: APP_ID.to_owned(),
        secret: secret(APP_SECRET),
    }
}

fn address() -> String {
    let address = Url::fixed("https://accounts.google.com/o/oauth2/v2/auth")
        .query("client_id", APP_ID)
        .query("access_type", "offline")
        .query("code_challenge_method", "S256")
        .query("code_challenge", &code_challenge(VERIFIER))
        .query("redirect_uri", BACK)
        .query(
            "scope",
            "openid email https://www.googleapis.com/auth/calendar.app.created",
        );
    address.as_str().to_owned()
}

fn brings(code: &str) -> AppCode {
    AppCode {
        registration: ours(),
        code: secret(code),
        verifier: secret(VERIFIER),
        return_address: BACK.to_owned(),
    }
}

impl Scene {
    fn connects(&self) -> Granted {
        let code = self.google.says_yes(&address(), "a@example.com", None);
        block_on(self.sign_in.exchange(&brings(&code))).unwrap()
    }
}

fn event(title: &str) -> CalendarEvent {
    CalendarEvent {
        id: "abc123".to_owned(),
        title: title.to_owned(),
        place: "Big room".to_owned(),
        starts_at: "2027-01-06T23:00:00Z".parse().unwrap(),
        ends_at: "2027-01-07T00:00:00Z".parse().unwrap(),
        time_zone: "America/New_York".to_owned(),
    }
}

/// What the sign-in says to one answer of Google.
fn says(status: u16, body: &str) -> ServiceFault {
    let clock = clock();
    let http = ScriptedHttp::new(Rc::clone(&clock), [answer(status, body)]);
    let google = GoogleSignIn::new(outside(&clock, Rc::new(http)));
    block_on(google.exchange(&brings("x"))).unwrap_err()
}

#[test]
fn a_code_becomes_an_account_and_its_keys() {
    let granted = scene().connects();
    assert_eq!(granted.account.id, "sub-of-a@example.com");
    assert_eq!(granted.account.name, "a@example.com");
    assert!(granted.keys.lasting.is_some());
    let until = granted.keys.access.until.unwrap();
    assert_eq!(until, "2027-01-05T15:59:59Z".parse().unwrap());
    let right = "https://www.googleapis.com/auth/calendar.app.created";
    assert!(granted.rights.iter().any(|one| one == right));
}

#[test]
fn a_lasting_key_gives_new_ones_until_it_is_given_back() {
    let scene = scene();
    let lasting = scene.connects().keys.lasting.unwrap();
    let renewed = block_on(scene.sign_in.renew(&ours(), &lasting)).unwrap();
    assert_eq!(renewed.lasting, None);
    assert_eq!(
        block_on(scene.sign_in.give_back(&lasting)),
        Written::Done(())
    );
    // Twice is fine.
    assert_eq!(
        block_on(scene.sign_in.give_back(&lasting)),
        Written::Done(())
    );
    let ended = block_on(scene.sign_in.renew(&ours(), &lasting)).unwrap_err();
    assert_eq!(ended.kind, FaultKind::SignIn);
}

#[test]
fn only_a_grant_that_ended_asks_for_the_person() {
    assert_eq!(
        says(400, r#"{"error":"invalid_grant"}"#).kind,
        FaultKind::SignIn
    );
    // The registered app is wrong, and connecting again would not mend it.
    assert_eq!(
        says(401, r#"{"error":"invalid_client"}"#).kind,
        FaultKind::Refused
    );
    let whole = r#"{"access_token":"a","expires_in":3599,"scope":"openid","id_token":"e30.e30.x"}"#;
    assert_eq!(says(200, whole).kind, FaultKind::ChangedFormat);
}

#[test]
fn an_event_is_put_replaced_and_removed() {
    let scene = scene();
    let access = scene.connects().keys.access.key;
    let made = block_on(scene.calendar.make(&access, "Classes", "America/New_York"));
    let Written::Done(id) = made else {
        panic!("{made:?}");
    };
    let calendar = OurCalendar {
        access: &access,
        id: &id,
    };
    for title in ["Slow yoga", "Fast yoga"] {
        let put = block_on(scene.calendar.put(calendar, &event(title)));
        assert_eq!(put, Written::Done(Put::Done));
        assert_eq!(scene.google.events()[0]["summary"], title);
    }
    for _ in 0..2 {
        let gone = block_on(scene.calendar.remove(calendar, "abc123"));
        assert_eq!(gone, Written::Done(()));
    }
    assert_eq!(scene.google.events().len(), 0);
    scene.google.deletes_calendars();
    let put = block_on(scene.calendar.put(calendar, &event("Slow yoga")));
    assert_eq!(put, Written::Done(Put::PlaceGone));
}

#[test]
fn a_calendar_is_never_asked_for_twice() {
    let scene = scene();
    let access = scene.connects().keys.access.key;
    scene.google.meets(&[Mishap::LoseAnswer]);
    let made = block_on(scene.calendar.make(&access, "Classes", "America/New_York"));
    assert!(matches!(made, Written::Maybe(_)), "{made:?}");
    assert_eq!(scene.google.calendars().len(), 1);
}

impl Scene {
    fn opens_drive(&self) -> Secret {
        let right = "https://www.googleapis.com/auth/";
        let address = address().replace(
            &query(&format!("{right}calendar.app.created")),
            &query(&format!("{right}drive.file")),
        );
        let code = self.google.says_yes(&address, "a@example.com", None);
        let granted = block_on(self.sign_in.exchange(&brings(&code))).unwrap();
        granted.keys.access.key
    }

    fn folder(&self, access: &Secret) -> String {
        let made = block_on(self.drive.make(access, "Harbour Yoga"));
        let Written::Done(id) = made else {
            panic!("{made:?}");
        };
        id
    }
}

/// As it stands in an address.
fn query(text: &str) -> String {
    let url = Url::fixed("https://a.example").query("x", text);
    url.as_str().split_once("x=").unwrap().1.to_owned()
}

#[test]
fn a_table_is_added_once_and_filled_again() {
    let scene = scene();
    let access = scene.opens_drive();
    let id = scene.folder(&access);
    let folder = OurFolder {
        access: &access,
        id: &id,
    };
    assert_eq!(block_on(scene.drive.is_there(folder)), Ok(true));
    let file = block_on(scene.drive.new_id(&access)).unwrap();
    for table in ["a,1", "a,2"] {
        let added = block_on(scene.drive.add(folder, &file, "May.csv"));
        assert_eq!(added, Written::Done(Put::Done));
        let filled = block_on(scene.drive.fill(&access, &file, table));
        assert_eq!(filled, Written::Done(Put::Done));
        assert_eq!(scene.google.files().len(), 2);
    }
    scene.google.deletes("May");
    let filled = block_on(scene.drive.fill(&access, &file, "a,3"));
    assert_eq!(filled, Written::Done(Put::PlaceGone));
}

#[test]
fn a_folder_is_made_once_though_the_answer_is_lost() {
    let scene = scene();
    let access = scene.opens_drive();
    scene.google.meets(&[Mishap::None, Mishap::LoseAnswer]);
    let id = scene.folder(&access);
    assert_eq!(scene.google.files().len(), 1);
    let folder = OurFolder {
        access: &access,
        id: &id,
    };
    scene.google.bins("Harbour");
    assert_eq!(block_on(scene.drive.is_there(folder)), Ok(false));
    scene.google.deletes("Harbour");
    assert_eq!(block_on(scene.drive.is_there(folder)), Ok(false));
}

#[test]
fn a_no_is_told_apart_by_its_reason() {
    let reply = |status, reason: &str| -> Reply {
        let body = format!(r#"{{"error":{{"errors":[{{"reason":"{reason}"}}]}}}}"#);
        answer(status, &body)
    };
    for (status, reason, kind) in [
        (401, "authError", FaultKind::SignIn),
        (403, "insufficientPermissions", FaultKind::SignIn),
        (403, "accessNotConfigured", FaultKind::Refused),
        (403, "rateLimitExceeded", FaultKind::RateLimited),
        (429, "rateLimitExceeded", FaultKind::RateLimited),
    ] {
        let clock = clock();
        let http = ScriptedHttp::new(Rc::clone(&clock), [0; 5].map(|_| reply(status, reason)));
        let calendar = GoogleCalendar::new(outside(&clock, Rc::new(http)));
        let made = block_on(calendar.make(&secret("a"), "Classes", "America/New_York"));
        let (Written::Not(fault) | Written::Maybe(fault)) = made else {
            panic!("{made:?}");
        };
        assert_eq!((fault.kind, reason), (kind, reason));
    }
}

/// A calendar whose Google gives these answers, one after another.
fn answers(replies: impl IntoIterator<Item = Reply>) -> (Rc<ScriptedHttp>, GoogleCalendar) {
    let clock = clock();
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let calendar = GoogleCalendar::new(outside(&clock, Rc::<ScriptedHttp>::clone(&http)));
    (http, calendar)
}

fn span(from: &str, until: &str) -> Span {
    Span {
        starts_at: from.parse().unwrap(),
        ends_at: until.parse().unwrap(),
    }
}

fn this_week() -> Span {
    span("2027-01-05T15:00:00Z", "2027-01-11T05:00:00Z")
}

fn listed(replies: impl IntoIterator<Item = Reply>) -> Result<Option<Vec<String>>, FaultKind> {
    let key = secret("a");
    let calendar = OurCalendar {
        id: "tasks",
        access: &key,
    };
    let (_, google) = answers(replies);
    let found = block_on(google.events(calendar, this_week()));
    let ids = |all: Vec<EventThere>| all.into_iter().map(|one| one.id).collect();
    found.map(|all| all.map(ids)).map_err(|fault| fault.kind)
}

#[test]
fn a_calendar_says_when_it_is_busy_in_any_time_zone() {
    let said = r#"{"kind":"calendar#freeBusy","calendars":{"primary":{"busy":[
        {"start":"2027-01-06T09:00:00-05:00","end":"2027-01-06T10:00:00-05:00"}]}}}"#;
    let (http, google) = answers([answer(200, said)]);
    let busy = block_on(google.busy(&secret("a"), this_week())).unwrap();
    assert_eq!(busy, [span("2027-01-06T14:00:00Z", "2027-01-06T15:00:00Z")]);
    assert_eq!(http.sent().len(), 1);
}

/// Else a time would be put on top of what the person has.
#[test]
fn a_calendar_that_could_not_be_read_does_not_seem_free() {
    for said in [
        r#"{"calendars":{}}"#,
        r#"{"calendars":{"primary":{"errors":[{"domain":"global","reason":"notFound"}],"busy":[]}}}"#,
    ] {
        let (_, google) = answers([answer(200, said)]);
        let busy = block_on(google.busy(&secret("a"), this_week()));
        assert!(busy.is_err(), "{said}");
    }
}

#[test]
fn all_pages_of_events_are_read() {
    let event = |id: &str| {
        format!(
            r#"{{"id":"{id}","start":{{"dateTime":"2027-01-06T14:00:00Z"}},"end":{{"dateTime":"2027-01-06T15:00:00Z"}}}}"#
        )
    };
    let first = format!(r#"{{"items":[{}],"nextPageToken":"p&2"}}"#, event("one"));
    let whole_day = r#"{"id":"day","start":{"date":"2027-01-06"},"end":{"date":"2027-01-07"}}"#;
    let last = format!(r#"{{"items":[{whole_day},{}]}}"#, event("two"));
    let both = listed([answer(200, &first), answer(200, &last)]);
    assert_eq!(both, Ok(Some(vec!["one".to_owned(), "two".to_owned()])));

    let without_end = [(); 5].map(|()| answer(200, &first));
    assert!(listed(without_end).is_err(), "a part is not the whole");
    assert_eq!(listed([answer(404, "{}")]), Ok(None));
}
