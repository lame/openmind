//! The services people may sign in with, and who they are there.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::outside::Provider;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRow {
    pub provider: Provider,
    /// Our own name there.
    pub client_id: String,
    pub secret_sealed: String,
}

pub trait OutsideRepo {
    fn providers(&self) -> Result<Vec<ProviderRow>, DbFault>;
    fn set_provider(&self, row: &ProviderRow, at: Timestamp) -> Result<(), DbFault>;
    /// Answers how many: none if it was not there.
    fn remove_provider(&self, provider: Provider) -> Result<u64, DbFault>;

    fn person(&self, provider: Provider, subject: &str) -> Result<Option<Id<Person>>, DbFault>;
    fn add_identity(
        &self,
        person: &Id<Person>,
        provider: Provider,
        subject: &str,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Answers how many: none if they never came from there.
    fn remove_identities(&self, person: &Id<Person>, provider: Provider) -> Result<u64, DbFault>;
}
