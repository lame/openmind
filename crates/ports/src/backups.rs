//! What a backup needs: the whole database at one moment, a place to keep it, and an empty
//! database to try it in.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::backup::{Line, Manifest, TableSum};

use crate::database::DbFault;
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

/// Puts an old copy in the place of what is there now.
pub trait Replacer {
    /// All or nothing, and nobody sees anything in between. What may have been done before is held.
    fn replace(
        &self,
        manifest: &Manifest,
        size_bytes: u64,
        now: Timestamp,
        feed: Feed<'_>,
    ) -> Result<Replaced, DbFault>;
    fn held(&self) -> Result<Held, DbFault>;
    /// A person has looked. The jobs go on in both cases.
    fn let_go(&self, goes: HeldGoes, now: Timestamp) -> Result<(), DbFault>;
}

/// An empty database of its own, which sends nothing and is wiped afterwards.
#[async_trait(?Send)]
pub trait TrialRestore {
    /// Restores a backup there, and answers what its tables hold then. `None` if it cannot be
    /// restored, which another try would not change.
    async fn run(&self, manifest: &Manifest) -> Result<Option<Vec<TableSum>>, ServiceFault>;
}
