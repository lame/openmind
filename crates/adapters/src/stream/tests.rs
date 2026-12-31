use futures_executor::block_on;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer, answer_with};

use super::*;

const NOW: &str = "2027-01-05T15:00:00Z";
const STREAM: &str = "https://api.cloudflare.com/client/v4/accounts/acc/stream";

fn with(
    replies: impl IntoIterator<Item = Reply>,
) -> (Rc<dyn VideoHost>, Rc<ScriptedHttp>, Rc<SetClock>) {
    let clock = Rc::new(SetClock::at(NOW.parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let hosts = StreamHosts::new(Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: Rc::<SetClock>::clone(&clock),
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    });
    let access = CloudAccess {
        account: "acc".to_owned(),
        token: Secret::new("t0ken".to_owned()),
    };
    (hosts.open(access), http, clock)
}

fn upload() -> NewUpload {
    NewUpload {
        company: "com_1".to_owned(),
        name: "Niña's flow".to_owned(),
        bytes: 5_000_000_000,
        longest: SignedDuration::from_mins(22),
        until: "2027-01-05T20:00:00Z".parse().unwrap(),
    }
}

fn header(request: &Request, name: &str) -> String {
    let mut headers = request.headers.iter();
    let found = headers.find(|(other, _)| *other == name);
    found.unwrap().1.reveal().to_owned()
}

fn video(more: &str) -> String {
    format!(
        r#"{{ "uid": "v1", "created": "2027-01-04T10:00:00.123Z", "meta": {{ "name": "Flow" }},
            "preview": "https://customer-a1.cloudflarestream.com/v1/watch", {more} }}"#
    )
}

#[test]
fn a_file_goes_from_the_browser_to_a_place_of_its_own() {
    let place = [
        (
            "location",
            "https://upload.cloudflarestream.com/tus/abc?x=1",
        ),
        ("stream-media-id", "v1"),
    ];
    let (host, http, _) = with([answer_with(201, &place, "")]);
    let Written::Done(place) = block_on(host.make_place(&upload())) else {
        panic!("no place");
    };
    assert_eq!(place.host_ref, "v1");
    assert_eq!(
        place.address.reveal(),
        "https://upload.cloudflarestream.com/tus/abc?x=1"
    );
    let (request, _) = http.sent().remove(0);
    assert_eq!(request.url.as_str(), format!("{STREAM}?direct_user=true"));
    assert_eq!(header(&request, "authorization"), "Bearer t0ken");
    assert_eq!(header(&request, "tus-resumable"), "1.0.0");
    assert_eq!(header(&request, "upload-length"), "5000000000");
    assert_eq!(header(&request, "upload-creator"), "com_1");
    let about = header(&request, "upload-metadata");
    let pairs = [
        ("name", "Niña's flow"),
        ("maxDurationSeconds", "1320"),
        ("expiry", "2027-01-05T20:00:00Z"),
    ];
    let pairs = pairs.map(|(name, value)| format!("{name} {}", STANDARD.encode(value)));
    assert_eq!(about, format!("{},requiresignedurls", pairs.join(",")));
}

#[test]
fn a_file_goes_nowhere_but_to_the_service() {
    for address in [
        "https://evil.example/tus/abc",
        "https://evilcloudflarestream.com/abc",
        "http://upload.cloudflarestream.com/abc",
        "https://upload.cloudflarestream.com@evil.example/abc",
    ] {
        let place = [("location", address), ("stream-media-id", "v1")];
        let (host, ..) = with([answer_with(201, &place, "")]);
        let made = block_on(host.make_place(&upload()));
        assert!(matches!(made, Written::Maybe(_)), "{address}");
    }
}

