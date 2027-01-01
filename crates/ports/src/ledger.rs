//! The copy of every change that is kept with another company, and what the sender remembers of it
//! (`docs/design/31-ledger.md`).

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::id::{Generation, Id};
use openmind_core::ledger::Said;

use crate::database::DbFault;
use crate::service::ServiceFault;

/// What became of a file that was added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Now,
    /// The very same one is there already, because an answer got lost.
    Before,
    /// Another one has its name. It stays as it is.
    Taken,
}

/// Storage at another company, where we can add files and never change or remove one.
#[async_trait(?Send)]
pub trait Ledger {
    /// Nobody can remove the file until that time.
    async fn add(
        &self,
        name: &str,
        bytes: &[u8],
        locked_until: Timestamp,
    ) -> Result<Added, ServiceFault>;
    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault>;
    /// The names that begin so, in their order, after this one. Not all of them if there are many.
    async fn names_after(
        &self,
        start: &str,
        after: Option<&str>,
    ) -> Result<Vec<String>, ServiceFault>;
}

/// Where the sender is in its generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sending {
    pub generation: Id<Generation>,
    pub begun_at: Timestamp,
    /// The line before its first one. A full copy from before that does not belong to it.
    pub begins_after: i64,
    /// The place of the next file, or of the one that is on its way.
    pub next_place: u64,
    /// Of the last file that arrived.
    pub before_sha256: Option<String>,
    pub arrived_at: Option<Timestamp>,
    /// Since the last file that arrived.
    pub tries: u32,
    pub next_try_at: Timestamp,
    /// The moment that the newest full copy there shows.
    pub copied_at: Option<Timestamp>,
    pub copy_next_at: Timestamp,
    /// When a backup was last asked for, because there was none to copy.
    pub copy_asked_at: Option<Timestamp>,
    /// When the tables and triggers were last compared. `None` if not in this generation.
    pub looked_over_at: Option<Timestamp>,
}

/// Makes the next file of some lines.
pub type Pack<'a> = &'a dyn Fn(&Sending, &[(i64, Said)]) -> Result<Vec<u8>, DbFault>;

/// What the database remembers for the sender. Each is a transaction of its own.
pub trait LedgerBook {
    /// `None` if nothing is being sent, also because a restore ended the generation.
    fn sending(&self) -> Result<Option<Sending>, DbFault>;
    /// From here on every change is kept until it has arrived.
    fn begin(&self, generation: &Id<Generation>, now: Timestamp) -> Result<(), DbFault>;
    /// Nothing is kept for the sender any more. That it was once on is remembered.
    fn turn_off(&self, now: Timestamp) -> Result<(), DbFault>;
    /// Keeps the next file until it has arrived, so that every try sends the same bytes. Without a
    /// change there is none, unless an empty one is wanted. Answers whether there is one.
    fn pack(&self, also_empty: bool, pack: Pack<'_>) -> Result<bool, DbFault>;
    /// The file that is on its way.
    fn packed(&self) -> Result<Option<Vec<u8>>, DbFault>;
    /// It is there. Its lines go.
    fn arrived(&self, sha256: &str, now: Timestamp) -> Result<(), DbFault>;
    fn failed(&self, next_try_at: Timestamp) -> Result<(), DbFault>;
    /// Whether nothing changed unseen. If something did, this generation is over.
    fn look_over(&self, now: Timestamp) -> Result<bool, DbFault>;
    /// Whether what the installation was given can't be right, for whoever looks after it.
    fn settings_are(&self, wrong_since: Option<Timestamp>) -> Result<(), DbFault>;
    /// A full copy that shows this moment is there.
    fn copied(&self, shows: Timestamp, next_at: Timestamp) -> Result<(), DbFault>;
    fn copy_later(&self, next_at: Timestamp, asked_at: Option<Timestamp>) -> Result<(), DbFault>;
}
