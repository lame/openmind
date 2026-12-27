//! The studio's own websites and their hosts. Each has an address of its own, and they agree on
//! nothing but the status of an answer.

use async_trait::async_trait;
use openmind_core::site::CalledAddress;
use openmind_ports::http::{Body, Method, Request, Url};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use openmind_ports::websites::Websites;
use serde::de::IgnoredAny;

use crate::client::{Outside, Profile, ServiceClient};

const BUILD: Step = Step("websites.start_build");
/// Nobody reads the answer.
const LONGEST_ANSWER: usize = 100_000;

#[derive(Clone, Debug)]
pub struct CalledWebsites(ServiceClient);

impl CalledWebsites {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            max_answer_bytes: LONGEST_ANSWER,
            ..Profile::of(Service::Webhook)
        };
        Self(ServiceClient::new(outside, profile))
    }
}

#[async_trait(?Send)]
impl Websites for CalledWebsites {
    async fn start_build(&self, at: &CalledAddress) -> Written<()> {
        let Some(url) = Url::parse(at.as_str()) else {
            return Written::Not(ServiceFault {
                service: Service::Webhook,
                step: BUILD,
                kind: FaultKind::Refused,
                status: None,
                code: None,
                retry_after: None,
            });
        };
        let request = Request {
            body: Some(Body {
                content_type: "application/json",
                bytes: b"{}".to_vec(),
            }),
            ..Request::new(Method::Post, url)
        };
        let sent = self
            .0
            .write::<IgnoredAny>(BUILD, request, Resend::SameResult);
        match sent.await {
            Written::Done(_) => Written::Done(()),
            // It said yes in words that are no JSON.
            Written::Maybe(fault) if is_yes(&fault) => Written::Done(()),
            // Another address is never followed, so asking again won't help.
            Written::Maybe(fault) if fault.kind == FaultKind::ChangedFormat => Written::Not(fault),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}

fn is_yes(fault: &ServiceFault) -> bool {
    fault
        .status
        .is_some_and(|status| (200..300).contains(&status))
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_executor::block_on;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reports, SameByte, ScriptedHttp, answer, answer_with};

    use super::*;

    fn asks(reply: openmind_testkit::http::Reply) -> (Written<()>, String) {
        let clock = Rc::new(SetClock::at("2027-01-05T14:00:00Z".parse().unwrap()));
        let http = Rc::new(ScriptedHttp::new(Rc::<SetClock>::clone(&clock), [reply]));
        let websites = CalledWebsites::new(Outside {
            http: Rc::<ScriptedHttp>::clone(&http),
            clock: Rc::<SetClock>::clone(&clock),
            pause: clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::new(Reports::default()),
        });
        let address = "https://api.example.com/hooks/a1".parse().unwrap();
        let went = block_on(websites.start_build(&address));
        let sent = http.sent();
        (went, sent[0].0.url.as_str().to_owned())
    }

    #[test]
    fn any_success_is_a_yes_whatever_it_says() {
        for body in ["", "OK", r#"{"id":"1"}"#] {
            let (went, address) = asks(answer(201, body));
            assert_eq!(went, Written::Done(()), "{body}");
            assert_eq!(address, "https://api.example.com/hooks/a1");
        }
    }

    #[test]
    fn it_never_goes_on_to_another_address() {
        let there = [("location", "https://other.example.com")];
        let (went, _) = asks(answer_with(302, &there, ""));
        assert!(matches!(went, Written::Not(fault) if fault.kind == FaultKind::ChangedFormat));
        assert!(matches!(asks(answer(404, "")).0, Written::Not(_)));
    }
}
