//! The accounts of other services that the company has connected: those that take its cards, and
//! those at the systems that its studios leave.

use jiff::Timestamp;
use openmind_core::card_account::{AccountState, PublicKey};
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::import::ImportSource;
use openmind_core::linked::LinkState;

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

/// An account at the system that a studio leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldAccountRow {
    pub id: Id<Connection>,
    pub merchant: Id<Merchant>,
    pub source: ImportSource,
    /// The studio's number there.
    pub site: String,
    /// What opens it. `None` once it is removed.
    pub sealed: Option<String>,
    pub state: LinkState,
}

pub trait ConnectionRepo {
    /// The one of a merchant that was not removed.
    fn old_account(&self, merchant: &Id<Merchant>) -> Result<Option<OldAccountRow>, DbFault>;
    /// Also one that was removed.
    fn old_account_by(&self, id: &Id<Connection>) -> Result<Option<OldAccountRow>, DbFault>;
    /// Adds it, or keeps its new keys and state.
    fn keep_old_account(&self, row: &OldAccountRow, now: Timestamp) -> Result<(), DbFault>;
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
