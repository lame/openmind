//! Who agreed to get marketing email.

use jiff::Timestamp;
use openmind_core::consent::Consent;
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person};

use crate::database::DbFault;

pub trait ConsentRepo {
    /// `None` for someone who never said anything.
    fn marketing_email(&self, person: &Id<Person>) -> Result<Option<Consent>, DbFault>;
    fn set_marketing_email(&self, person: &Id<Person>, consent: &Consent) -> Result<(), DbFault>;
    /// Everyone whose emails go to the address that this person's go to, with this person.
    fn same_mailbox(&self, person: &Id<Person>) -> Result<Vec<Id<Person>>, DbFault>;
    /// Everyone whose emails go to this address.
    fn at_address(&self, address: &Email) -> Result<Vec<Id<Person>>, DbFault>;
    /// Notes that emails to an address come back, if someone here has it, and has not shown since
    /// that one arrived. The first time stays.
    fn came_back(&self, address: &Email, at: Timestamp) -> Result<(), DbFault>;
    /// One did arrive.
    fn arrived(&self, address: &Email) -> Result<(), DbFault>;
    /// Since when emails to the address that this person's go to come back.
    fn comes_back(&self, person: &Id<Person>) -> Result<Option<Timestamp>, DbFault>;
    /// Forgets the addresses that nobody has any more.
    fn forget_returned(&self) -> Result<(), DbFault>;
}
