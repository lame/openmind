use futures_executor::block_on;
use openmind_ports::http::NoAnswer;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

use super::*;

const OURS: &str = "https://studio.example/hooks/texts/mer_1.x";
const NONE: &str = r#"{ "compliance": [], "meta": { "key": "compliance" } }"#;
const TAKEN: &str = r#"{ "sid": "SM0a", "status": "accepted" }"#;

fn sid(kind: &str) -> String {
    format!("{kind}{}", "0a".repeat(16))
}

fn with(
    replies: impl IntoIterator<Item = Reply>,
) -> (Rc<dyn TextAccount>, Rc<ScriptedHttp>, Rc<Reports>) {
    let clock = Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let watch = Rc::new(Reports::default());
    let accounts = TwilioAccounts::new(Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock,
        entropy: Rc::new(SameByte(0)),
        watch: Rc::<Reports>::clone(&watch),
    });
    let secret = Secret::new("s3cret".repeat(4));
    let keys = TextKeys::read(&sid("AC"), (&sid("SK"), &secret), &sid("MG"));
    (accounts.open(keys.unwrap()), http, watch)
}

fn numbers(address: &str, own: bool) -> Reply {
    let text = format!(
        r#"{{ "inbound_request_url": {address}, "use_inbound_webhook_on_number": {own} }}"#
    );
    answer(200, &text)
}

