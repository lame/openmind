//! Sending a message to a person.

use async_trait::async_trait;
use openmind_core::contact::Email;

use crate::service::Written;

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

#[async_trait(?Send)]
pub trait MessageSender {
    /// `Done` means taken over by the provider, not that it arrived.
    async fn send(&self, message: &OutgoingMessage) -> Written<()>;
}
