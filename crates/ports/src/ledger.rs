//! The copy of every change that is kept with another company, and what the sender remembers of it
//! (`docs/design/31-ledger.md`).

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::id::{Backup, Generation, Id, Person};
use openmind_core::ledger::Said;

use serde::{Deserialize, Serialize};

use crate::database::DbFault;
use crate::repos::erasing::KeptNote;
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

/// One file as it was once written. Nothing goes at once there, so what was marked as replaced, or
/// written over by someone else, can still be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writing {
    pub name: String,
    /// Tells it from others with the same name.
    pub version: String,
    /// By the clock over there.
    pub at: Timestamp,
}

/// Storage at another company, where we can add files and never change or remove one.
#[async_trait(?Send)]
pub trait Ledger {
    /// The name of the place itself. Another one holds nothing of what was sent before.
    fn place(&self) -> &str;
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
    /// The same, with every writing of each name, also of those that were marked. The oldest of a
    /// name comes first.
    async fn writings_after(
        &self,
        start: &str,
        after: Option<&str>,
    ) -> Result<Vec<Writing>, ServiceFault>;
    async fn read_writing(&self, writing: &Writing) -> Result<Option<Vec<u8>>, ServiceFault>;
    /// Marks these as replaced, a thousand at most. They can still be read, until the other
    /// company's own rule removes them.
    async fn replaced(&self, names: &[String]) -> Result<(), ServiceFault>;
    /// Nobody can remove the file until that time. It never makes the time shorter.
    async fn lock(&self, name: &str, until: Timestamp) -> Result<(), ServiceFault>;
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

/// What is known of the files that are there. It is remembered, and could be found out again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Care {
    pub generation: Id<Generation>,
    /// Those that this database wrote before.
    #[serde(default)]
    pub before: Vec<Id<Generation>>,
    /// The last full copy that was proven, or else the first one.
    pub base: Option<Id<Backup>>,
    /// The files with changes before this place are not needed after that copy.
    pub needed_from: u64,
    pub prove_next_at: Option<Timestamp>,
    /// How many proofs did not come to an end since the last one that did.
    #[serde(default)]
    pub proof_tries: u32,
    /// Until it is settled nothing is marked.
    pub failed: Option<FailedProof>,
    /// Since when something is to be marked as replaced. Nothing is, if it is not there.
    pub marks_since: Option<Timestamp>,
    /// Since when a note of a deleted client can't be sent.
    pub notes_since: Option<Timestamp>,
    /// Since when an uploaded file is missing in one of the two places.
    #[serde(default)]
    pub files_since: Option<Timestamp>,
    /// The last part that was brought to where it was missing, if there are more.
    #[serde(default)]
    pub files_after: Option<String>,
    /// One of those before it could not be.
    #[serde(default)]
    pub files_went_wrong: bool,
    /// When all uploaded files last got a longer lock.
    #[serde(default)]
    pub files_locked_at: Option<Timestamp>,
    /// The last one that did, if there is more to do.
    #[serde(default)]
    pub files_locked_after: Option<String>,
    /// When all that is needed last got a longer lock.
    pub locked_at: Option<Timestamp>,
    /// The last name that did, if there is more to do.
    pub locked_after: Option<String>,
    pub next_at: Timestamp,
}

/// A full copy was not what the one before and the changes since make.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedProof {
    pub generation: Id<Generation>,
    pub at: Timestamp,
    /// The tables that differ, or the file that is missing.
    pub what: String,
}

impl Care {
    /// `last`: what was known of the generation before this one.
    pub fn new(generation: Id<Generation>, last: Option<Self>) -> Self {
        let (mut before, mut failed) = (Vec::new(), None);
        let (mut files_since, mut files_locked_at) = (None, None);
        if let Some(last) = last {
            // The uploaded files belong to no generation.
            files_since = last.files_since;
            files_locked_at = last.files_locked_at;
            before = last.before;
            before.push(last.generation);
            // A fault that no person has seen yet stays, and with it all that is older.
            failed = last.failed;
        }
        Self {
            generation,
            before,
            base: None,
            needed_from: 0,
            prove_next_at: None,
            proof_tries: 0,
            failed,
            // The first copy is not proven, so it replaces nothing.
            marks_since: None,
            notes_since: None,
            files_since,
            files_after: None,
            files_went_wrong: false,
            files_locked_at,
            files_locked_after: None,
            locked_at: None,
            locked_after: None,
            next_at: Timestamp::MIN,
        }
    }
}

/// Makes the next file of some lines.
pub type Pack<'a> = &'a dyn Fn(&Sending, &[(i64, Said)]) -> Result<Vec<u8>, DbFault>;

/// What the database remembers for the sender. Each is a transaction of its own.
pub trait LedgerBook {
    /// `None` if nothing is being sent, also because a restore ended the generation.
    fn sending(&self) -> Result<Option<Sending>, DbFault>;
    /// From here on every change is kept until it has arrived there. In another place than before
    /// nothing is known of any file.
    fn begin(
        &self,
        generation: &Id<Generation>,
        place: &str,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// Where it was sent until now. `None` if that was not written down.
    fn place(&self) -> Result<Option<String>, DbFault>;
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
    /// Also of an earlier generation.
    fn care(&self) -> Result<Option<Care>, DbFault>;
    /// `false` if another generation has begun meanwhile. Then it is of no use any more.
    fn keep_care(&self, care: &Care) -> Result<bool, DbFault>;
    /// Notes of deleted people that the ledger does not have yet.
    ///
    /// They come in the order of the people, after this one.
    fn unsent_notes(&self, after: Option<&Id<Person>>, most: u32)
    -> Result<Vec<KeptNote>, DbFault>;
    fn note_sent(&self, note: &KeptNote) -> Result<(), DbFault>;
    fn forget_care(&self) -> Result<(), DbFault>;
}
