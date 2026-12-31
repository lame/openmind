//! Resend, for emails with news and offers.
//!
//! Written from the types of Resend's own library, `resend` 6.51 for Node, and what its site says
//! of idempotency keys: they are kept for 24 hours. Not tried against Resend itself yet:
//! docs/design/13-open-points.md.

use jiff::SignedDuration;
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, HeaderText, Method, Request, Url};
use openmind_ports::messages::MarketingMessage;
use openmind_ports::service::{
    FaultKind, Resend as Again, SafeCode, Service, ServiceFault, Step, Written,
};
use serde::{Deserialize, Serialize};

use crate::client::{Outside, Profile, ServiceClient, kind_of};

const LIVE: &str = "https://api.resend.com";
const SEND: Step = Step("resend.send");
/// Their servers refuse a request that does not say what sent it.
const WHO: &str = "openmind";

/// What the company has there.
#[derive(Clone, Debug)]
pub struct ResendAccount {
    pub key: Secret,
    /// Such as `Studio <news@studio.example>`.
    pub from: String,
}

#[derive(Clone, Debug)]
pub struct Resend {
    client: ServiceClient,
    account: ResendAccount,
}

#[derive(Serialize)]
struct Email<'a> {
    from: &'a str,
    to: [&'a str; 1],
    subject: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<&'a str>,
    headers: Headers<'a>,
}

/// So that an email program shows its own button to stop them (RFC 2369 and 8058).
#[derive(Serialize)]
struct Headers<'a> {
    #[serde(rename = "List-Unsubscribe")]
    list: String,
    #[serde(rename = "List-Unsubscribe-Post")]
    post: &'a str,
}

/// Only shows that it was taken.
#[derive(Deserialize)]
struct Taken {
    #[serde(rename = "id")]
    _id: String,
}

#[derive(Deserialize)]
struct Refusal {
    name: String,
}

fn code(answer: &Answer) -> Option<SafeCode> {
    let refusal: Refusal = serde_json::from_slice(&answer.body).ok()?;
    SafeCode::read(&refusal.name)
}

/// 409: the same key is still being worked on. Or it was used for other words, such as before the
/// person changed their name, and then no later try will do.
fn kind(answer: &Answer) -> FaultKind {
    let is_other = code(answer).is_some_and(|code| code.as_str() == "invalid_idempotent_request");
    match answer.status {
        409 if !is_other => FaultKind::RateLimited,
        status => kind_of(status),
    }
}

impl Resend {
    pub fn new(outside: Outside, account: ResendAccount) -> Self {
        let profile = Profile {
            // Several go out within the time that the runner has for a batch.
            try_deadline: SignedDuration::from_secs(8),
            total_deadline: SignedDuration::from_secs(15),
            read_kind: kind,
            read_code: code,
            ..Profile::of(Service::Resend)
        };
        Self {
            client: ServiceClient::new(outside, profile),
            account,
        }
    }

    fn request(&self, message: &MarketingMessage) -> Result<Request, serde_json::Error> {
        let key = Secret::new(format!("Bearer {}", self.account.key.reveal()));
        Request::new(Method::Post, Url::fixed(LIVE).step("emails"))
            .header("authorization", HeaderText::Secret(key))
            .header("user-agent", HeaderText::Plain(WHO.to_owned()))
            .json(&Email {
                from: &self.account.from,
                to: [message.to.as_str()],
                subject: &message.subject,
                text: &message.text,
                html: message.html.as_deref(),
                headers: Headers {
                    list: format!("<{}>", message.stop_at),
                    post: "List-Unsubscribe=One-Click",
                },
            })
    }

    pub async fn send(&self, message: &MarketingMessage) -> Written<()> {
        let Ok(request) = self.request(message) else {
            return Written::Not(fault(FaultKind::Refused));
        };
        let again = Again::WithKey(message.once.clone());
        match self.client.write::<Taken>(SEND, request, again).await {
            Written::Done(_) => Written::Done(()),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}

/// There is no account to send with any more.
pub fn no_account() -> ServiceFault {
    fault(FaultKind::SignIn)
}

/// Nothing was sent, for a reason of our own.
fn fault(kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Resend,
        step: SEND,
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

pub mod news;
#[cfg(test)]
mod tests;
