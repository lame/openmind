//! How people sign in, as staff see it, and whom they keep out.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person};
use openmind_core::outside::Provider;

use super::people::PersonName;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockRow {
    pub reason: String,
    /// Who decided it.
    pub by: PersonName,
    pub at: Timestamp,
}

/// One person who signs in, or is kept out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountRow {
    pub person: Id<Person>,
    pub name: PersonName,
    pub email: Option<Email>,
    pub works_here: bool,
    /// `None`: never yet.
    pub last_seen_at: Option<Timestamp>,
    pub is_in: bool,
    pub is_blocked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountCounts {
    /// With an address that is proven to be theirs.
    pub accounts: u32,
    /// Who is signed in now, here or on a website.
    pub signed_in: u32,
    pub blocked: u32,
}

/// It knows only those who still come.
pub trait AccountRepo {
    fn block(&self, person: &Id<Person>) -> Result<Option<BlockRow>, DbFault>;
    /// In place of one before. `why` is the reason, and who decided it.
    fn set_block(
        &self,
        person: &Id<Person>,
        why: (&str, &Id<Person>),
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// How many there were.
    fn lift_block(&self, person: &Id<Person>) -> Result<u64, DbFault>;

    fn services_of(&self, person: &Id<Person>) -> Result<Vec<Provider>, DbFault>;
    fn last_seen(&self, person: &Id<Person>) -> Result<Option<Timestamp>, DbFault>;
    /// Whoever came last stands first.
    fn recent(&self, most: u32, now: Timestamp) -> Result<Vec<AccountRow>, DbFault>;
    /// The newest first.
    fn blocked(&self, most: u32, now: Timestamp) -> Result<Vec<AccountRow>, DbFault>;
    fn count_accounts(&self, now: Timestamp) -> Result<AccountCounts, DbFault>;
}
