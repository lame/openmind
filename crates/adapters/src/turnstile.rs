//! Cloudflare Turnstile, which says whether an answer of its widget is a person's.
//!
//! Its answers to the public test keys were as this reads them. No widget of one's own was tried yet:
//! docs/design/13-open-points.md.

use async_trait::async_trait;
use jiff::SignedDuration;
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, Method, Request, Url};
use openmind_ports::robots::RobotChecks;
use openmind_ports::service::{FaultKind, SafeCode, Service, ServiceFault, Step};
use serde::{Deserialize, Serialize};

use crate::client::{Outside, Profile, ServiceClient, kind_of};

const VERIFY: Step = Step("turnstile.verify");
const ADDRESS: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
/// As `web/src/platform/robot-check.ts` calls it.
const PAYING: &str = "pay";
/// Codes that speak about the answer, and not about our settings.
const BAD_ANSWER: [&str; 3] = [
    "invalid-input-response",
    "missing-input-response",
    "timeout-or-duplicate",
];

#[derive(Clone, Debug)]
pub struct Turnstile(ServiceClient);

#[derive(Serialize)]
struct Asked<'a> {
    secret: &'a str,
    response: &'a str,
}

#[derive(Deserialize)]
struct Verified {
    success: bool,
    #[serde(rename = "error-codes", default)]
    codes: Vec<String>,
    /// What our page said the widget is for.
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Default, Deserialize)]
struct Metadata {
    /// Cloudflare's public test keys, whose answers name no action.
    #[serde(default)]
    result_with_testing_key: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Robot,
    Fault,
}

impl Verified {
    /// The same widget may stand on another page too, and an answer from there pays nothing.
    fn is_for_paying(&self) -> bool {
        self.metadata.result_with_testing_key || self.action.as_deref() == Some(PAYING)
    }
}

/// What the codes of a no say.
fn verdict(codes: &[String]) -> Verdict {
    if !codes.is_empty() && codes.iter().all(|code| BAD_ANSWER.contains(&code.as_str())) {
        Verdict::Robot
    } else {
        Verdict::Fault
    }
}

/// The first code that is not about the answer, which is the one that went wrong.
fn reason(codes: &[String]) -> Option<&str> {
    codes
        .iter()
        .find(|code| !BAD_ANSWER.contains(&code.as_str()))
        .map(String::as_str)
}

fn kind_for(code: &str) -> FaultKind {
    match code {
        "invalid-input-secret" | "missing-input-secret" => FaultKind::SignIn,
        "internal-error" => FaultKind::Down,
        _ => FaultKind::ChangedFormat,
    }
}

fn changed() -> ServiceFault {
    ServiceFault {
        service: Service::Turnstile,
        step: VERIFY,
        kind: FaultKind::ChangedFormat,
        status: None,
        code: None,
        retry_after: None,
    }
}

fn fault(answer: &Answer, code: Option<&str>) -> ServiceFault {
    ServiceFault {
        service: Service::Turnstile,
        step: VERIFY,
        kind: code.map_or(FaultKind::ChangedFormat, kind_for),
        status: Some(answer.status),
        code: code.and_then(SafeCode::read),
        retry_after: None,
    }
}

fn read_verified(answer: &Answer) -> Option<Verified> {
    serde_json::from_slice(&answer.body).ok()
}

/// Some codes come with status 400 too, so the body decides what kind of no it is.
fn kind(answer: &Answer) -> FaultKind {
    if answer.status != 400 {
        return kind_of(answer.status);
    }
    let Some(verified) = read_verified(answer) else {
        return FaultKind::ChangedFormat;
    };
    if verified.success {
        return FaultKind::ChangedFormat;
    }
    match verdict(&verified.codes) {
        Verdict::Robot => FaultKind::Refused,
        Verdict::Fault => reason(&verified.codes).map_or(FaultKind::ChangedFormat, kind_for),
    }
}

fn code(answer: &Answer) -> Option<SafeCode> {
    if answer.status != 400 {
        return None;
    }
    let verified = read_verified(answer)?;
    reason(&verified.codes).and_then(SafeCode::read)
}

fn judged(answer: &Answer, verified: Verified) -> Result<bool, ServiceFault> {
    if verified.success {
        return Ok(verified.is_for_paying());
    }
    let codes = verified.codes;
    match verdict(&codes) {
        Verdict::Robot => Ok(false),
        Verdict::Fault => Err(fault(answer, reason(&codes))),
    }
}

impl Turnstile {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            total_deadline: SignedDuration::from_secs(10),
            tries: 1,
            max_answer_bytes: 20_000,
            read_kind: kind,
            read_code: code,
            ..Profile::of(Service::Turnstile)
        };
        Self(ServiceClient::new(outside, profile))
    }
}

