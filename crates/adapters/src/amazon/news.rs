//! What Amazon SES tells us by itself about the emails it took.
//!
//! It tells a topic of Amazon SNS, and that calls every address that subscribed to it. The address
//! holds a key that only the studio and Amazon know, so whoever calls it is believed. Their
//! signature would show less: anyone with an account at Amazon can have a topic sign.
//!
//! Written from Amazon's guide for developers, as far as a search shows it, and not tried against
//! Amazon itself yet: docs/design/13-open-points.md.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::keys::same;
use openmind_core::secret::Secret;
use openmind_core::variable::is_region;
use openmind_ports::http::{Method, Request, Url};
use openmind_ports::messages::{MailNews, Reached};
use openmind_ports::service::{FaultKind, NotGenuine, Service, ServiceFault, Step};
use serde::Deserialize;

use super::client;
use crate::client::Outside;
use crate::mail_news::happened;

const CONFIRM: Step = Step("amazon_sns.confirm");

/// What was said, and by whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    News(MailNews),
    /// The topic asks whether it may call here. Until it has its answer, it tells nothing.
    MayICall(Topic),
    /// It asks, but not in a way that we could answer.
    CannotAnswer,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Topic {
    region: String,
    arn: String,
    token: String,
}

impl std::fmt::Debug for Topic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Topic(..)")
    }
}

/// How the topic wraps what it passes on. Someone can also choose to have it without.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Wrapped {
    #[serde(rename = "Type")]
    kind: String,
    message: String,
    topic_arn: String,
    token: Option<String>,
}

/// The kind has another name when no "configuration set" was made for it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    #[serde(rename = "eventType", alias = "notificationType")]
    kind: String,
    bounce: Option<Bounce>,
    complaint: Option<Complaint>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bounce {
    #[serde(rename = "bounceType")]
    kind: String,
    bounced_recipients: Vec<Recipient>,
    timestamp: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Complaint {
    complained_recipients: Vec<Recipient>,
    /// Given when they did not even try, because someone there had called an email spam before.
    #[serde(rename = "complaintSubType")]
    not_tried: Option<String>,
    /// What it is about. Not every mailbox says.
    #[serde(rename = "complaintFeedbackType")]
    about: Option<String>,
    timestamp: Option<String>,
}

impl Complaint {
    /// Someone can also say that it is no spam, and a program that its sender can't be proven.
    fn is_one(&self) -> bool {
        !matches!(self.about.as_deref(), Some("not-spam" | "auth-failure"))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recipient {
    email_address: String,
}

fn reached(whom: &[Recipient], said: Option<&str>, now: Timestamp) -> Reached {
    let to = whom.iter().filter_map(|one| one.email_address.parse().ok());
    Reached {
        to: to.collect::<Vec<Email>>(),
        at: happened(said, now),
    }
}

/// What we cannot read is a kind of news we do not follow.
fn news(text: &[u8], now: Timestamp) -> MailNews {
    let Ok(event) = serde_json::from_slice::<Event>(text) else {
        return MailNews::Other;
    };
    match (event.kind.as_str(), event.bounce, event.complaint) {
        // A full mailbox may have room tomorrow.
        ("Bounce", Some(bounce), _) if bounce.kind == "Permanent" => {
            let at = bounce.timestamp.as_deref();
            MailNews::CameBack(reached(&bounce.bounced_recipients, at, now))
        }
        ("Complaint", _, Some(complaint)) if complaint.is_one() => {
            let at = complaint.timestamp.as_deref();
            let reached = reached(&complaint.complained_recipients, at, now);
            match complaint.not_tried {
                Some(_) => MailNews::CameBack(reached),
                None => MailNews::CalledSpam(reached),
            }
        }
        _ => MailNews::Other,
    }
}

/// `arn:aws:sns:us-east-1:123456789012:returned-mail`
fn topic(arn: String, token: Option<String>) -> Option<Topic> {
    let region = arn.strip_prefix("arn:aws:sns:")?.split(':').next()?;
    let region = is_region(region).then(|| region.to_owned())?;
    let token = token?;
    Some(Topic { region, arn, token })
}

/// `given` is the key in the address that was called.
pub fn read(key: &Secret, given: &str, body: &[u8], now: Timestamp) -> Result<Heard, NotGenuine> {
    if !same(given.as_bytes(), key.reveal().as_bytes()) {
        return Err(NotGenuine);
    }
    let Ok(wrapped) = serde_json::from_slice::<Wrapped>(body) else {
        return Ok(Heard::News(news(body, now)));
    };
    if wrapped.kind == "SubscriptionConfirmation" {
        let topic = topic(wrapped.topic_arn, wrapped.token);
        return Ok(topic.map_or(Heard::CannotAnswer, Heard::MayICall));
    }
    Ok(Heard::News(news(wrapped.message.as_bytes(), now)))
}

/// Says yes to a topic. Its message holds an address for that too, but we make our own, so nobody
/// can have us open another one.
pub async fn confirm(outside: Outside, topic: &Topic) -> Result<(), ServiceFault> {
    let host = format!("https://sns.{}.amazonaws.com", topic.region);
    let Some(url) = Url::parse(&host) else {
        return Err(ServiceFault {
            service: Service::AmazonSes,
            step: CONFIRM,
            kind: FaultKind::Refused,
            status: None,
            code: None,
            retry_after: None,
        });
    };
    let url = url
        .step("")
        .query("Action", "ConfirmSubscription")
        .query("TopicArn", &topic.arn)
        .query("Token", &topic.token);
    client(outside)
        .knock(CONFIRM, Request::new(Method::Get, url))
        .await
}
