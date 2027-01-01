//! The cards that people let a merchant keep. Only the provider has their numbers.

use jiff::Timestamp;
use openmind_core::id::{Id, Merchant, PaymentMethod, Person};

use crate::database::DbFault;
use crate::payments::{ProviderCustomer, ProviderMethod};

/// Someone who pays, at the account of one merchant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payer {
    pub person: Id<Person>,
    pub merchant: Id<Merchant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardState {
    Usable,
    /// The provider no longer lists it. An old answer can say so of a new card, so it is usable
    /// again as soon as the provider shows it.
    Gone,
    /// The person took it away here, so it never comes back. The row stays, because payments name
    /// it.
    Removed,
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
    pub state: CardState,
}

impl SavedCardRow {
    pub fn is_usable(&self) -> bool {
        self.state == CardState::Usable
    }
}

pub trait SavedCardRepo {
    fn customer(&self, payer: &Payer) -> Result<Option<ProviderCustomer>, DbFault>;
    /// Keeps the first one for a person.
    fn keep_customer(&self, payer: &Payer, customer: &ProviderCustomer) -> Result<(), DbFault>;
    /// As if the provider had never known the person. Fails when a payment was made with a card.
    fn forget_customer(&self, payer: &Payer) -> Result<(), DbFault>;
    /// The provider knows them at no merchant any more. What they paid stays.
    fn forget_customers(&self, person: &Id<Person>) -> Result<(), DbFault>;
    /// The provider said which cards they have.
    fn note_read(&self, payer: &Payer, at: Timestamp) -> Result<(), DbFault>;
    /// They may save one from now on, so what the provider said is old.
    fn note_unread(&self, payer: &Payer) -> Result<(), DbFault>;
    /// The merchant has another account, which knows nobody and no card of the one before.
    fn forget_all(&self, merchant: &Id<Merchant>) -> Result<(), DbFault>;

    /// Those that the provider knows and that have no usable card, so many of them.
    fn without_card(&self, merchant: &Id<Merchant>, most: u32) -> Result<Vec<Id<Person>>, DbFault>;

    fn add(&self, card: &SavedCardRow) -> Result<(), DbFault>;
    /// Everything but whose it is, and what the provider calls it.
    fn change(&self, card: &SavedCardRow) -> Result<(), DbFault>;
    fn get(&self, card: &Id<PaymentMethod>) -> Result<Option<SavedCardRow>, DbFault>;
    /// The newest first, at every merchant, also those that were removed.
    fn of(&self, person: &Id<Person>) -> Result<Vec<SavedCardRow>, DbFault>;
}
