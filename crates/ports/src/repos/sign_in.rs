//! Codes on their way, and sessions.

use jiff::Timestamp;
use openmind_core::id::{AuthSession, Challenge, Id, Person};
use openmind_core::linked::LinkedApp;
use openmind_core::outside::Provider;
use openmind_core::sign_in::{ChallengeFacts, Client, CodesSent, Proof};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeKind {
    SetUp,
    EmailCode,
    /// Counts wrong passwords.
    Password,
    SecondStep,
    PasskeyRegister,
    PasskeySignIn,
    OutsideSignIn,
    /// Someone connects apps of the studio.
    ConnectApp,
    /// Someone who is signed in adds an address of theirs.
    NewAddress,
}

/// What is needed to go on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChallengeData {
    /// The address a code goes to.
    pub sealed: Option<String>,
    pub language: Option<String>,
    /// The address of our pages where a code is typed, to be named in the email.
    pub typed_at: Option<String>,
    /// Who got the first step right.
    pub person: Option<Id<Person>>,
    /// Someone who is signed in already, and shows a second factor again.
    pub session: Option<Id<AuthSession>>,
    /// The service someone went to.
    pub provider: Option<Provider>,
    /// The apps someone connects. All are of one provider.
    pub apps: Vec<LinkedApp>,
}

/// Keyed hashes of what someone asks a code for.
#[derive(Clone, Copy, Debug)]
pub struct CodeAsked<'a> {
    /// Of the address.
    pub subject: &'a str,
    /// Of the address together with the network that asks.
    pub from: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewChallenge {
    pub id: Id<Challenge>,
    pub kind: ChallengeKind,
    /// A keyed hash of what it is about, such as an address.
    pub subject_hash: String,
    /// Of a code: a keyed hash of the address together with the network that asked for it.
    pub from_hash: Option<String>,
    pub data: ChallengeData,
    pub tries_left: u8,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChallengeRow {
    pub id: Id<Challenge>,
    pub data: ChallengeData,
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
    /// The codes about a subject that end after a moment.
    fn codes_sent(
        &self,
        kind: ChallengeKind,
        asked: CodeAsked<'_>,
        ending_after: Timestamp,
    ) -> Result<CodesSent, DbFault>;
    /// How many about a subject end after a moment, had a wrong try and never ended well.
    fn count_failed(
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
    fn strengthen(
        &self,
        id: &Id<AuthSession>,
        proof: Proof,
        strong_until: Timestamp,
    ) -> Result<(), DbFault>;
    /// Answers which ones it ended.
    fn end_other_sessions(
        &self,
        person: &Id<Person>,
        keep: Option<&Id<AuthSession>>,
        at: Timestamp,
    ) -> Result<Vec<Id<AuthSession>>, DbFault>;
    /// Ends a session of this person. Answers how many: none if it is not theirs.
    fn end_session(
        &self,
        person: &Id<Person>,
        id: &Id<AuthSession>,
        at: Timestamp,
    ) -> Result<u64, DbFault>;
}
