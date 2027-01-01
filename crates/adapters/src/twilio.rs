//! Twilio, for the text messages of one studio.
//!
//! Written from the types of Twilio's own library, `twilio` 6.4.1 for Node, which are made from its
//! API description. Not tried against Twilio itself yet: docs/design/13-open-points.md.

use std::rc::Rc;

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use jiff::SignedDuration;
use openmind_core::secret::Secret;
use openmind_core::texting::{Registration, TextKeys};
use openmind_ports::http::{Answer, HeaderText, Method, Request, Url};
use openmind_ports::service::{FaultKind, Resend, SafeCode, Service, ServiceFault, Step, Written};
use openmind_ports::texts::{
    AccountSeen, OTHER_ACCOUNT, OutgoingText, TextAccount, TextTaken, Texting,
};
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::client::{Outside, Profile, ServiceClient, kind_of};

const MESSAGES: &str = "https://api.twilio.com/2010-04-01/Accounts";
const SERVICES: &str = "https://messaging.twilio.com/v1/Services";

const LOOK: Step = Step("twilio.look_service");
const REGISTERED: Step = Step("twilio.look_registration");
const HEAR: Step = Step("twilio.set_answers_address");
const SEND: Step = Step("twilio.send");
const REMOVE: Step = Step("twilio.remove_message");

/// Twilio, for every studio that brings keys of its own.
#[derive(Clone, Debug)]
pub struct TwilioAccounts {
    client: ServiceClient,
}

#[derive(Clone, Debug)]
struct Twilio {
    client: ServiceClient,
    keys: TextKeys,
}

#[derive(Deserialize)]
struct Refusal {
    code: Option<u32>,
}

/// The service that holds the numbers, as far as we need it.
#[derive(Deserialize)]
struct Numbers {
    account_sid: Option<String>,
    inbound_request_url: Option<String>,
    /// Then each number has an address of its own, and the one of the service is not used.
    #[serde(default)]
    use_inbound_webhook_on_number: bool,
}

#[derive(Deserialize)]
struct Registrations {
    compliance: Vec<Campaign>,
}

#[derive(Deserialize)]
struct Campaign {
    campaign_status: Option<String>,
}

#[derive(Deserialize)]
struct Taken {
    sid: String,
}

fn code(answer: &Answer) -> Option<SafeCode> {
    let refusal: Refusal = serde_json::from_slice(&answer.body).ok()?;
    SafeCode::read(&refusal.code?.to_string())
}

/// 403: this one thing is not allowed, such as a text to a country that is turned off. The keys may be
/// good all the same.
fn kind(answer: &Answer) -> FaultKind {
    match answer.status {
        403 => FaultKind::Refused,
        status => kind_of(status),
    }
}

fn other_account() -> ServiceFault {
    ServiceFault {
        service: Service::Twilio,
        step: LOOK,
        kind: FaultKind::NotFound,
        status: None,
        code: SafeCode::read(OTHER_ACCOUNT),
        retry_after: None,
    }
}

impl Numbers {
    fn is_free(&self) -> bool {
        self.inbound_request_url
            .as_deref()
            .is_none_or(str::is_empty)
    }

    fn brings_to(&self, address: &str) -> bool {
        !self.use_inbound_webhook_on_number && self.inbound_request_url.as_deref() == Some(address)
    }
}

impl TwilioAccounts {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            read_kind: kind,
            read_code: code,
            // Texts wait for one another, and there is an email too.
            try_deadline: SignedDuration::from_secs(5),
            ..Profile::of(Service::Twilio)
        };
        Self {
            client: ServiceClient::new(outside, profile),
        }
    }
}

impl Texting for TwilioAccounts {
    fn open(&self, keys: TextKeys) -> Rc<dyn TextAccount> {
        Rc::new(Twilio {
            client: self.client.clone(),
            keys,
        })
    }
}

impl Twilio {
    fn request(&self, method: Method, url: Url) -> Request {
        let pair = format!("{}:{}", self.keys.key, self.keys.secret.reveal());
        let basic = Secret::new(format!("Basic {}", STANDARD.encode(pair)));
        Request::new(method, url).header("authorization", HeaderText::Secret(basic))
    }

    fn service(&self) -> Url {
        Url::fixed(SERVICES).step(&self.keys.service)
    }

    async fn registration(&self) -> Result<Registration, ServiceFault> {
        let url = self.service().step("Compliance").step("Usa2p");
        let request = self.request(Method::Get, url);
        let found: Registrations = self.client.read(REGISTERED, request).await?;
        let read = |campaign: &Campaign| {
            let word = campaign.campaign_status.as_deref();
            // One that is there without a word is on its way.
            Registration::read(Some(word.unwrap_or_default()))
        };
        // A service has one. After a no there may be another.
        let all: Vec<_> = found.compliance.iter().map(read).collect();
        let approved = all.iter().find(|one| **one == Registration::Approved);
        Ok(*approved.or(all.last()).unwrap_or(&Registration::None))
    }
}

#[async_trait(?Send)]
impl TextAccount for Twilio {
    async fn look(&self, answers: &str) -> Result<AccountSeen, ServiceFault> {
        let request = self.request(Method::Get, self.service());
        let mut numbers: Numbers = self.client.read(LOOK, request).await?;
        let account = numbers.account_sid.as_ref();
        if account.is_some_and(|account| *account != self.keys.account) {
            return Err(other_account());
        }
        // Texts may go out even if this cannot be read, so it stops nothing.
        let registration = self.registration().await.unwrap_or(Registration::Unknown);
        if numbers.is_free() {
            let form = [("InboundRequestUrl", answers), ("InboundMethod", "POST")];
            let request = self.request(Method::Post, self.service()).form(&form);
            // If it does not work, the page shows the address, for a person to write it there.
            if let Written::Done(now) = self.client.write(HEAR, request, Resend::SameResult).await {
                numbers = now;
            }
        }
        Ok(AccountSeen {
            registration,
            hears: numbers.brings_to(answers),
        })
    }

    async fn send(&self, text: &OutgoingText) -> Written<TextTaken> {
        let url = Url::fixed(MESSAGES).step(&self.keys.account);
        let form = [
            ("To", text.to.as_str()),
            ("MessagingServiceSid", self.keys.service.as_str()),
            ("Body", text.text.as_str()),
        ];
        let request = self
            .request(Method::Post, url.step("Messages.json"))
            .form(&form);
        // Twilio has no key that would drop a repeat.
        match self
            .client
            .write::<Taken>(SEND, request, Resend::Never)
            .await
        {
            Written::Done(taken) => Written::Done(TextTaken { id: taken.sid }),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }

    async fn remove(&self, id: &str) -> Written<()> {
        // The id becomes part of an address, so it may be nothing else.
        let plain = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if !plain {
            let kind = FaultKind::Refused;
            return Written::Not(ServiceFault {
                service: Service::Twilio,
                step: REMOVE,
                kind,
                status: None,
                code: None,
                retry_after: None,
            });
        }
        let url = Url::fixed(MESSAGES).step(&self.keys.account);
        let url = url.step("Messages").step(&format!("{id}.json"));
        let request = self.request(Method::Delete, url);
        let gone = self
            .client
            .write::<Option<IgnoredAny>>(REMOVE, request, Resend::SameResult)
            .await;
        match gone {
            Written::Done(_) => Written::Done(()),
            Written::Maybe(fault) | Written::Not(fault) if fault.kind == FaultKind::NotFound => {
                Written::Done(())
            }
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}

#[cfg(test)]
mod tests;
