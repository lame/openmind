//! Sending a message to a person.

use async_trait::async_trait;
use openmind_core::consent::Agreed;
use openmind_core::contact::Email;

use crate::service::{IdempotencyKey, Written};

/// `Debug` prints no address and no text.
#[derive(Clone, PartialEq, Eq)]
pub struct OutgoingMessage {
    pub to: Email,
    pub subject: String,
    pub text: String,
    /// An iCalendar file with what they can put in their calendar.
    pub calendar: Option<String>,
}

impl std::fmt::Debug for OutgoingMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OutgoingMessage(..)")
    }
}

/// An email with news or an offer. It can be made only for someone who agreed to those.
#[derive(Clone, PartialEq, Eq)]
pub struct MarketingMessage {
    pub agreed: Agreed,
    pub to: Email,
    pub subject: String,
    /// With the way to stop these emails at its end.
    pub text: String,
    /// Where an email program can stop them with one request (RFC 8058).
    pub stop_at: String,
    /// The same each time this email is handed over, so it is sent once.
    pub once: IdempotencyKey,
}

impl std::fmt::Debug for MarketingMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MarketingMessage(..)")
    }
}

#[async_trait(?Send)]
pub trait MessageSender {
    /// `Done` means taken over by the provider, not that it arrived.
    async fn send(&self, message: &OutgoingMessage) -> Written<()>;

    /// Whether [`Self::send_marketing`] can work. Many services take only what someone asked for.
    fn takes_marketing(&self) -> bool;

    async fn send_marketing(&self, message: &MarketingMessage) -> Written<()>;
}
