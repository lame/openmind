//! What people prove who they are with.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::password::PasswordHash;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authenticator {
    pub secret_sealed: String,
    /// The step of the last code that was used.
    pub last_step: i64,
    /// `None` until the person has shown that their app works.
    pub confirmed_at: Option<Timestamp>,
}

pub trait FactorRepo {
    fn password(&self, person: &Id<Person>) -> Result<Option<PasswordHash>, DbFault>;
    fn set_password(
        &self,
        person: &Id<Person>,
        hash: &PasswordHash,
        at: Timestamp,
    ) -> Result<(), DbFault>;

    fn authenticator(&self, person: &Id<Person>) -> Result<Option<Authenticator>, DbFault>;
    /// Takes the place of one that was not confirmed.
    fn start_authenticator(&self, person: &Id<Person>, sealed: &str) -> Result<(), DbFault>;
    /// Notes that a code was used, and with the first one, that the app works.
    fn use_authenticator(
        &self,
        person: &Id<Person>,
        step: i64,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn remove_authenticator(&self, person: &Id<Person>) -> Result<(), DbFault>;

    fn recovery_codes_left(&self, person: &Id<Person>) -> Result<u32, DbFault>;
    /// Replaces all of them.
    fn set_recovery_codes(&self, person: &Id<Person>, hashes: &[String]) -> Result<(), DbFault>;
    /// Answers how many codes that used up: none if it is wrong or was used.
    fn use_recovery_code(
        &self,
        person: &Id<Person>,
        hash: &str,
        at: Timestamp,
    ) -> Result<u64, DbFault>;
}
