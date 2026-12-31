//! Sending a message to a person.

use async_trait::async_trait;
use jiff::Timestamp;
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
    /// The same with its pictures. `None` for one that has none.
    pub html: Option<String>,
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

/// What an email service tells us by itself, with what shows that it is theirs.
#[derive(Clone, Copy, Debug)]
pub struct SignedNews<'a> {
    pub id: &'a str,
    pub at: &'a str,
    pub signatures: &'a str,
    pub body: &'a [u8],
}

/// To whom an email went, and when what is told of it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    pub to: Vec<Email>,
    pub at: Timestamp,
}

/// What became of an email that a service took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailNews {
    /// The address can't be reached, today or later.
    CameBack(Reached),
    CalledSpam(Reached),
    /// Nothing that we follow.
    Other,
}

#[async_trait(?Send)]
pub trait MessageSender {
    /// `Done` means taken over by the provider, not that it arrived.
    async fn send(&self, message: &OutgoingMessage) -> Written<()>;

    /// Whether [`Self::send_marketing`] can work. Many services take only what someone asked for.
    fn takes_marketing(&self) -> bool;

    /// Whether one with the same key goes out only once, however often it is handed over. Without
    /// that, one whose answer got lost must not be handed over again.
    fn knows_marketing_again(&self) -> bool;

    async fn send_marketing(&self, message: &MarketingMessage) -> Written<()>;
}
