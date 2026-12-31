use std::rc::Rc;

use futures_executor::block_on;
use openmind_ports::ambient::Clock;
use openmind_ports::moving::OldRefusal;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer, answer_with};

use super::*;

fn world(replies: impl IntoIterator<Item = Reply>) -> (MoveClient, Rc<ScriptedHttp>, Rc<SetClock>) {
    let clock = Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let outside = Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock.clone(),
        entropy: Rc::new(SameByte(1)),
        watch: Rc::new(Reports::default()),
    };
    let side = MoveSide::new(outside);
    let client = side.at_client("https://old.example.com", &Secret::new("claim".to_owned()));
    (client, http, clock)
}

#[test]
fn our_problem_is_a_refusal_and_another_404_is_a_fault() {
    let body = r#"{"code":"wrong_moment","status":409,"params":{"reason":"too_late"},"reference":"ref_x"}"#;
    let (client, _, _) = world([answer(409, body)]);
    assert_eq!(
        block_on(client.state()),
        Err(OldFault::Refused(
            OldRefusal::read("wrong_moment.too_late").unwrap()
        ))
    );

    let (client, _, _) = world([answer(404, "<html>not here</html>")]);
    match block_on(client.state()) {
        Err(OldFault::Service(fault)) => assert_eq!(fault.kind, FaultKind::NotFound),
        other => panic!("{other:?}"),
    }
}

#[test]
fn too_many_is_a_fault_that_waits_and_is_tried_again() {
    let taken = r#"{"state":"taken","made_by":null,"made_at":null,"email_to":null,"email_from":null,"locale":null,"taken_by":null,"taken_at":null,"ends_at":null,"release":null,"migrations":0,"root_key_name":null,"stop":null,"newest_backup":null,"is_backing_up":false,"passkey_only_people":[],"heard_live":false,"settings_at_cloudflare":[]}"#;
    let (client, http, clock) = world([
        answer_with(429, &[("retry-after", "3")], "{}"),
        answer(200, taken),
    ]);
    assert!(block_on(client.state()).is_ok());
    assert_eq!(http.sent().len(), 2);
    let start = "2027-01-05T15:00:00Z".parse::<jiff::Timestamp>().unwrap();
    assert_eq!(clock.now().as_second(), start.as_second() + 3);
}

#[test]
fn an_object_keeps_its_bytes_and_etag_before_the_limit() {
    let body = "picture";
    let (client, http, _) = world([answer_with(200, &[("etag", "e-7")], body)]);
    let found = block_on(client.object("media/a.jpg")).unwrap();
    assert_eq!(found.bytes, body.as_bytes());
    assert_eq!(found.etag, "e-7");
    let (request, _) = http.sent().remove(0);
    assert_eq!(
        request.url.as_str(),
        "https://old.example.com/api/move/object?name=media%2Fa.jpg"
    );
    let auth = request
        .headers
        .iter()
        .find(|(name, _)| *name == "authorization")
        .map(|(_, value)| value.reveal().to_owned());
    assert_eq!(auth.as_deref(), Some("Bearer claim"));
}

#[test]
fn let_go_names_the_stop_number() {
    let (client, http, _) = world([answer(200, "{}")]);
    block_on(client.let_go("stop-1")).unwrap();
    let (request, _) = http.sent().remove(0);
    assert_eq!(
        request.url.as_str(),
        "https://old.example.com/api/move/let-go"
    );
    let body = request.body.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body.bytes).unwrap();
    assert_eq!(json, serde_json::json!({ "number": "stop-1" }));
}
