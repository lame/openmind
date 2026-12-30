//! Servers of the studio's own that are told what happens.

use jiff::Timestamp;
use openmind_contract::webhooks::{PublicEvent, PublicEventKind};
use openmind_core::id::{Id, Person, WebhookTarget};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebhookRow {
    pub id: Id<WebhookTarget>,
    pub url: String,
    pub kinds: Vec<PublicEventKind>,
    /// Which of its secrets signs. Each is made from the root key, so none is kept.
    pub secret_number: u32,
    /// Until then the secret before it signs too.
    pub old_secret_until: Option<Timestamp>,
    /// The last event that is settled for it.
    pub sent_seq: i64,
    /// How often it was resumed.
    pub resumed: u32,
    pub last_ok_at: Option<Timestamp>,
    pub failing_since: Option<Timestamp>,
    pub paused_at: Option<Timestamp>,
}

pub trait WebhookRepo {
    fn all(&self) -> Result<Vec<WebhookRow>, DbFault>;
    fn add(&self, row: &WebhookRow, by: &Id<Person>) -> Result<(), DbFault>;
    /// All but its address and kinds.
    fn keep(&self, row: &WebhookRow) -> Result<(), DbFault>;
    fn remove(&self, id: &Id<WebhookTarget>) -> Result<(), DbFault>;
    /// What anyone outside may be told, the oldest first.
    fn events_after(
        &self,
        seq: i64,
        kinds: &[PublicEventKind],
        at_most: u32,
    ) -> Result<Vec<PublicEvent>, DbFault>;
}
