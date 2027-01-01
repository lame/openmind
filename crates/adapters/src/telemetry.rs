//! Any receiver of OpenTelemetry over HTTP: a collector of one's own, or a service.
//!
//! What can't be sent is dropped, because nothing of the studio's may wait for it.

use jiff::SignedDuration;
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, Body, HeaderText, Method, Request, Url};
use openmind_ports::service::{Resend, Service, ServiceFault, Step, Written};

use crate::client::{Outside, Profile, ServiceClient};

const DEADLINE: SignedDuration = SignedDuration::from_secs(5);

/// How the receivers that we know want to be told who sends. For another one, a collector goes in
/// between.
const KEYS: [&str; 10] = [
    "authorization",
    "api-key",
    "dd-api-key",
    "signoz-ingestion-key",
    "x-api-key",
    "x-axiom-dataset",
    "x-honeycomb-dataset",
    "x-honeycomb-team",
    "x-scope-orgid",
    "x-sentry-auth",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Traces,
    Metrics,
    Logs,
}

impl Signal {
    fn step(self) -> (Step, &'static str) {
        match self {
            Self::Traces => (Step("telemetry.traces"), "traces"),
            Self::Metrics => (Step("telemetry.metrics"), "metrics"),
            Self::Logs => (Step("telemetry.logs"), "logs"),
        }
    }
}

/// Where it goes, as the two standard variables say it.
#[derive(Clone, Debug)]
pub struct ReceiverAddress {
    url: Url,
    keys: Vec<(&'static str, Secret)>,
}

/// Why the settings can't be right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadAddress {
    Endpoint,
    Headers,
}

impl ReceiverAddress {
    /// `OTEL_EXPORTER_OTLP_ENDPOINT`, and `OTEL_EXPORTER_OTLP_HEADERS` such as
    /// `authorization=Bearer%20abc,x-scope-orgid=1`.
    pub fn read(endpoint: &str, headers: Option<&str>) -> Result<Self, BadAddress> {
        let url = Url::parse(endpoint).ok_or(BadAddress::Endpoint)?;
        let pairs = headers.unwrap_or_default().split(',').map(str::trim);
        let keys = pairs.filter(|pair| !pair.is_empty()).map(read_key);
        let keys: Option<Vec<_>> = keys.collect();
        let keys = keys.ok_or(BadAddress::Headers)?;
        Ok(Self { url, keys })
    }
}

fn read_key(pair: &str) -> Option<(&'static str, Secret)> {
    let (name, text) = pair.split_once('=')?;
    let name = name.trim().to_ascii_lowercase();
    let known = KEYS.into_iter().find(|known| *known == name)?;
    let text = decoded(text.trim())?;
    Some((known, Secret::new(text)))
}

/// The standard has the values with `%20` for a space.
fn decoded(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut plain = parts.next()?.to_owned();
    for part in parts {
        let (code, rest) = part.split_at_checked(2)?;
        let byte = u8::from_str_radix(code, 16).ok()?;
        plain.push(char::from(byte));
        plain.push_str(rest);
    }
    let is_header = plain.bytes().all(|byte| (b' '..=b'~').contains(&byte));
    (is_header && !plain.is_empty()).then_some(plain)
}

#[derive(Clone, Debug)]
pub struct Receiver {
    client: ServiceClient,
    address: ReceiverAddress,
}

impl Receiver {
    pub fn new(outside: Outside, address: ReceiverAddress) -> Self {
        let profile = Profile {
            try_deadline: DEADLINE,
            total_deadline: DEADLINE,
            tries: 1,
            max_answer_bytes: 100_000,
            ..Profile::of(Service::Telemetry)
        };
        Self {
            client: ServiceClient::new(outside, profile),
            address,
        }
    }

    /// Sends once. Only the status counts.
    pub async fn send(&self, signal: Signal, body: String) -> Result<(), ServiceFault> {
        let (step, name) = signal.step();
        let url = self.address.url.clone().step("v1").step(name);
        let mut request = Request::new(Method::Post, url);
        for (name, key) in &self.address.keys {
            request = request.header(name, HeaderText::Secret(key.clone()));
        }
        request.body = Some(Body {
            content_type: "application/json".into(),
            bytes: body.into_bytes(),
        });
        let read = |_: &Answer| Some(());
        let sent = self.client.write_for(step, (request, Resend::Never), read);
        match sent.await {
            Written::Done(()) => Ok(()),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_executor::block_on;
    use openmind_ports::http::NoAnswer;
    use openmind_ports::service::FaultKind;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

    use super::*;

    fn receiver(reply: Reply, headers: &str) -> (Receiver, Rc<ScriptedHttp>) {
        let clock = Rc::new(SetClock::at(jiff::Timestamp::UNIX_EPOCH));
        let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), [reply]));
        let outside = Outside {
            http: Rc::<ScriptedHttp>::clone(&http),
            pause: Rc::<SetClock>::clone(&clock),
            clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::new(Reports::default()),
        };
        let address = ReceiverAddress::read("https://otel.example.com/otlp/", Some(headers));
        (Receiver::new(outside, address.unwrap()), http)
    }

    #[test]
    fn it_goes_where_the_standard_says_with_the_key() {
        let (receiver, http) = receiver(
            answer(200, "{}"),
            "Authorization=Basic%20abc%3D, x-scope-orgid=7",
        );
        block_on(receiver.send(Signal::Metrics, "{}".to_owned())).unwrap();
        let (sent, limits) = http.sent().remove(0);
        assert_eq!(
            sent.url.as_str(),
            "https://otel.example.com/otlp/v1/metrics"
        );
        let headers: Vec<_> = sent.headers.iter().map(|(n, t)| (*n, t.reveal())).collect();
        assert_eq!(
            headers,
            [("authorization", "Basic abc="), ("x-scope-orgid", "7")]
        );
        assert!(!format!("{receiver:?}").contains("abc"));
        assert_eq!(limits.deadline, DEADLINE);
    }

    #[test]
    fn one_that_does_not_answer_is_asked_once() {
        let (receiver, http) = receiver(Err(NoAnswer::TimedOut), "");
        let fault = block_on(receiver.send(Signal::Traces, "{}".to_owned())).unwrap_err();
        assert_eq!(fault.kind, FaultKind::Down);
        assert_eq!(http.sent().len(), 1);
    }

    #[test]
    fn what_cannot_be_right_is_refused() {
        let read = |endpoint, headers| ReceiverAddress::read(endpoint, headers).err();
        let good = "https://otel.example.com";
        assert_eq!(read(good, None), None);
        for endpoint in ["", "otel.example.com", "http://otel.example.com"] {
            assert_eq!(
                read(endpoint, None),
                Some(BadAddress::Endpoint),
                "{endpoint}"
            );
        }
        for headers in [
            "abc",
            "cookie=1",
            "authorization=",
            "api-key=%zz",
            "api-key=a%0Ab",
        ] {
            assert_eq!(
                read(good, Some(headers)),
                Some(BadAddress::Headers),
                "{headers}"
            );
        }
    }
}
