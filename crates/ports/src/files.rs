//! Keeping files, such as pictures. The database knows what a file is; only its bytes are here.

use async_trait::async_trait;
use openmind_core::id::{Id, StoredFile};

use crate::service::{ServiceFault, Written};

/// Keeping the same file again does no harm.
#[async_trait(?Send)]
pub trait Files {
    async fn put(&self, file: &Id<StoredFile>, bytes: Vec<u8>) -> Written<()>;
    /// `None` when it is not there.
    async fn get(&self, file: &Id<StoredFile>) -> Result<Option<Vec<u8>>, ServiceFault>;
    /// One that is not there is deleted already.
    async fn delete(&self, file: &Id<StoredFile>) -> Written<()>;
}
