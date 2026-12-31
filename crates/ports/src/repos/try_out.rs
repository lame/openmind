//! What only a try-out studio keeps: that it is one, and what it would have sent.

use jiff::Timestamp;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TryOutMail {
    /// In small letters.
    pub to: String,
    pub subject: String,
    pub body: String,
    pub sent_at: Timestamp,
}

pub trait TryOutRepo {
    fn is_one(&self) -> Result<bool, DbFault>;
    /// From now on it is one, for good.
    fn begin(&self, at: Timestamp) -> Result<(), DbFault>;
    /// Keeps the newest `most`, and lets the others go.
    fn keep_mail(&self, mail: &TryOutMail, most: u16) -> Result<(), DbFault>;
    /// What its made-up provider of cards knows.
    fn cards(&self) -> Result<Option<String>, DbFault>;
    fn keep_cards(&self, known: &str) -> Result<(), DbFault>;
    /// The newest first.
    fn mails(&self, to: &str, most: u16) -> Result<Vec<TryOutMail>, DbFault>;
}
