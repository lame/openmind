//! What people prove who they are with.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::passkey::PublicPasskey;
use openmind_core::password::PasswordHash;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authenticator {
    pub secret_sealed: String,
    /// The step of the last code that was used.
    pub last_step: i64,
    /// `None` until the person has shown that their app works.
    pub confirmed_at: Option<Timestamp>,
    /// A new app that waits for its first code, while the confirmed one keeps counting.
    pub next_sealed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passkey {
    pub key: PublicPasskey,
    pub person: Id<Person>,
    /// What the person calls it, such as the name of a phone.
    pub label: String,
    pub created_at: Timestamp,
    pub last_used_at: Option<Timestamp>,
}

pub trait FactorRepo {
    fn password(&self, person: &Id<Person>) -> Result<Option<PasswordHash>, DbFault>;
    fn set_password(
        &self,
        person: &Id<Person>,
        hash: &PasswordHash,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn remove_password(&self, person: &Id<Person>) -> Result<(), DbFault>;

    fn authenticator(&self, person: &Id<Person>) -> Result<Option<Authenticator>, DbFault>;
    /// Takes the place of one that was not confirmed.
    fn start_authenticator(&self, person: &Id<Person>, sealed: &str) -> Result<(), DbFault>;
    /// Keeps a new app beside the confirmed one, until its first code is shown.
    fn start_other_authenticator(&self, person: &Id<Person>, sealed: &str) -> Result<(), DbFault>;
    /// Makes the waiting app the one that counts.
    fn take_other_authenticator(
        &self,
        person: &Id<Person>,
        step: i64,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Notes that a code was used, and with the first one, that the app works.
    fn use_authenticator(
        &self,
        person: &Id<Person>,
        step: i64,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn remove_authenticator(&self, person: &Id<Person>) -> Result<(), DbFault>;

    fn passkey(&self, credential_id: &str) -> Result<Option<Passkey>, DbFault>;
    fn passkeys_of(&self, person: &Id<Person>) -> Result<Vec<Passkey>, DbFault>;
    fn add_passkey(&self, new: &Passkey) -> Result<(), DbFault>;
    fn use_passkey(
        &self,
        credential_id: &str,
        sign_count: u32,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Answers how many: none if it is not theirs.
    fn remove_passkey(&self, person: &Id<Person>, credential_id: &str) -> Result<u64, DbFault>;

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
