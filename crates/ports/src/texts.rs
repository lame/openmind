//! Sending a text message through the studio's own account.

use std::fmt;
use std::rc::Rc;

use async_trait::async_trait;
use openmind_core::contact::Phone;
use openmind_core::texting::{Registration, TextKeys};

use crate::service::{ServiceFault, Written};

/// `Debug` prints no number and no words.
#[derive(Clone, PartialEq, Eq)]
pub struct OutgoingText {
    pub to: Phone,
    pub text: String,
}

impl fmt::Debug for OutgoingText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OutgoingText(..)")
    }
}

/// How the account stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountSeen {
    pub registration: Registration,
    /// Whether what people answer is brought to us, so that we know of a no at once.
    pub hears: bool,
}

/// What the provider made of a text it took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextTaken {
    /// Its number there.
    pub id: String,
}

/// One studio's account.
#[async_trait(?Send)]
pub trait TextAccount {
    /// Tries the keys. If nobody gets the answers to the texts yet, they are to come to `answers`.
    /// An address that is already there stays, because it may be of another program.
    async fn look(&self, answers: &str) -> Result<AccountSeen, ServiceFault>;

    /// It is sent once. `Done` means taken over, not that it arrived.
    async fn send(&self, text: &OutgoingText) -> Written<TextTaken>;

    /// Deletes one message at the provider. An id that is not letters and digits is refused before
    /// anything is sent.
    async fn remove(&self, id: &str) -> Written<()>;
}

pub trait Texting {
    fn open(&self, keys: TextKeys) -> Rc<dyn TextAccount>;
}

/// Our own code for a service that belongs to another account than the one that was typed.
pub const OTHER_ACCOUNT: &str = "other_account";

/// The provider's code for someone who wrote STOP to the studio's number.
pub const THEY_STOPPED: &str = "21610";
