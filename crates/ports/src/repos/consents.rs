//! Who agreed to get marketing email.

use openmind_core::consent::Consent;
use openmind_core::id::{Id, Person};

use crate::database::DbFault;

pub trait ConsentRepo {
    /// `None` for someone who never said anything.
    fn marketing_email(&self, person: &Id<Person>) -> Result<Option<Consent>, DbFault>;
    fn set_marketing_email(&self, person: &Id<Person>, consent: &Consent) -> Result<(), DbFault>;
    /// Everyone whose emails go to the address that this person's go to, with this person.
    fn same_mailbox(&self, person: &Id<Person>) -> Result<Vec<Id<Person>>, DbFault>;
}
