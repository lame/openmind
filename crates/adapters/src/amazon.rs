//! Amazon SES, for emails with news and offers.
//!
//! Written from what Amazon's own libraries know of version 2 of its interface (`botocore`), and
//! not tried against Amazon itself yet: docs/design/13-open-points.md. It takes no idempotency key,
//! so an email whose answer got lost is not sent again.

use base64::{Engine, engine::general_purpose::STANDARD};
use jiff::SignedDuration;
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, Method, Request, Url};
use openmind_ports::messages::MarketingMessage;
use openmind_ports::service::{
    FaultKind, Resend as Again, SafeCode, Service, ServiceFault, Step, Written,
};
use serde::{Deserialize, Serialize};

use self::signing::Signer;
use crate::client::{Outside, Profile, ServiceClient, kind_of};

const SEND: Step = Step("amazon_ses.send");
const PATH: [&str; 3] = ["v2", "email", "outbound-emails"];

/// What the company has there.
#[derive(Clone, Debug)]
pub struct AmazonAccount {
    pub key_id: Secret,
    pub key: Secret,
    /// Where its email service runs, such as `us-east-1`. It becomes a part of the address.
    pub region: String,
    /// Such as `Studio <news@studio.example>`.
    pub from: String,
}

#[derive(Clone, Debug)]
pub struct AmazonSes {
    client: ServiceClient,
    outside: Outside,
    account: AmazonAccount,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Email<'a> {
    from_email_address: String,
    destination: Destination<'a>,
    content: Content<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Destination<'a> {
    to_addresses: [&'a str; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Content<'a> {
    simple: Simple<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Simple<'a> {
    subject: Text<'a>,
    body: Body<'a>,
    headers: [Header<'a>; 2],
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Body<'a> {
    text: Text<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<Text<'a>>,
}

/// Without a character set, they take only plain English letters.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Text<'a> {
    data: &'a str,
    charset: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Header<'a> {
    name: &'static str,
    value: &'a str,
}

/// Only shows that it was taken.
#[derive(Deserialize)]
struct Taken {
    #[serde(rename = "MessageId")]
    _id: String,
}

#[derive(Deserialize)]
struct Refusal {
    #[serde(alias = "Message")]
    message: String,
}

fn text(data: &str) -> Text<'_> {
    Text {
        data,
        charset: "UTF-8",
    }
}

/// The longest piece of a name that fits in one encoded word of 75 characters (RFC 2047).
const PIECE: usize = 45;

/// The name as an email carries it (RFC 5322 and 2047). A comma or a dot in it would otherwise end
/// it, and Amazon would refuse every email.
fn sender(from: &str) -> String {
    let Some((name, address)) = from.split_once('<') else {
        return from.to_owned();
    };
    let name = name.trim().trim_matches('"');
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || " -'&!".contains(letter);
    let name = if name.chars().all(is_plain) {
        name.to_owned()
    } else if name.is_ascii() {
        let name = name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{name}\"")
    } else {
        encoded(name)
    };
    format!("{name} <{address}")
}

fn encoded(name: &str) -> String {
    let mut pieces = vec![String::new()];
    for letter in name.chars() {
        let is_full = |piece: &String| piece.len().saturating_add(letter.len_utf8()) > PIECE;
        if pieces.last().is_none_or(is_full) {
            pieces.push(String::new());
        }
        if let Some(piece) = pieces.last_mut() {
            piece.push(letter);
        }
    }
    let encoded = pieces.iter().map(|one| STANDARD.encode(one));
    let words: Vec<_> = encoded.map(|one| format!("=?UTF-8?B?{one}?=")).collect();
    words.join(" ")
}

/// Such as `MessageRejected`. Behind a colon there can be an address with more about it.
fn code(answer: &Answer) -> Option<SafeCode> {
    let given = answer.header("x-amzn-errortype")?;
    SafeCode::read(given.split(':').next()?)
}

/// They say in words only that an address is not verified. It is that of the studio, or, until
/// Amazon has approved the account, that of anyone.
fn is_not_verified(answer: &Answer) -> bool {
    let refusal = serde_json::from_slice::<Refusal>(&answer.body);
    refusal.is_ok_and(|refusal| refusal.message.contains("not verified"))
}

/// Tells what is wrong with one email from what stops them all, which a person has to see to.
fn kind(answer: &Answer) -> FaultKind {
    let code = code(answer);
    match code.as_ref().map(SafeCode::as_str) {
        Some("LimitExceededException" | "ThrottlingException") => FaultKind::RateLimited,
        Some(
            "AccountSuspendedException"
            | "SendingPausedException"
            | "MailFromDomainNotVerifiedException"
            | "NotFoundException",
        ) => FaultKind::SignIn,
        Some("MessageRejected") if is_not_verified(answer) => FaultKind::SignIn,
        _ => kind_of(answer.status),
    }
}

fn client(outside: Outside) -> ServiceClient {
    let profile = Profile {
        // Several go out within the time that the runner has for a batch.
        try_deadline: SignedDuration::from_secs(8),
        total_deadline: SignedDuration::from_secs(15),
        read_kind: kind,
        read_code: code,
        ..Profile::of(Service::AmazonSes)
    };
    ServiceClient::new(outside, profile)
}

impl AmazonSes {
    pub fn new(outside: Outside, account: AmazonAccount) -> Self {
        Self {
            client: client(outside.clone()),
            outside,
            account,
        }
    }

    fn request(&self, message: &MarketingMessage) -> Option<Request> {
        let host = format!("email.{}.amazonaws.com", self.account.region);
        let at_host = Url::parse(&format!("https://{host}"))?;
        let url = PATH.iter().fold(at_host, |url, step| url.step(step));
        let way_out = format!("<{}>", message.stop_at);
        let email = Email {
            from_email_address: sender(&self.account.from),
            destination: Destination {
                to_addresses: [message.to.as_str()],
            },
            content: Content {
                simple: Simple {
                    subject: text(&message.subject),
                    body: Body {
                        text: text(&message.text),
                        html: message.html.as_deref().map(text),
                    },
                    // So that an email program shows its own button to stop them (RFC 2369, 8058).
                    headers: [
                        Header {
                            name: "List-Unsubscribe",
                            value: &way_out,
                        },
                        Header {
                            name: "List-Unsubscribe-Post",
                            value: "List-Unsubscribe=One-Click",
                        },
                    ],
                },
            },
        };
        let request = Request::new(Method::Post, url).json(&email).ok()?;
        let signer = Signer {
            key_id: &self.account.key_id,
            key: &self.account.key,
            region: &self.account.region,
            service: "ses",
        };
        signer.sign(request, self.outside.clock.now())
    }

    pub async fn send(&self, message: &MarketingMessage) -> Written<()> {
        let Some(request) = self.request(message) else {
            // What is wrong is the account, so no email could go out.
            return Written::Not(ServiceFault {
                service: Service::AmazonSes,
                step: SEND,
                kind: FaultKind::SignIn,
                status: None,
                code: None,
                retry_after: None,
            });
        };
        let written = self.client.write::<Taken>(SEND, request, Again::OnlyIfBusy);
        match written.await {
            Written::Done(_) => Written::Done(()),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}

pub mod news;
mod signing;
pub mod storage;
#[cfg(test)]
mod tests;
