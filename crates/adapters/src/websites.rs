//! The studio's own websites and their hosts. Each has an address of its own, and they agree on
//! nothing but the status of an answer.

use async_trait::async_trait;
use openmind_core::site::CalledAddress;
use openmind_ports::http::{Body, HeaderText, Method, Request, Url};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use openmind_ports::websites::{SignedCall, Websites, unusable};
use serde::de::IgnoredAny;

use crate::client::{Outside, Profile, ServiceClient};

const BUILD: Step = Step("websites.start_build");
const TELL: Step = Step("websites.tell");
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

impl CalledWebsites {
    /// Only the status counts, because each of them says yes in its own words.
    async fn post(
        &self,
        step: Step,
        at: &CalledAddress,
        (body, signature): (&str, Option<&str>),
        again: Resend,
    ) -> Written<()> {
        let Some(url) = Url::parse(at.as_str()) else {
            return Written::Not(unusable(step));
        };
        let mut request = Request::new(Method::Post, url)
            .header("user-agent", HeaderText::Plain("openmind".to_owned()));
        if let Some(signature) = signature {
            let signature = HeaderText::Plain(signature.to_owned());
            request = request.header("openmind-signature", signature);
        }
        request.body = Some(Body {
            content_type: "application/json".into(),
            bytes: body.as_bytes().to_vec(),
        });
        match self.0.write::<IgnoredAny>(step, request, again).await {
            Written::Done(_) => Written::Done(()),
            // It said yes in words that are no JSON.
            Written::Maybe(fault) if is_yes(&fault) => Written::Done(()),
            // Another address is never followed.
            Written::Maybe(fault) if fault.kind == FaultKind::ChangedFormat => Written::Not(fault),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}

#[async_trait(?Send)]
impl Websites for CalledWebsites {
    async fn start_build(&self, at: &CalledAddress) -> Written<()> {
        self.post(BUILD, at, ("{}", None), Resend::Never).await
    }

    async fn tell(&self, at: &CalledAddress, news: &SignedCall) -> Written<()> {
        let said = (news.body.as_str(), Some(news.signature.as_str()));
        self.post(TELL, at, said, Resend::Never).await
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
    use openmind_ports::http::NoAnswer;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reports, SameByte, ScriptedHttp, answer, answer_with};

    use super::*;

    fn calls(reply: openmind_testkit::http::Reply) -> (CalledWebsites, Rc<ScriptedHttp>) {
        let clock = Rc::new(SetClock::at("2027-01-05T14:00:00Z".parse().unwrap()));
        let http = Rc::new(ScriptedHttp::new(Rc::<SetClock>::clone(&clock), [reply]));
        let websites = CalledWebsites::new(Outside {
            http: Rc::<ScriptedHttp>::clone(&http),
            clock: Rc::<SetClock>::clone(&clock),
            pause: clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::new(Reports::default()),
        });
        (websites, http)
    }

    fn asks(reply: openmind_testkit::http::Reply) -> (Written<()>, String) {
        let (websites, http) = calls(reply);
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
    fn a_long_page_is_a_yes_too() {
        let long = |status| Err(NoAnswer::TooLarge { status });
        assert_eq!(asks(long(200)).0, Written::Done(()));
        assert!(
            matches!(asks(long(500)).0, Written::Maybe(fault) if fault.kind == FaultKind::Down)
        );
    }

    #[test]
    fn news_goes_out_once_with_its_mark() {
        let (websites, http) = calls(answer(500, ""));
        let news = SignedCall {
            body: "{}".to_owned(),
            signature: "t=1,v1=ab".to_owned(),
        };
        let address = "https://www.example.com/hook".parse().unwrap();
        let went = block_on(websites.tell(&address, &news));
        assert_ne!(went, Written::Done(()));
        let sent = http.sent();
        assert_eq!(sent.len(), 1);
        let headers = format!("{:?}", sent[0].0.headers);
        assert!(headers.contains("openmind-signature"), "{headers}");
        assert!(headers.contains("t=1,v1=ab"), "{headers}");
    }

    #[test]
    fn it_never_goes_on_to_another_address() {
        let there = [("location", "https://other.example.com")];
        let (went, _) = asks(answer_with(302, &there, ""));
        assert!(matches!(went, Written::Not(fault) if fault.kind == FaultKind::ChangedFormat));
        assert!(matches!(asks(answer(404, "")).0, Written::Not(_)));
    }
}
