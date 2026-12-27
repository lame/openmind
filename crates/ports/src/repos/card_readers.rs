//! The card readers that stand on the counters of the studios.

use jiff::Timestamp;
use openmind_core::id::{CardReader, Id, Merchant, Studio};

use crate::database::DbFault;
use crate::payments::ProviderReader;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardReaderRow {
    pub id: Id<CardReader>,
    /// In whose account at the provider it is.
    pub merchant: Id<Merchant>,
    pub studio: Id<Studio>,
    pub known_as: ProviderReader,
    pub name: String,
    pub removed_at: Option<Timestamp>,
}

pub trait CardReaderRepo {
    /// Adds it, or writes where it stands now and what it is called.
    fn place(&self, row: &CardReaderRow, now: Timestamp) -> Result<(), DbFault>;
    /// Also one that was removed, because a payment may still be on it.
    fn get(&self, id: &Id<CardReader>) -> Result<Option<CardReaderRow>, DbFault>;
    /// Those that are not removed, by their names.
    fn of_merchant(&self, merchant: &Id<Merchant>) -> Result<Vec<CardReaderRow>, DbFault>;
    /// Whether a payment on it is not over yet.
    fn is_at_work(&self, id: &Id<CardReader>) -> Result<bool, DbFault>;
    /// Those of an account that the merchant no longer has.
    fn remove_all(&self, merchant: &Id<Merchant>, now: Timestamp) -> Result<(), DbFault>;
}
