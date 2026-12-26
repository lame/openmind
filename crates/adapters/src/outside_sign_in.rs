//! The token address of an `OpenID` Connect service. They all work the same way.

use async_trait::async_trait;
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, Method, Request, Url};
use openmind_ports::outside_sign_in::{CodeExchange, OutsideSignIn};
use openmind_ports::service::{FaultKind, Resend, SafeCode, Service, ServiceFault, Step, Written};
use serde::Deserialize;

use crate::client::{Outside, Profile, ServiceClient, kind_of};

const EXCHANGE: Step = Step("sign_in.exchange_code");

#[derive(Clone, Debug)]
pub struct OpenIdConnect(ServiceClient);

#[derive(Deserialize)]
struct Tokens {
    id_token: String,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
}

/// The short word of RFC 6749, 5.2, such as `invalid_grant`.
fn word(answer: &Answer) -> Option<SafeCode> {
    let refusal: Refusal = serde_json::from_slice(&answer.body).ok()?;
    SafeCode::read(&refusal.error)
}

/// Only the code is the person's doing. Whatever else is refused is wrong in our settings.
fn kind(answer: &Answer) -> FaultKind {
    match kind_of(answer.status) {
        FaultKind::Refused if word(answer) == SafeCode::read("invalid_grant") => FaultKind::Refused,
        FaultKind::Refused => FaultKind::SignIn,
        other @ (FaultKind::SignIn
        | FaultKind::RateLimited
        | FaultKind::Down
        | FaultKind::NotFound
        | FaultKind::ChangedFormat) => other,
    }
}

impl OpenIdConnect {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            read_kind: kind,
            read_code: word,
            ..Profile::of(Service::SignInProvider)
        };
        Self(ServiceClient::new(outside, profile))
    }
}

#[async_trait(?Send)]
impl OutsideSignIn for OpenIdConnect {
    async fn exchange(&self, exchange: &CodeExchange) -> Result<Secret, ServiceFault> {
        let address = Url::parse(exchange.provider.facts().token).ok_or(ServiceFault {
            service: Service::SignInProvider,
            step: EXCHANGE,
            kind: FaultKind::NotFound,
            status: None,
            code: None,
            retry_after: None,
        })?;
        let request = Request::new(Method::Post, address).form(&[
            ("grant_type", "authorization_code"),
            ("code", exchange.code.reveal()),
            ("redirect_uri", &exchange.return_address),
            ("client_id", &exchange.client_id),
            ("client_secret", exchange.client_secret.reveal()),
            ("code_verifier", exchange.verifier.reveal()),
        ]);
        match self
            .0
            .write::<Tokens>(EXCHANGE, request, Resend::Never)
            .await
        {
            Written::Done(tokens) => Ok(Secret::new(tokens.id_token)),
            // The person can only begin again, whether or not the code was used.
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_executor::block_on;
    use jiff::Timestamp;
    use openmind_core::outside::Provider;
    use openmind_testkit::ambient::SetClock;
    use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

    use super::*;

    fn ask(reply: Reply) -> (Result<Secret, ServiceFault>, String, String) {
        let clock = Rc::new(SetClock::at(Timestamp::UNIX_EPOCH));
        let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), [reply]));
        let outside = Outside {
            http: Rc::<ScriptedHttp>::clone(&http),
            clock: Rc::<SetClock>::clone(&clock),
            pause: clock,
            entropy: Rc::new(SameByte(0)),
            watch: Rc::new(Reports::default()),
        };
        let secret = |text: &str| Secret::new(text.to_owned());
        let exchange = CodeExchange {
            provider: Provider::Google,
            client_id: "our-client".to_owned(),
            client_secret: secret("our-secret"),
            code: secret("4/a+b"),
            verifier: secret("verifier"),
            return_address: "https://studio.example/sign-in/return".to_owned(),
        };
        let token = block_on(OpenIdConnect::new(outside).exchange(&exchange));
        let sent = http.sent();
        assert_eq!(sent.len(), 1, "a code is never sent twice");
        let request = &sent[0].0;
        let body = String::from_utf8(request.body.as_ref().unwrap().bytes.clone()).unwrap();
        (token, request.url.as_str().to_owned(), body)
    }

    #[test]
    fn changes_a_code_for_a_token() {
        let (token, url, body) = ask(answer(200, r#"{"id_token":"a.b.c","access_token":"x"}"#));
        assert_eq!(token.unwrap().reveal(), "a.b.c");
        assert_eq!(url, "https://oauth2.googleapis.com/token");
        assert!(body.starts_with("grant_type=authorization_code&code=4%2Fa%2Bb&redirect_uri="));
        assert!(body.ends_with("&client_secret=our-secret&code_verifier=verifier"));
    }

    #[test]
    fn tells_a_bad_code_from_bad_settings() {
        for (reply, expected) in [
            (
                answer(400, r#"{"error":"invalid_grant"}"#),
                FaultKind::Refused,
            ),
            (
                answer(400, r#"{"error":"redirect_uri_mismatch"}"#),
                FaultKind::SignIn,
            ),
            (
                answer(401, r#"{"error":"invalid_client"}"#),
                FaultKind::SignIn,
            ),
            (answer(503, "busy"), FaultKind::Down),
            (answer(200, "{}"), FaultKind::ChangedFormat),
        ] {
            assert_eq!(ask(reply).0.unwrap_err().kind, expected);
        }
    }
}
