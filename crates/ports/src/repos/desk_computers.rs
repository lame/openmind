//! The computers at the front desk that a studio trusts, the PINs of whoever works there, and who
//! stands at one now.

use jiff::Timestamp;
use openmind_core::id::{AuthSession, DeskComputer, Id, Person, Studio};
use openmind_core::password::PasswordHash;
use openmind_core::sign_in::Proof;

use crate::database::DbFault;
use crate::repos::sign_in::SessionRow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewComputer {
    pub id: Id<DeskComputer>,
    pub studio: Id<Studio>,
    pub name: String,
    pub secret_hash: String,
    pub lock_minutes: u32,
    pub added_by: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputerRow {
    pub id: Id<DeskComputer>,
    pub studio: Id<Studio>,
    pub name: String,
    pub lock_minutes: u32,
    pub added_at: Timestamp,
    pub used_at: Timestamp,
    /// Since when wrong PINs are counted, and how many there were.
    pub wrong: (Timestamp, u32),
    pub shut_at: Option<Timestamp>,
    /// The first name of whoever stands there now.
    pub at_it: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinRow {
    pub hash: PasswordHash,
    pub set_at: Timestamp,
    /// In a row.
    pub wrong: u32,
    pub waits_until: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTurn {
    pub id: Id<AuthSession>,
    pub computer: Id<DeskComputer>,
    pub person: Id<Person>,
    pub token_hash: String,
    pub proof: Proof,
    pub full_until: Timestamp,
    pub strong_until: Timestamp,
    pub ends_at: Timestamp,
}

/// Someone at a computer now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnRow {
    pub session: SessionRow,
    /// Whether it began with a PIN.
    pub by_pin: bool,
    pub full_until: Timestamp,
    pub studio: Id<Studio>,
    pub computer_name: String,
    pub lock_minutes: u32,
}

/// Whose turn ended, and which.
pub type EndedTurn = (Id<Person>, Id<AuthSession>);

pub trait DeskComputerRepo {
    fn add_computer(&self, new: &NewComputer, at: Timestamp) -> Result<(), DbFault>;
    /// By the hash of its secret. Only one that still counts.
    fn computer_of(&self, hash: &str, now: Timestamp) -> Result<Option<ComputerRow>, DbFault>;
    /// Those of a studio that still count.
    fn computers(&self, studio: &Id<Studio>, now: Timestamp) -> Result<Vec<ComputerRow>, DbFault>;
    fn change_computer(
        &self,
        id: &Id<DeskComputer>,
        name: &str,
        lock_minutes: u32,
    ) -> Result<(), DbFault>;
    /// How many wrong PINs there were since a moment.
    fn count_wrong(
        &self,
        id: &Id<DeskComputer>,
        since: Timestamp,
        wrong: u32,
    ) -> Result<(), DbFault>;
    fn shut(&self, id: &Id<DeskComputer>, at: Timestamp) -> Result<(), DbFault>;
    /// After it was shut. The wrong PINs are forgotten.
    fn open(&self, id: &Id<DeskComputer>) -> Result<(), DbFault>;
    fn end_computer(&self, id: &Id<DeskComputer>, at: Timestamp) -> Result<(), DbFault>;

    fn pin(&self, person: &Id<Person>) -> Result<Option<PinRow>, DbFault>;
    /// Everyone who has one.
    fn with_pin(&self) -> Result<Vec<Id<Person>>, DbFault>;
    fn set_pin(
        &self,
        person: &Id<Person>,
        hash: &PasswordHash,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn remove_pin(&self, person: &Id<Person>) -> Result<(), DbFault>;
    /// Ends their turns that began with a PIN, but for one. Answers which.
    fn end_turns_by_pin(
        &self,
        person: &Id<Person>,
        keep: Option<&Id<AuthSession>>,
        at: Timestamp,
    ) -> Result<Vec<Id<AuthSession>>, DbFault>;
    /// How many wrong ones there were in a row, and when the next one counts.
    fn note_tries(
        &self,
        person: &Id<Person>,
        wrong: u32,
        waits_until: Option<Timestamp>,
    ) -> Result<(), DbFault>;

    /// The computer was used then.
    fn add_turn(&self, new: &NewTurn, at: Timestamp) -> Result<(), DbFault>;
    /// Only one of an active person, at a computer that still counts, that nobody locked and that did
    /// not lock itself.
    fn turn(&self, token_hash: &str, now: Timestamp) -> Result<Option<TurnRow>, DbFault>;
    fn turn_named(&self, id: &Id<AuthSession>, now: Timestamp) -> Result<Option<TurnRow>, DbFault>;
    /// Someone touched it.
    fn touched(&self, id: &Id<AuthSession>, at: Timestamp) -> Result<(), DbFault>;
    /// Whoever stands there stands there no more. Answers whose turns it ended.
    fn end_turns_at(
        &self,
        computer: &Id<DeskComputer>,
        at: Timestamp,
    ) -> Result<Vec<EndedTurn>, DbFault>;
}
