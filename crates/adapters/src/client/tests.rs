use futures_executor::block_on;
use openmind_ports::http::{Method, Url};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer, answer_with};
use serde::Deserialize;

use super::*;

const STEP: Step = Step("test.step");

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Thing {
    id: u32,
}

struct World {
    clock: Rc<SetClock>,
    http: Rc<ScriptedHttp>,
    reports: Rc<Reports>,
    client: ServiceClient,
}

fn world(replies: impl IntoIterator<Item = Reply>) -> World {
    let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
    let http = Rc::new(ScriptedHttp::new(clock.clone(), replies));
    let reports = Rc::new(Reports::default());
    let outside = Outside {
        http: http.clone(),
        clock: clock.clone(),
        pause: clock.clone(),
        entropy: Rc::new(SameByte(1)),
        watch: reports.clone(),
    };
    let profile = Profile {
        read_code: |answer| SafeCode::read(answer.header("x-code")?),
        ..Profile::of(Service::Stripe)
    };
    World {
        clock,
        http,
        reports,
        client: ServiceClient::new(outside, profile),
    }
}

fn request(method: Method) -> Request {
    Request::new(method, Url::parse("https://api.example.com").unwrap())
}

impl World {
    fn read(&self) -> Result<Thing, ServiceFault> {
        block_on(self.client.read(STEP, request(Method::Get)))
    }

    fn write(&self, resend: Resend) -> Written<Thing> {
        block_on(self.client.write(STEP, request(Method::Post), resend))
    }

    fn sent(&self) -> usize {
        self.http.sent().len()
    }

    fn seconds(&self) -> i64 {
        self.clock.now().as_second()
    }
}

fn with_key() -> Resend {
    Resend::WithKey(IdempotencyKey("key-1".into()))
}

fn kind<T: std::fmt::Debug>(written: Written<T>) -> (&'static str, Option<FaultKind>) {
    match written {
        Written::Done(_) => ("done", None),
        Written::Maybe(fault) => ("maybe", Some(fault.kind)),
        Written::Not(fault) => ("not", Some(fault.kind)),
    }
}

const GOOD: &str = r#"{"id":7,"more":true}"#;

#[test]
fn a_read_tries_again_when_the_provider_is_down_or_busy() {
    let world = world([
        Err(NoAnswer::ConnectionLost),
        answer(429, ""),
        answer(200, GOOD),
    ]);
    assert_eq!(world.read(), Ok(Thing { id: 7 }));
    assert_eq!(world.sent(), 3);
}

#[test]
fn a_read_stops_after_its_tries_and_at_a_clear_no() {
    let down = world([
        answer(503, ""),
        answer(503, ""),
        answer(503, ""),
        answer(200, GOOD),
    ]);
    assert_eq!(down.read().unwrap_err().kind, FaultKind::Down);
    assert_eq!(down.sent(), 3);
    for (status, wanted) in [
        (400, FaultKind::Refused),
        (401, FaultKind::SignIn),
        (403, FaultKind::SignIn),
        (404, FaultKind::NotFound),
        (302, FaultKind::ChangedFormat),
    ] {
        let world = world([answer(status, ""), answer(200, GOOD)]);
        let fault = world.read().unwrap_err();
        assert_eq!((fault.kind, fault.status), (wanted, Some(status)));
        assert_eq!(world.sent(), 1, "{status}");
    }
}

#[test]
fn a_read_waits_as_long_as_it_is_told_but_not_for_ever() {
    let short = world([
        answer_with(429, &[("retry-after", "12")], ""),
        answer(200, GOOD),
    ]);
    assert!(short.read().is_ok());
    assert_eq!(short.seconds(), 12);

    let date = "Thu, 01 Jan 1970 00:00:20 GMT";
    let dated = world([
        answer_with(503, &[("retry-after", date)], ""),
        answer(200, GOOD),
    ]);
    assert!(dated.read().is_ok());
    assert_eq!(dated.seconds(), 20);

    let long = world([answer_with(429, &[("retry-after", "3600")], "")]);
    let fault = long.read().unwrap_err();
    assert_eq!(fault.retry_after, Some(SignedDuration::from_secs(3600)));
    assert_eq!((long.sent(), long.seconds()), (1, 0));
}

