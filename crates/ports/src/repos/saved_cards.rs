//! The cards that people let a merchant keep. Only the provider has their numbers.

use openmind_core::id::{Id, Merchant, PaymentMethod, Person};

use crate::database::DbFault;
use crate::payments::{ProviderCustomer, ProviderMethod};

/// Someone who pays, at the account of one merchant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payer {
    pub person: Id<Person>,
    pub merchant: Id<Merchant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCardRow {
    pub id: Id<PaymentMethod>,
    pub payer: Payer,
    pub known_as: ProviderMethod,
    /// Such as "visa".
    pub brand: String,
    pub last4: String,
    /// Year and month. Banks often renew a card without a new number, so it is tried all the same.
    pub expires: Option<String>,
    /// Memberships are charged to it.
    pub is_default: bool,
    /// `false` once it is removed. It stays, because payments name it.
    pub is_usable: bool,
}

pub trait SavedCardRepo {
    fn customer(&self, payer: &Payer) -> Result<Option<ProviderCustomer>, DbFault>;
    /// Keeps the first one for a person.
    fn keep_customer(&self, payer: &Payer, customer: &ProviderCustomer) -> Result<(), DbFault>;
    /// The merchant has another account, which knows nobody and no card of the one before.
    fn forget_all(&self, merchant: &Id<Merchant>) -> Result<(), DbFault>;

    fn add(&self, card: &SavedCardRow) -> Result<(), DbFault>;
    /// Everything but whose it is, and what the provider calls it.
    fn change(&self, card: &SavedCardRow) -> Result<(), DbFault>;
    fn get(&self, card: &Id<PaymentMethod>) -> Result<Option<SavedCardRow>, DbFault>;
    /// The newest first, at every merchant, also those that were removed.
    fn of(&self, person: &Id<Person>) -> Result<Vec<SavedCardRow>, DbFault>;
}
