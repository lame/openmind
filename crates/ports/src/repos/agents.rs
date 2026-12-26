//! Programs, what people let them do, and the tokens they hold.

use jiff::Timestamp;
use openmind_core::access::ApiScope;
use openmind_core::agent::Program;
use openmind_core::id::{ApiGrant, Id, Person};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgramKind {
    /// It describes itself at its own address.
    MetadataDocument,
    /// Someone who runs the company wrote it down here.
    Registered,
    /// A server with a key, which no browser takes part in.
    Key,
}

#[derive(Clone, Debug)]
pub struct NewGrant {
    pub id: Id<ApiGrant>,
    pub program: String,
    pub person: Id<Person>,
    pub scopes: Vec<ApiScope>,
    pub at: Timestamp,
    pub expires_at: Timestamp,
}

/// One that still holds: of an active person, neither ended nor too old.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantRow {
    pub id: Id<ApiGrant>,
    pub program: String,
    pub program_name: String,
    pub kind: ProgramKind,
    pub person: Id<Person>,
    pub person_name: String,
    pub scopes: Vec<ApiScope>,
    /// Which refresh token is the current one.
    pub refresh_number: u32,
    pub refreshed_at: Option<Timestamp>,
    pub granted_at: Timestamp,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Timestamp,
}

/// What a program brings back from the person's browser. Kept only as a hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthCode {
    pub grant: Id<ApiGrant>,
    pub challenge: String,
    pub returns_to: String,
    pub resource: String,
    pub expires_at: Timestamp,
    pub used_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessToken {
    pub grant: Id<ApiGrant>,
    /// The address it is good for.
    pub resource: String,
    pub expires_at: Timestamp,
}

pub trait AgentRepo {
    /// One that was written down here.
    fn program(&self, id: &str) -> Result<Option<Program>, DbFault>;
    fn programs(&self) -> Result<Vec<Program>, DbFault>;
    /// Adds it, or takes over what it says of itself now.
    fn save_program(
        &self,
        program: &Program,
        kind: ProgramKind,
        by: &Id<Person>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// With all that people let it do.
    fn archive_program(&self, id: &str, at: Timestamp) -> Result<(), DbFault>;

    fn add_grant(&self, new: &NewGrant) -> Result<(), DbFault>;
    fn grant(&self, id: &Id<ApiGrant>, now: Timestamp) -> Result<Option<GrantRow>, DbFault>;
    /// Those in use, the newest first: of one person, or all.
    fn grants(&self, of: Option<&Id<Person>>, now: Timestamp) -> Result<Vec<GrantRow>, DbFault>;
    fn end_grant(&self, id: &Id<ApiGrant>, at: Timestamp) -> Result<(), DbFault>;
    /// Those of one person, or of everyone.
    fn end_grants(&self, of: Option<&Id<Person>>, now: Timestamp) -> Result<(), DbFault>;
    fn set_refresh(&self, id: &Id<ApiGrant>, number: u32, at: Timestamp) -> Result<(), DbFault>;
    fn used(&self, id: &Id<ApiGrant>, at: Timestamp) -> Result<(), DbFault>;

    fn add_code(&self, hash: &str, code: &AuthCode) -> Result<(), DbFault>;
    fn code(&self, hash: &str) -> Result<Option<AuthCode>, DbFault>;
    fn use_code(&self, hash: &str, at: Timestamp) -> Result<(), DbFault>;

    fn add_token(&self, hash: &str, token: &AccessToken) -> Result<(), DbFault>;
    /// Only one that is not too old.
    fn token(&self, hash: &str, now: Timestamp) -> Result<Option<AccessToken>, DbFault>;
    /// Codes and tokens that ended.
    fn forget(&self, ended_before: Timestamp) -> Result<(), DbFault>;
}
