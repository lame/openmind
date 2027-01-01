//! The moments of the last 30 days that the platform can bring a database back to.

use async_trait::async_trait;

use crate::database::DbFault;

/// The platform's own name for a moment. Only the same database understands it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark(pub String);

#[async_trait(?Send)]
pub trait Moments {
    /// The moment that is now.
    async fn current(&self) -> Result<Bookmark, DbFault>;
}