fn campaigns(states: &[&str]) -> Reply {
    let all: Vec<_> = states
        .iter()
        .map(|state| format!(r#"{{ "campaign_status": "{state}" }}"#))
        .collect();
    answer(200, &format!(r#"{{ "compliance": [{}] }}"#, all.join(",")))
}

fn body(request: &Request) -> String {
    let body = request.body.as_ref().unwrap();
    String::from_utf8(body.bytes.clone()).unwrap()
}

fn text() -> OutgoingText {
    OutgoingText {
        to: "+13055550123".parse().unwrap(),
        text: "Studio: See you at 6 & bring a mat".to_owned(),
    }
}

#[test]
fn a_text_goes_out_of_the_service_of_the_studio() {
    let (account, http, _) = with([answer(201, TAKEN)]);
    let id = "SM0a".to_owned();
    assert_eq!(
        block_on(account.send(&text())),
        Written::Done(TextTaken { id })
    );
    let (request, _) = http.sent().remove(0);
    let url = format!(
        "https://api.twilio.com/2010-04-01/Accounts/{}/Messages.json",
        sid("AC")
    );
    assert_eq!(request.url.as_str(), url);
    let pair = format!("{}:{}", sid("SK"), "s3cret".repeat(4));
    let (name, basic) = &request.headers[0];
    assert_eq!(*name, "authorization");
    assert_eq!(basic.reveal(), format!("Basic {}", STANDARD.encode(pair)));
    let form = format!("To=%2B13055550123&MessagingServiceSid={}&Body=", sid("MG"));
    let body = body(&request);
    assert!(body.starts_with(&form), "{body}");
    assert!(body.contains("%26"), "{body}");
}

#[test]
fn a_text_whose_answer_is_lost_is_never_sent_again() {
    for lost in [
        Err(NoAnswer::ConnectionLost),
        answer(500, "{}"),
        answer(200, "?"),
    ] {
        let (account, http, _) = with([lost]);
        assert!(matches!(block_on(account.send(&text())), Written::Maybe(_)));
        assert_eq!(http.sent().len(), 1);
    }
}

#[test]
fn it_says_why_a_text_was_refused() {
    let stopped = r#"{ "code": 21610, "message": "x", "status": 400 }"#;
    for (status, body, kind, code) in [
        (400, stopped, FaultKind::Refused, Some("21610")),
        (
            403,
            r#"{ "code": 21408 }"#,
            FaultKind::Refused,
            Some("21408"),
        ),
        (
            401,
            r#"{ "code": 20003 }"#,
            FaultKind::SignIn,
            Some("20003"),
        ),
        (429, "busy", FaultKind::RateLimited, None),
    ] {
        let (account, _, _) = with([answer(status, body)]);
        let Written::Not(fault) = block_on(account.send(&text())) else {
            panic!("{status}");
        };
        assert_eq!(fault.kind, kind);
        assert_eq!(fault.code.as_ref().map(SafeCode::as_str), code);
    }
}

#[test]
fn answers_come_to_us_if_nobody_else_gets_them() {
    let ours = format!("\"{OURS}\"");
    for free in ["null", "\"\""] {
        let (account, http, _) = with([
            numbers(free, false),
            campaigns(&["VERIFIED"]),
            numbers(&ours, false),
        ]);
        let seen = block_on(account.look(OURS)).unwrap();
        let registration = Registration::Approved;
        assert_eq!(
            seen,
            AccountSeen {
                registration,
                hears: true
            }
        );
        let sent = http.sent();
        assert_eq!(sent[2].0.method, Method::Post);
        assert!(body(&sent[2].0).starts_with("InboundRequestUrl=https%3A%2F%2Fstudio.example"));
    }
}

#[test]
fn the_address_of_another_program_stays() {
    let ours = format!("\"{OURS}\"");
    for (there, hears) in [
        (numbers("\"https://other.example\"", false), false),
        (numbers(&ours, true), false),
        (numbers(&ours, false), true),
    ] {
        let (account, http, _) = with([there, answer(200, NONE)]);
        let seen = block_on(account.look(OURS)).unwrap();
        assert_eq!((seen.hears, seen.registration), (hears, Registration::None));
        assert!(http.sent().iter().all(|(one, _)| one.method == Method::Get));
    }
}

#[test]
fn an_address_that_cannot_be_set_is_told_and_stops_nothing() {
    let (account, _, _) = with([
        numbers("null", false),
        campaigns(&["FAILED", "IN_PROGRESS"]),
        answer(403, "{}"),
    ]);
    let seen = block_on(account.look(OURS)).unwrap();
    assert_eq!(
        (seen.hears, seen.registration),
        (false, Registration::Waiting)
    );
}

#[test]
fn wrong_keys_and_a_wrong_service_are_told_apart() {
    for (status, kind) in [(401, FaultKind::SignIn), (404, FaultKind::NotFound)] {
        let (account, _, watch) = with([answer(status, "{}")]);
        assert_eq!(block_on(account.look(OURS)).unwrap_err().kind, kind);
        // Nothing that is written down names a number, a key or a word of a text.
        assert!(!format!("{:?}", watch.0.borrow()).contains("0a0a"));
    }
}

#[test]
fn a_service_of_another_account_is_not_taken() {
    let theirs = format!(r#"{{ "account_sid": "{}b" }}"#, "AC0a");
    let (account, http, _) = with([answer(200, &theirs)]);
    let fault = block_on(account.look(OURS)).unwrap_err();
    assert_eq!(
        fault.code.as_ref().map(SafeCode::as_str),
        Some(OTHER_ACCOUNT)
    );
    // Nothing is changed there.
    assert_eq!(http.sent().len(), 1);
}

#[test]
fn a_registration_that_cannot_be_read_stops_nothing() {
    let ours = format!("\"{OURS}\"");
    let (account, _, _) = with([numbers(&ours, false), answer(403, "{}")]);
    let seen = block_on(account.look(OURS)).unwrap();
    assert_eq!(
        (seen.hears, seen.registration),
        (true, Registration::Unknown)
    );
}

#[test]
fn a_message_is_deleted_and_a_bad_id_is_refused() {
    let (account, http, _) = with([
        answer(204, ""),
        answer(404, "{}"),
        Err(NoAnswer::ConnectionLost),
    ]);
    assert_eq!(block_on(account.remove("SM0a")), Written::Done(()));
    let (request, _) = http.sent().remove(0);
    assert_eq!(request.method, Method::Delete);
    let url = format!(
        "https://api.twilio.com/2010-04-01/Accounts/{}/Messages/SM0a.json",
        sid("AC")
    );
    assert_eq!(request.url.as_str(), url);
    let pair = format!("{}:{}", sid("SK"), "s3cret".repeat(4));
    let (name, basic) = &request.headers[0];
    assert_eq!(*name, "authorization");
    assert_eq!(basic.reveal(), format!("Basic {}", STANDARD.encode(pair)));
    assert_eq!(block_on(account.remove("SM0a")), Written::Done(()));
    let lost = block_on(account.remove("SM0a"));
    assert!(matches!(lost, Written::Maybe(fault) if fault.kind == FaultKind::Down));
}

#[test]
fn a_message_id_that_is_not_plain_is_refused_before_asking() {
    let (account, http, _) = with([]);
    for bad in ["", "SM0a/../x", "SM 0", "SM0a?x", "SM0a.json"] {
        let gone = block_on(account.remove(bad));
        assert!(
            matches!(gone, Written::Not(fault) if fault.kind == FaultKind::Refused),
            "{bad}"
        );
    }
    assert_eq!(http.sent().len(), 0);
}
