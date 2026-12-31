use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::consent::{Agreed, Consent, ConsentState, Evidence};
use openmind_core::id::Id;
use openmind_ports::http::NoAnswer;
use openmind_ports::service::IdempotencyKey;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

use super::*;

const TAKEN: &str = r#"{ "id": "49a3999c-0ce1-4ea6-ab68-afcd6dc2e794" }"#;

fn send(replies: impl IntoIterator<Item = Reply>) -> (Written<()>, Rc<ScriptedHttp>) {
    send_with(replies, None)
}

fn send_with(
    replies: impl IntoIterator<Item = Reply>,
    html: Option<&str>,
) -> (Written<()>, Rc<ScriptedHttp>) {
    let clock = Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let outside = Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock,
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    };
    let account = ResendAccount {
        key: Secret::new("re_example".to_owned()),
        from: "Studio <news@studio.example>".to_owned(),
    };
    let yes = Consent {
        state: ConsentState::Granted,
        evidence: Evidence::Settings,
        at: "2027-01-01T00:00:00Z".parse().unwrap(),
    };
    let message = MarketingMessage {
        agreed: Agreed::read(Id::example(1), Some(&yes)).unwrap(),
        to: "ana@example.com".parse().unwrap(),
        subject: "News".to_owned(),
        text: "Hi Ana".to_owned(),
        html: html.map(str::to_owned),
        stop_at: "https://studio.example/u/x".to_owned(),
        once: IdempotencyKey("cmp_1/per_1".to_owned()),
    };
    let written = block_on(Resend::new(outside, account).send(&message));
    (written, http)
}

fn fault(written: &Written<()>) -> Option<FaultKind> {
    match written {
        Written::Done(()) => None,
        Written::Maybe(fault) | Written::Not(fault) => Some(fault.kind),
    }
}

#[test]
fn it_carries_the_words_the_key_and_a_way_out() {
    let (written, http) = send([answer(200, TAKEN)]);
    assert_eq!(written, Written::Done(()));
    let (request, _) = http.sent().remove(0);
    assert_eq!(request.url.as_str(), "https://api.resend.com/emails");
    let header = |name: &str| {
        let mut found = request.headers.iter().filter(|(other, _)| *other == name);
        found.next().map(|(_, text)| text.reveal().to_owned())
    };
    assert_eq!(header("authorization").unwrap(), "Bearer re_example");
    assert_eq!(header("idempotency-key").unwrap(), "cmp_1/per_1");
    let body = request.body.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body.bytes).unwrap();
    let wanted = serde_json::json!({
        "from": "Studio <news@studio.example>",
        "to": ["ana@example.com"],
        "subject": "News",
        "text": "Hi Ana",
        "headers": {
            "List-Unsubscribe": "<https://studio.example/u/x>",
            "List-Unsubscribe-Post": "List-Unsubscribe=One-Click",
        },
    });
    assert_eq!(body, wanted);
}

#[test]
fn it_carries_the_page_with_pictures_beside_the_words() {
    let (written, http) = send_with([answer(200, TAKEN)], Some("<p>Hi Ana</p>"));
    assert_eq!(written, Written::Done(()));
    let (request, _) = http.sent().remove(0);
    let body = request.body.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body.bytes).unwrap();
    assert_eq!(body["text"], "Hi Ana");
    assert_eq!(body["html"], "<p>Hi Ana</p>");
}

#[test]
fn a_lost_answer_is_asked_for_again_with_the_same_key() {
    let (written, http) = send([Err(NoAnswer::ConnectionLost), answer(200, TAKEN)]);
    assert_eq!(written, Written::Done(()));
    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].0, sent[1].0);
}

#[test]
fn it_tells_what_is_wrong_with_one_email_from_what_stops_them_all() {
    let says = |name: &str| format!(r#"{{ "statusCode": 1, "name": "{name}", "message": "x" }}"#);
    for (status, name, wanted) in [
        (422, "validation_error", FaultKind::Refused),
        (409, "invalid_idempotent_request", FaultKind::Refused),
        (
            409,
            "concurrent_idempotent_requests",
            FaultKind::RateLimited,
        ),
        (429, "daily_quota_exceeded", FaultKind::RateLimited),
        (401, "restricted_api_key", FaultKind::SignIn),
        (500, "internal_server_error", FaultKind::Down),
    ] {
        let replies = [(); 3].map(|()| answer(status, &says(name)));
        assert_eq!(fault(&send(replies).0), Some(wanted), "{name}");
    }
}
