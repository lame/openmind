//! People, how to reach them, and what they may do.

use jiff::Timestamp;
use openmind_core::access::{Role, RoleAt};
use openmind_core::contact::Email;
use openmind_core::id::{ContactPoint, Id, Person, RoleGrant};
use openmind_core::locale::Locale;

use crate::database::DbFault;

/// `Debug` prints no name.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonName {
    pub given: String,
    /// Empty for someone who has one name.
    pub family: String,
}

impl std::fmt::Debug for PersonName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PersonName(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewPerson {
    pub id: Id<Person>,
    pub name: PersonName,
    pub locale: Option<Locale>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignsIn {
    Yes,
    No,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEmail {
    pub id: Id<ContactPoint>,
    pub person: Id<Person>,
    pub email: Email,
    pub signs_in: SignsIn,
    pub verified_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mailbox {
    pub email: Email,
    /// The language they chose, if they did.
    pub language: Option<Locale>,
}

pub trait PeopleRepo {
    fn add(&self, person: &NewPerson, at: Timestamp) -> Result<(), DbFault>;
    fn name(&self, person: &Id<Person>) -> Result<Option<PersonName>, DbFault>;
    fn rename(&self, person: &Id<Person>, name: &PersonName, at: Timestamp) -> Result<(), DbFault>;

    fn mailbox(&self, person: &Id<Person>) -> Result<Option<Mailbox>, DbFault>;
    /// Its first email becomes the person's main one.
    fn add_email(&self, email: &NewEmail) -> Result<(), DbFault>;
    /// Who an address signs in: its owner, or else the first active adult who has it.
    fn who_signs_in(&self, email: &Email) -> Result<Option<Id<Person>>, DbFault>;
    /// The person proved that the address is theirs, so it signs them in from now on.
    fn confirm_email(
        &self,
        person: &Id<Person>,
        email: &Email,
        at: Timestamp,
    ) -> Result<(), DbFault>;

    fn roles(&self, person: &Id<Person>) -> Result<Vec<RoleAt>, DbFault>;
    /// A role in the whole company.
    fn add_company_role(
        &self,
        id: &Id<RoleGrant>,
        person: &Id<Person>,
        role: Role,
        at: Timestamp,
    ) -> Result<(), DbFault>;
}