#[test]
fn all_tries_together_keep_to_the_total_deadline() {
    let world = world([
        Err(NoAnswer::TimedOut),
        Err(NoAnswer::TimedOut),
        Err(NoAnswer::TimedOut),
    ]);
    assert_eq!(world.read().unwrap_err().kind, FaultKind::Down);
    assert_eq!(world.seconds(), 25);
    let deadlines = world.http.sent();
    assert!(deadlines[2].1.deadline < SignedDuration::from_secs(5));
}

#[test]
fn a_write_that_must_not_be_repeated_is_sent_once() {
    for (reply, wanted) in [
        (answer(200, GOOD), ("done", None)),
        (Err(NoAnswer::TimedOut), ("maybe", Some(FaultKind::Down))),
        (
            Err(NoAnswer::ConnectionLost),
            ("maybe", Some(FaultKind::Down)),
        ),
        (answer(500, ""), ("maybe", Some(FaultKind::Down))),
        (answer(200, "{}"), ("maybe", Some(FaultKind::ChangedFormat))),
        (
            Err(NoAnswer::TooLarge { status: 200 }),
            ("maybe", Some(FaultKind::ChangedFormat)),
        ),
        (answer(429, ""), ("not", Some(FaultKind::RateLimited))),
        (answer(402, ""), ("not", Some(FaultKind::Refused))),
    ] {
        let world = world([reply, answer(200, GOOD)]);
        assert_eq!(kind(world.write(Resend::Never)), wanted);
        assert_eq!(world.sent(), 1);
    }
}

#[test]
fn a_write_with_a_key_is_repeated_with_the_same_key() {
    let world = world([Err(NoAnswer::TimedOut), answer(200, GOOD)]);
    assert_eq!(world.write(with_key()), Written::Done(Thing { id: 7 }));
    let key = HeaderText::Plain("key-1".into());
    for (request, _) in world.http.sent() {
        assert_eq!(request.headers, [("idempotency-key", key.clone())]);
    }
    assert_eq!(world.sent(), 2);
}

#[test]
fn a_refusal_after_a_lost_answer_is_still_a_maybe() {
    let world = world([Err(NoAnswer::ConnectionLost), answer(401, "")]);
    let written = world.write(Resend::SameResult);
    assert_eq!(kind(written), ("maybe", Some(FaultKind::SignIn)));
}

#[test]
fn an_empty_answer_is_fine_only_where_nothing_was_expected() {
    let empty = world([answer(204, "")]);
    let written = block_on(
        empty
            .client
            .write::<()>(STEP, request(Method::Delete), Resend::Never),
    );
    assert_eq!(written, Written::Done(()));
    let missing = world([answer(200, "")]);
    assert_eq!(missing.read().unwrap_err().kind, FaultKind::ChangedFormat);
}

#[test]
fn every_call_is_reported_with_the_providers_code_kept() {
    let world = world([
        answer(503, ""),
        answer_with(400, &[("x-code", "card_declined")], "Ana's card"),
    ]);
    let fault = world.read().unwrap_err();
    assert_eq!(
        fault.to_string(),
        "Stripe test.step: Refused 400 card_declined"
    );
    let reports = world.reports.0.borrow();
    assert_eq!(reports.len(), 1);
    assert_eq!(
        (reports[0].tries, reports[0].fault),
        (2, Some(FaultKind::Refused))
    );
}

#[test]
fn a_write_that_was_not_taken_can_go_again_but_not_one_whose_answer_got_lost() {
    let busy = world([answer(429, ""), answer(200, GOOD)]);
    assert_eq!(kind(busy.write(Resend::OnlyIfBusy)), ("done", None));
    assert_eq!(busy.sent(), 2);
    let lost = world([answer(429, ""), answer(503, ""), answer(200, GOOD)]);
    let wanted = ("maybe", Some(FaultKind::Down));
    assert_eq!(kind(lost.write(Resend::OnlyIfBusy)), wanted);
    assert_eq!(lost.sent(), 2);
}