#[async_trait(?Send)]
impl RobotChecks for Turnstile {
    async fn is_person(&self, secret: &Secret, answer: &Secret) -> Result<bool, ServiceFault> {
        let asked = Asked {
            secret: secret.reveal(),
            response: answer.reveal(),
        };
        // The address of the visitor is not sent: it is personal data and Cloudflare does not need it.
        let request = Request::new(Method::Post, Url::fixed(ADDRESS))
            .json(&asked)
            .map_err(|_| changed())?;
        match self.0.read_with(VERIFY, request, judged).await {
            // Cloudflare gives a no about the answer with status 400 too.
            Err(fault) if fault.status == Some(400) && fault.kind == FaultKind::Refused => {
                Ok(false)
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_executor::block_on;
    use jiff::Timestamp;
    use openmind_ports::http::NoAnswer;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

    use super::*;

    struct World {
        turnstile: Turnstile,
        http: Rc<ScriptedHttp>,
        reports: Rc<Reports>,
    }

    fn world(replies: impl IntoIterator<Item = Reply>) -> World {
        let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
        let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
        let reports = Rc::new(Reports::default());
        let outside = Outside {
            http: Rc::<ScriptedHttp>::clone(&http),
            clock: Rc::<SetClock>::clone(&clock),
            pause: clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::<Reports>::clone(&reports),
        };
        World {
            turnstile: Turnstile::new(outside),
            http,
            reports,
        }
    }

    fn secret(text: &str) -> Secret {
        Secret::new(text.to_owned())
    }

    fn ask(world: &World, answer: &str) -> Result<bool, ServiceFault> {
        block_on(
            world
                .turnstile
                .is_person(&secret("our-secret"), &secret(answer)),
        )
    }

    #[test]
    fn it_believes_a_yes_and_the_three_codes_about_the_answer() {
        for (body, wanted) in [
            (r#"{"success":true,"action":"pay"}"#, true),
            (r#"{"success":true,"error-codes":[],"action":"pay"}"#, true),
            (
                r#"{"success":true,"metadata":{"result_with_testing_key":true}}"#,
                true,
            ),
            (r#"{"success":true,"action":"contact"}"#, false),
            (r#"{"success":true,"action":""}"#, false),
            (r#"{"success":true}"#, false),
            (
                r#"{"success":false,"error-codes":["invalid-input-response"]}"#,
                false,
            ),
            (
                r#"{"success":false,"error-codes":["missing-input-response"]}"#,
                false,
            ),
            (
                r#"{"success":false,"error-codes":["timeout-or-duplicate"]}"#,
                false,
            ),
            (
                r#"{"success":false,"error-codes":["timeout-or-duplicate","invalid-input-response"]}"#,
                false,
            ),
        ] {
            let world = world([answer(200, body)]);
            assert_eq!(ask(&world, "an-answer"), Ok(wanted), "{body}");
            assert_eq!(world.http.sent().len(), 1);
        }
    }

    #[test]
    fn the_codes_about_the_answer_are_a_no_with_either_status() {
        let body = r#"{"success":false,"error-codes":["invalid-input-response"]}"#;
        for status in [200, 400] {
            let world = world([answer(status, body)]);
            assert_eq!(ask(&world, "an-answer"), Ok(false), "{status}");
        }
    }

    #[test]
    fn a_wrong_secret_is_a_fault_at_sign_in() {
        let body = r#"{"success":false,"error-codes":["invalid-input-secret"]}"#;
        for status in [200, 400] {
            let world = world([answer(status, body)]);
            let fault = ask(&world, "an-answer").unwrap_err();
            assert_eq!(
                (fault.kind, fault.status),
                (FaultKind::SignIn, Some(status)),
                "{status}"
            );
            assert_eq!(
                fault.code.as_ref().map(SafeCode::as_str),
                Some("invalid-input-secret")
            );
            let reports = world.reports.0.borrow();
            assert_eq!(reports.len(), 1);
            assert_eq!(reports[0].fault, Some(FaultKind::SignIn));
        }
    }

    #[test]
    fn other_codes_are_faults_that_say_which() {
        for (status, code, kind) in [
            (200, "missing-input-secret", FaultKind::SignIn),
            (200, "internal-error", FaultKind::Down),
            (400, "internal-error", FaultKind::Down),
            (200, "bad-request", FaultKind::ChangedFormat),
            (200, "something-new", FaultKind::ChangedFormat),
        ] {
            let body = format!(r#"{{"success":false,"error-codes":["{code}"]}}"#);
            let world = world([answer(status, &body)]);
            let fault = ask(&world, "an-answer").unwrap_err();
            assert_eq!(
                (fault.kind, fault.code.as_ref().map(SafeCode::as_str)),
                (kind, Some(code)),
                "{code} {status}"
            );
        }
    }

    #[test]
    fn a_no_without_a_code_is_a_fault_we_do_not_know() {
        for body in [
            r#"{"success":false}"#,
            r#"{"success":false,"error-codes":[]}"#,
        ] {
            let world = world([answer(200, body)]);
            let fault = ask(&world, "an-answer").unwrap_err();
            assert_eq!(
                (fault.kind, fault.code),
                (FaultKind::ChangedFormat, None),
                "{body}"
            );
        }
    }

    #[test]
    fn an_empty_answer_is_no_answer() {
        let world = world([answer(200, "")]);
        let fault = ask(&world, "an-answer").unwrap_err();
        assert_eq!(fault.kind, FaultKind::ChangedFormat);
    }

    #[test]
    fn a_lost_connection_is_a_fault_and_is_not_tried_again() {
        let world = world([
            Err(NoAnswer::ConnectionLost),
            answer(200, r#"{"success":true}"#),
        ]);
        let fault = ask(&world, "an-answer").unwrap_err();
        assert_eq!(fault.kind, FaultKind::Down);
        assert_eq!(world.http.sent().len(), 1);
    }

    #[test]
    fn the_request_carries_the_secret_and_the_answer_only() {
        let world = world([answer(200, r#"{"success":true,"action":"pay"}"#)]);
        assert_eq!(ask(&world, "an-answer"), Ok(true));
        let sent = world.http.sent();
        assert_eq!(sent.len(), 1);
        let request = &sent[0].0;
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.url.as_str(), ADDRESS);
        let body = request.body.as_ref().unwrap();
        assert_eq!(body.content_type, "application/json");
        let sent: serde_json::Value = serde_json::from_slice(&body.bytes).unwrap();
        assert_eq!(
            sent,
            serde_json::json!({"secret": "our-secret", "response": "an-answer"})
        );
    }

    #[test]
    fn debug_prints_nothing_of_the_secret() {
        let world = world([]);
        let printed = format!("{:?}", world.turnstile);
        assert!(!printed.contains("our-secret"));
    }
}
