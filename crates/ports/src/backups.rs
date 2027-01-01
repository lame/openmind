//! What a backup needs: the whole database at one moment, a place to keep it, and an empty
//! database to try it in.

use std::pin::Pin;

use async_trait::async_trait;
use futures_util::Stream;
use jiff::Timestamp;
use openmind_core::access::Actor;
use openmind_core::backup::{Line, Manifest, TableSum};
use openmind_core::id::{EffectRow, Id, Person};
use openmind_core::moving::NewSide;

use crate::database::DbFault;
use crate::repos::Repos;
use crate::repos::erasing::Erasure;
use crate::repos::moves::{KeptNo, MoveStood};
use crate::service::ServiceFault;

pub trait Copier {
    /// The number of migrations the database has seen.
    fn schema_version(&self) -> Result<u32, DbFault>;
    /// The number of migrations this release knows.
    fn knows_steps(&self) -> u32;
    /// Hands out every row of every table, all of one moment. It is not async, so nothing can
    /// change in between.
    fn copy_out(
        &self,
        each: &mut dyn FnMut(Line<'_>) -> Result<(), DbFault>,
    ) -> Result<(), DbFault>;
}

/// A bucket that nobody else reads. All in it is sealed.
#[async_trait(?Send)]
pub trait Archive {
    /// The same name again replaces what was there, so it may be sent twice.
    async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), ServiceFault>;
    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault>;
    /// The names of all that start so.
    async fn names(&self, start: &str) -> Result<Vec<String>, ServiceFault>;
    /// Removes all whose name starts so.
    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault>;
    /// Removes one by its exact name. One that is not there is fine.
    async fn remove(&self, name: &str) -> Result<(), ServiceFault>;
}

/// One name in a page of a bucket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BucketEntry {
    pub name: String,
    pub size_bytes: u64,
    /// The checksum that the bucket gives.
    pub etag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BucketPage {
    pub items: Vec<BucketEntry>,
    /// The opaque cursor for the next page, if there is one.
    pub cursor: Option<String>,
}

pub type ObjectBytes = Pin<Box<dyn Stream<Item = Result<Vec<u8>, ServiceFault>>>>;

/// One object of a bucket, streamed.
pub struct BucketObject {
    pub etag: String,
    pub size_bytes: u64,
    pub bytes: ObjectBytes,
}

impl std::fmt::Debug for BucketObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BucketObject(..)")
    }
}

/// A bucket as a move reads it: pages of names and the bytes of one object.
#[async_trait(?Send)]
pub trait BucketObjects {
    async fn page(&self, cursor: Option<&str>, at_most: u32) -> Result<BucketPage, ServiceFault>;
    async fn object(&self, name: &str) -> Result<Option<BucketObject>, ServiceFault>;
}

/// Hands in every line of a backup, in order.
pub type Feed<'a> =
    &'a mut dyn FnMut(&mut dyn FnMut(Line<'_>) -> Result<(), DbFault>) -> Result<(), DbFault>;

/// What a restore holds back, because it may have been done before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// By kind, such as `SendReceipt`.
    pub messages: Vec<(String, u64)>,
    /// Jobs that do nothing until a person has looked.
    pub jobs_stand_still: bool,
}

/// What came of a restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replaced {
    /// Memberships whose bills a person has to look at first.
    pub memberships_held: u64,
    /// Whether what was paid, sent, refused or taken away since then is still known. It is not if
    /// the database was broken, or was of a new instance.
    pub knows_today: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldGoes {
    /// All of it goes out now.
    Out,
    /// None of it ever does.
    Away,
}

/// What came of a replace that did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaceFault {
    /// The database could not do it.
    Db(DbFault),
    /// The move stood differently from what the restore expected, so nothing changed.
    Moving,
}

impl From<DbFault> for ReplaceFault {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl std::fmt::Display for ReplaceFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Db(fault) => fault.fmt(f),
            Self::Moving => f.write_str("the move stood differently"),
        }
    }
}

impl std::error::Error for ReplaceFault {}

/// How a copy takes the place of what is there now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    /// An old backup after a loss. What may have been done since is held. The move must still
    /// stand as it did when the restore was decided.
    AfterAccident(MoveStood),
    /// A move from another instance, where nothing happened since the copy.
    Move(Box<MovedHere>),
}

/// Where a copy comes from, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovedHere {
    pub old_address: String,
    /// The sealed `EMAIL_FROM` chosen for the new instance, if another was chosen.
    pub email_from: Option<String>,
    pub new_side: NewSide,
}

/// The lines of a copy, and how they take the place of what is there now.
pub struct Replacement<'a> {
    pub how: How,
    /// Who the bucket of the backups says was erased, with what stands for them.
    pub erased: &'a [(Id<Person>, Erasure)],
    pub feed: Feed<'a>,
}

impl std::fmt::Debug for Replacement<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Replacement(..)")
    }
}

/// Puts an old copy in the place of what is there now.
/// Carries the kept "no"s out through their own functions.
pub type CarryOut<'a> =
    &'a mut dyn FnMut(&dyn Repos, &[KeptNo], &Actor, Timestamp) -> Result<(), DbFault>;

pub trait Replacer {
    /// All or nothing, and nobody sees anything in between. After an accident, what may have been
    /// done before is held.
    fn replace(
        &self,
        manifest: &Manifest,
        size_bytes: u64,
        now: Timestamp,
        replacement: Replacement<'_>,
    ) -> Result<Replaced, ReplaceFault>;
    fn held(&self) -> Result<Held, DbFault>;
    /// A person has looked. The jobs go on in both cases.
    fn let_go(&self, goes: HeldGoes, now: Timestamp) -> Result<(), DbFault>;
    /// Starts a move that arrived. Ends the move and carries out what waits, in this transaction.
    fn start(
        &self,
        now: Timestamp,
        noes: &[KeptNo],
        new_id: &mut dyn FnMut() -> Result<Id<EffectRow>, DbFault>,
        carry_out: CarryOut<'_>,
    ) -> Result<(), DbFault>;
    /// Takes a new side that did not go through back to an empty database, keeping the move in
    /// `side` as it stands.
    fn throw_away(&self, now: Timestamp, side: &NewSide) -> Result<(), DbFault>;
}

/// An empty database of its own, which sends nothing and is wiped afterwards.
#[async_trait(?Send)]
pub trait TrialRestore {
    /// Restores a backup there, and answers what its tables hold then. `None` if it cannot be
    /// restored, which another try would not change.
    async fn run(&self, manifest: &Manifest) -> Result<Option<Vec<TableSum>>, ServiceFault>;
}
