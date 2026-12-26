//! Keeping files, such as pictures and clips. The database knows what a file is; only its bytes
//! are here.

use async_trait::async_trait;
use openmind_core::id::{Id, StoredFile};

use crate::service::{ServiceFault, Written};

/// A file is kept in parts, because a clip is more than fits in memory. A picture has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePart {
    pub file: Id<StoredFile>,
    /// From 0.
    pub number: u32,
}

/// Keeping the same part again does no harm.
#[async_trait(?Send)]
pub trait Files {
    async fn put(&self, part: &FilePart, bytes: Vec<u8>) -> Written<()>;
    /// `None` when it is not there.
    async fn get(&self, part: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault>;
    /// One that is not there is deleted already.
    async fn delete(&self, part: &FilePart) -> Written<()>;
}
