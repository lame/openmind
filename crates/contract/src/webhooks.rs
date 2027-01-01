//! What a server of the studio's own is told by itself.

use openmind_core::site::CalledAddress;
use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Id, WebhookTarget};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

use crate::typed::Typed;

/// More may come. A receiver passes over a kind that it does not know.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum PublicEventKind {
    /// Someone booked, waits, was given a place, cancelled or came. `state` says which.
    #[serde(rename = "booking.changed")]
    BookingChanged,
    /// A class or course is new, has changed or was cancelled.
    #[serde(rename = "class.changed")]
    ClassChanged,
    #[serde(rename = "order.paid")]
    OrderPaid,
    /// Some or all of the money goes back. With the `state` `failed`, it did not arrive, and the
    /// studio has it still.
    #[serde(rename = "order.refunded")]
    OrderRefunded,
    /// What a website shows of the offer: products, prices, services, instructors, studios.
    #[serde(rename = "offer.changed")]
    OfferChanged,
    /// A client was erased. Whoever keeps something about this `person_id` deletes it too.
    #[serde(rename = "person.erased")]
    PersonErased,
}

impl PublicEventKind {
    pub const ALL: [Self; 6] = [
        Self::BookingChanged,
        Self::ClassChanged,
        Self::OrderPaid,
        Self::OrderRefunded,
        Self::OfferChanged,
        Self::PersonErased,
    ];
}

/// Only what happened to which ids. Whoever hears of it reads the rest with a key of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicEvent {
    /// The same each time this is told.
    pub id: String,
    /// Later ones have higher numbers. Some numbers are missing.
    pub seq: i64,
    pub kind: PublicEventKind,
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// Such as `booking_id`, `session_id` and `person_id`.
    pub ids: BTreeMap<String, String>,
    /// Of a booking: `held`, `waitlisted`, `offered`, `booked`, `cancelled`, `late_cancelled`,
    /// `attended` or `no_show`. As it was then: it may have moved on. Of a refund:
    /// `failed`, or nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// What the website wrote with the order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_data: Option<BTreeMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListEvents {
    /// The `seq` of the last one that you know. 0 for the first one there is.
    #[serde(default)]
    pub after: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicEvents {
    /// By `seq`, 100 at most. If there are 100, ask again after the last one.
    pub items: Vec<PublicEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddWebhook {
    /// Whole, with `https`, on the open net, without a `?`.
    pub address: Typed<CalledAddress>,
    #[schemars(length(min = 1, max = 6))]
    pub kinds: Vec<PublicEventKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WebhookSecret {
    pub webhook_target_id: Id<WebhookTarget>,
    /// It is shown only now. With it the server sees that a message is ours.
    pub secret: Token,
}

/// Both secrets sign for a week, so the server can be given the new one in peace. Until then there is
/// no third one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceWebhookSecret {
    pub webhook_target_id: Id<WebhookTarget>,
}

/// It goes on where it stopped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResumeWebhook {
    pub webhook_target_id: Id<WebhookTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveWebhook {
    pub webhook_target_id: Id<WebhookTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WebhookInfo {
    pub webhook_target_id: Id<WebhookTarget>,
    /// For an agent only its host.
    pub address: String,
    pub kinds: Vec<PublicEventKind>,
    #[schemars(with = "Option<String>")]
    pub last_heard_at: Option<Timestamp>,
    /// Until then the secret before the last one signs too, and no new one can be made.
    #[schemars(with = "Option<String>")]
    pub both_sign_until: Option<Timestamp>,
    /// Since when it does not say yes. It is tried again and again, for a day.
    #[schemars(with = "Option<String>")]
    pub failing_since: Option<Timestamp>,
    /// It failed for a day, so it is told nothing until someone resumes it.
    pub paused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Webhooks {
    pub items: Vec<WebhookInfo>,
}
