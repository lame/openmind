//! The accounts of other services that the company has connected. So far they are those that take
//! its cards.

use jiff::Timestamp;
use openmind_core::card_account::{AccountState, PublicKey};
use openmind_core::id::{Connection, Id, Merchant};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountRow {
    pub id: Id<Connection>,
    pub merchant: Id<Merchant>,
    pub public: PublicKey,
    /// What opens it. `None` once it is removed.
    pub sealed: Option<String>,
    pub state: AccountState,
}

pub trait ConnectionRepo {
    /// Without those that were removed.
    fn card_accounts(&self) -> Result<Vec<AccountRow>, DbFault>;
    /// All that a merchant ever had, also those that were removed. The last one comes first.
    fn card_accounts_of(&self, merchant: &Id<Merchant>) -> Result<Vec<AccountRow>, DbFault>;
    /// The last account of a merchant, also if it was removed.
    fn last_card_account(&self, merchant: &Id<Merchant>) -> Result<Option<AccountRow>, DbFault>;
    /// Also one that was removed.
    fn card_account(&self, id: &Id<Connection>) -> Result<Option<AccountRow>, DbFault>;
    /// Adds it, or keeps its new keys and state.
    fn keep_card_account(&self, row: &AccountRow, now: Timestamp) -> Result<(), DbFault>;
}
