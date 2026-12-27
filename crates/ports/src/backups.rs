//! What a backup needs: the whole database at one moment, a place to keep it, and an empty
//! database to try it in.

use async_trait::async_trait;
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
    /// Removes all whose name starts so.
    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault>;
}

/// An empty database of its own, which sends nothing and is wiped afterwards.
#[async_trait(?Send)]
pub trait TrialRestore {
    /// Restores a backup there, and answers what its tables hold then. `None` if it cannot be
    /// restored, which another try would not change.
    async fn run(&self, manifest: &Manifest) -> Result<Option<Vec<TableSum>>, ServiceFault>;
}
