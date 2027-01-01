//! What a backup needs: the whole database at one moment, a place to keep it, and an empty
//! database to try it in.

use std::pin::Pin;

use async_trait::async_trait;
use futures_util::Stream;
use jiff::Timestamp;
use openmind_core::access::Actor;
use openmind_core::backup::{Contents, Line, Manifest, TableSum};
use openmind_core::id::{EffectRow, Id};
use openmind_core::ledger::Place;
use openmind_core::moving::NewSide;
use serde::{Deserialize, Serialize};

use crate::database::{DbFault, Made, Table};
use crate::repos::Repos;
use crate::repos::erasing::PersonErasure;
use crate::repos::moves::{KeptNo, MoveStood};
use crate::service::ServiceFault;

pub trait Copier {
    /// The number of migrations the database has seen.
    fn schema_version(&self) -> Result<u32, DbFault>;
    /// The number of migrations this release knows.
    fn knows_steps(&self) -> u32;
    /// Begins to read all of it. What changes from now on is handed out too, until the end.
    fn begin_copy(&self) -> Result<Box<dyn Copying + '_>, DbFault>;

    /// Hands out all of it in one go, without a pause.
    fn copy_out(&self, each: Each<'_>) -> Result<(), DbFault> {
        let mut copying = self.begin_copy()?;
        while copying.go_on(each)? {}
        copying.finish(each).map(drop)
    }
}

/// Where each line goes.
pub type Each<'a> = &'a mut dyn FnMut(Line<'_>) -> Result<(), DbFault>;

/// A copy that is being read. Whoever drops it before the end gives it up.
pub trait Copying {
    /// A little more, in one short transaction. Answers whether there is more to come.
    fn go_on(&mut self, each: Each<'_>) -> Result<bool, DbFault>;
    /// What changed since the last time. The copy shows this moment.
    /// It took in the ledger until the line that comes back.
    fn finish(self: Box<Self>, each: Each<'_>) -> Result<Place, DbFault>;
}

/// Lets others go first, who share the one thread with this work.
#[async_trait(?Send)]
pub trait Breath {
    async fn take(&self);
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

/// Hands in the next lines of a backup, in order.
pub type Feed<'a> = &'a mut dyn FnMut(Each<'_>) -> Result<(), DbFault>;

/// Gathers a backup beside what is there now. Nobody sees any of it until it takes the place.
pub trait Staging {
    /// Takes some lines, in one short transaction.
    fn take(&mut self, hand_in: Feed<'_>) -> Result<(), DbFault>;
    /// Adds a little more of what was gathered. Answers whether there is more. Nothing may be taken
    /// in once this began.
    fn sum_up(&mut self, into: &mut Contents) -> Result<bool, DbFault>;
}

/// What the tables of a backup are made of: the shape that its release gave them. It comes from the
/// database where the backup was tried, which the release itself filled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    /// Each after those that it points to.
    pub tables: Vec<Table>,
    pub made: Vec<Made>,
}

/// Builds the large tables from what was gathered, beside what is there now. Nobody sees any of it
/// until it takes the place.
pub trait Building {
    /// Does a little of it, in one short transaction. Answers whether there was anything to do.
    fn go_on(&mut self) -> Result<bool, DbFault>;
}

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

/// Who the bucket of the backups says was erased, with what stands for them.
pub type Erased<'a> = &'a [PersonErasure];

/// Carries the kept "no"s out through their own functions.
pub type CarryOut<'a> =
    &'a mut dyn FnMut(&dyn Repos, &[KeptNo], &Actor, Timestamp) -> Result<(), DbFault>;

/// Puts an old copy in the place of what is there now.
pub trait Replacer {
    /// Begins to gather a backup. What an earlier one left is thrown away.
    fn begin_staging(&self) -> Result<Box<dyn Staging + '_>, DbFault>;
    /// Begins to build what was gathered, in this shape.
    fn begin_building(&self, shape: &Shape) -> Result<Box<dyn Building + '_>, DbFault>;
    /// Throws away one thing that was gathered or built, or that made room for it. Answers whether
    /// there was one.
    fn clear_one(&self) -> Result<bool, DbFault>;
    /// What was gathered and built takes the place, if it has all tables of this shape. What was
    /// there before is put away, until [`Self::clear_one`] throws it away.
    ///
    /// All or nothing, and nobody sees anything in between. After an accident, what may have been
    /// done before is held.
    fn replace(
        &self,
        backup: (&Manifest, u64, &Shape),
        now: Timestamp,
        how: (How, Erased<'_>),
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

/// What a restore brought back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub tables: Vec<TableSum>,
    /// Before the steps that came after the backup.
    pub shape: Shape,
}

impl Found {
    /// Whether it is what the backup was made of.
    pub fn is_all_of(&self, manifest: &Manifest) -> bool {
        self.tables == manifest.tables
    }
}

/// An empty database in which a state is put together from a full copy and the changes after it.
#[async_trait(?Send)]
pub trait Bench {
    fn copier(&self) -> &dyn Copier;
    fn begin_staging(&self) -> Result<Box<dyn Staging + '_>, DbFault>;
    /// What was gathered becomes its true tables, if all rules hold. It had seen `from` steps, and
    /// the next ones run until it has seen `to`.
    async fn settle(&self, from: u32, to: u32) -> Result<(), DbFault>;
}

/// What a step is called, and what its text sums up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepName<'a> {
    pub name: &'a str,
    pub sha256: &'a str,
}

#[async_trait(?Send)]
pub trait Workshop {
    /// Wipes what was there before.
    async fn empty(&self) -> Result<Box<dyn Bench>, ServiceFault>;
    /// How many steps this release knows.
    fn knows(&self) -> u32;
    /// Whether this is the step that a database runs next that has seen so many.
    fn is_next(&self, seen: u32, step: StepName<'_>) -> bool;
}

/// An empty database of its own, which sends nothing and is wiped afterwards.
#[async_trait(?Send)]
pub trait TrialRestore {
    /// Restores a backup there, and answers what its tables hold then. `None` if it cannot be
    /// restored, which another try would not change.
    async fn run(&self, manifest: &Manifest) -> Result<Option<Found>, ServiceFault>;
}