#[test]
fn what_stream_says_of_a_video_is_read() {
    let states = [
        (
            r#""readyToStream": false, "duration": -1, "status": { "state": "pendingupload" }"#,
            (HostedState::Waiting, 0, None),
        ),
        (
            r#""readyToStream": false, "duration": -1,
               "status": { "state": "inprogress", "pctComplete": "39.900000" }"#,
            (HostedState::Working, 39, None),
        ),
        (
            r#""readyToStream": true, "duration": 5400.7,
               "status": { "state": "ready", "pctComplete": "100.000000" }"#,
            (HostedState::Ready, 100, Some(5_400)),
        ),
        (
            r#""readyToStream": false, "duration": -1, "status": { "state": "error" }"#,
            (HostedState::Failed, 0, None),
        ),
    ];
    for (more, expected) in states {
        let body = format!(r#"{{ "success": true, "result": {} }}"#, video(more));
        let (host, http, _) = with([answer(200, &body)]);
        let seen = block_on(host.look("v1")).unwrap();
        assert_eq!((seen.state, seen.percent, seen.seconds), expected);
        assert_eq!(
            seen.player.as_deref(),
            Some("customer-a1.cloudflarestream.com")
        );
        assert_eq!((seen.name.as_str(), seen.is_locked), ("Flow", false));
        assert_eq!(seen.company, None);
        assert_eq!(http.sent()[0].0.url.as_str(), format!("{STREAM}/v1"));
    }
}

#[test]
fn all_videos_come_with_whose_they_are() {
    let first = video(r#""creator": "com_1", "requireSignedURLs": true"#);
    let second = video(r#""creator": """#);
    let (host, ..) = with([answer(
        200,
        &format!(r#"{{ "result": [{first},{second}] }}"#),
    )]);
    let all = block_on(host.all()).unwrap();
    assert_eq!(all[0].company.as_deref(), Some("com_1"));
    assert!(all[0].is_locked);
    assert_eq!(all[1].company, None);
}

#[test]
fn a_video_counts_as_locked_only_when_stream_says_so() {
    let locked = format!(
        r#"{{ "result": {} }}"#,
        video(r#""requireSignedURLs": true"#)
    );
    let open = format!(
        r#"{{ "result": {} }}"#,
        video(r#""requireSignedURLs": false"#)
    );
    let (host, http, _) = with([answer(200, &locked), answer(200, &open)]);
    assert_eq!(block_on(host.lock("v1")), Written::Done(()));
    assert!(matches!(block_on(host.lock("v1")), Written::Not(_)));
    let body = http.sent()[0].0.body.clone().unwrap().bytes;
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["requireSignedURLs"], true);
}

#[test]
fn the_room_left_is_what_is_not_used() {
    let said = |used: &str, limit: &str| {
        let result =
            format!(r#"{{ "totalStorageMinutes": {used}, "totalStorageMinutesLimit": {limit} }}"#);
        let (host, ..) = with([answer(200, &format!(r#"{{ "result": {result} }}"#))]);
        block_on(host.minutes_left()).unwrap()
    };
    assert_eq!(said("81.5", "1000"), Some(918));
    assert_eq!(said("1200", "1000"), Some(0));
    assert_eq!(said("12", "null"), None);
}

#[test]
fn those_who_watch_at_the_same_time_share_a_pass() {
    let pass = |text: &str| answer(200, &format!(r#"{{ "result": {{ "token": "{text}" }} }}"#));
    let (host, http, clock) = with([pass("a.b-c_1"), pass("a.b-c_2"), pass("no/good")]);
    let two_hours = |now: Timestamp| now.saturating_add(SignedDuration::from_hours(2)).unwrap();
    let ask = || block_on(host.pass("v1", two_hours(clock.now())));
    assert_eq!(ask().unwrap().reveal(), "a.b-c_1");
    clock.pass(SignedDuration::from_mins(29));
    assert_eq!(ask().unwrap().reveal(), "a.b-c_1");
    clock.pass(SignedDuration::from_mins(2));
    assert_eq!(ask().unwrap().reveal(), "a.b-c_2");
    assert_eq!(http.sent().len(), 2);
    let body = http.sent()[0].0.body.clone().unwrap().bytes;
    // 17:30, half an hour after what was asked.
    assert_eq!(body, br#"{"exp":1799170200}"#);
    let other = block_on(host.pass("v2", clock.now()));
    assert_eq!(other.unwrap_err().kind, FaultKind::ChangedFormat);
}

#[test]
fn a_video_that_is_gone_is_removed() {
    let gone = r#"{ "success": false, "errors": [{ "code": 10003 }] }"#;
    let (host, ..) = with([answer(200, ""), answer(404, gone), answer(403, gone)]);
    assert_eq!(block_on(host.remove("v1")), Written::Done(()));
    assert_eq!(block_on(host.remove("v1")), Written::Done(()));
    let Written::Not(fault) = block_on(host.remove("v1")) else {
        panic!("it was refused");
    };
    assert_eq!(fault.kind, FaultKind::SignIn);
    assert_eq!(fault.code.unwrap().as_str(), "10003");
}
