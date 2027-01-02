//! The photos of people: what the database knows of them.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};

use super::media::FileRow;
use crate::database::DbFault;

pub trait PhotoRepo {
    fn photo(&self, person: &Id<Person>) -> Result<Option<FileRow>, DbFault>;
    /// For someone who has none.
    fn add_photo(&self, person: &Id<Person>, file: &FileRow, at: Timestamp) -> Result<(), DbFault>;
    /// With what is known of its file. The bytes are deleted by whoever asks.
    fn remove_photo(&self, person: &Id<Person>) -> Result<(), DbFault>;
}
