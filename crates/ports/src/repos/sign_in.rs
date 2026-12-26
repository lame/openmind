//! Codes on their way, and sessions.

use jiff::Timestamp;
use openmind_core::id::{AuthSession, Challenge, Id, Person};
use openmind_core::sign_in::{ChallengeFacts, Client, Proof};
use serde::Serialize;

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeKind {
    SetUp,
    EmailCode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewChallenge {
    pub id: Id<Challenge>,
    pub kind: ChallengeKind,
    /// A keyed hash of what it is about, such as an address.
    pub subject_hash: String,
    /// Sealed. What is needed to go on.
    pub sealed: Option<String>,
    pub language: Option<String>,
    pub tries_left: u8,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChallengeRow {
    pub id: Id<Challenge>,
    pub sealed: Option<String>,
    pub language: Option<String>,
    pub facts: ChallengeFacts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSession {
    pub id: Id<AuthSession>,
    pub person: Id<Person>,
    pub token_hash: String,
    pub client: Client,
    pub proof: Proof,
    pub strong_until: Option<Timestamp>,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRow {
    pub id: Id<AuthSession>,
    pub person: Id<Person>,
    pub client: Client,
    pub proof: Proof,
    pub strong_until: Option<Timestamp>,
    pub created_at: Timestamp,
    pub last_seen_at: Timestamp,
}

pub trait SignInRepo {
    fn add_challenge(&self, new: &NewChallenge) -> Result<(), DbFault>;
    fn challenge(
        &self,
        kind: ChallengeKind,
        id: &Id<Challenge>,
    ) -> Result<Option<ChallengeRow>, DbFault>;
    /// The newest one about a subject.
    fn challenge_about(
        &self,
        kind: ChallengeKind,
        subject_hash: &str,
    ) -> Result<Option<ChallengeRow>, DbFault>;
    /// How many about a subject end after a moment.
    fn count_challenges(
        &self,
        kind: ChallengeKind,
        subject_hash: &str,
        ending_after: Timestamp,
    ) -> Result<u32, DbFault>;
    fn spend_try(&self, id: &Id<Challenge>) -> Result<(), DbFault>;
    fn use_up(&self, id: &Id<Challenge>, at: Timestamp) -> Result<(), DbFault>;
    fn forget_challenges(&self, ended_before: Timestamp) -> Result<(), DbFault>;

    fn add_session(&self, new: &NewSession, at: Timestamp) -> Result<(), DbFault>;
    /// Only a session of an active person that is neither ended nor too old.
    fn session(&self, token_hash: &str, now: Timestamp) -> Result<Option<SessionRow>, DbFault>;
    fn sessions_of(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<SessionRow>, DbFault>;
    fn seen(
        &self,
        id: &Id<AuthSession>,
        at: Timestamp,
        expires_at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Ends a session of this person. Answers how many: none if it is not theirs.
    fn end_session(
        &self,
        person: &Id<Person>,
        id: &Id<AuthSession>,
        at: Timestamp,
    ) -> Result<u64, DbFault>;
}
