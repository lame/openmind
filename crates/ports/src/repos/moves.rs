//! Where a move stands, the "no"s it keeps, and the addresses that an instance had before.

use jiff::Timestamp;
use openmind_core::moving::{NewSide, OldSide};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

/// The most "no"s that one instance keeps while a move stands still.
pub const MOST_KEPT_NOES: u64 = 5_000;

/// Which side of a move this instance is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveNow {
    Old(OldSide),
    New(NewSide),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoKind {
    Email,
    Text,
}

/// A "no" that came while the instance was stopped or moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptNo {
    pub kind: NoKind,
    /// What makes it one for each person or phone number.
    pub about: String,
    pub request_json: String,
    pub at: Timestamp,
}

/// An address that this instance had before it moved here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovedFrom {
    pub address: String,
    pub at: Timestamp,
    /// Whether the old instance heard that this one works.
    pub is_told: bool,
}

pub trait MoveRepo {
    /// Where this instance stands in a move, of either side.
    fn current(&self) -> Result<Option<MoveNow>, DbFault>;
    /// `None` when there is no ticket on this instance.
    fn old(&self) -> Result<Option<OldSide>, DbFault>;
    /// `None` ends the old side's ticket.
    fn set_old(&self, old: Option<&OldSide>, now: Timestamp) -> Result<(), DbFault>;
    fn new_side(&self) -> Result<Option<NewSide>, DbFault>;
    fn set_new(&self, new: &NewSide, now: Timestamp) -> Result<(), DbFault>;
    /// Answers `false` when the table is full and this one is new.
    fn keep_no(&self, no: &KeptNo) -> Result<bool, DbFault>;
    fn kept_noes(&self) -> Result<Vec<KeptNo>, DbFault>;
    /// How many there were: 0 or 1.
    fn forget_no(&self, kind: NoKind, about: &str) -> Result<u64, DbFault>;
    fn came_from(&self) -> Result<Vec<MovedFrom>, DbFault>;
    fn add_came_from(&self, address: &str, at: Timestamp) -> Result<(), DbFault>;
    /// The old instance heard that this one works.
    fn tell_came_from(&self, address: &str) -> Result<(), DbFault>;
    /// Staff who may work here and can sign in only with a passkey.
    fn passkey_only_people(&self) -> Result<Vec<String>, DbFault>;
    /// The number of migrations the database has seen.
    fn steps_seen(&self) -> Result<u32, DbFault>;
}
