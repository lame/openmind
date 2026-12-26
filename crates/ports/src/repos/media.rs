//! Pictures: what the database knows of them.

use jiff::Timestamp;
use openmind_core::id::{Id, MediaItem, StoredFile};
use openmind_core::picture::PictureKind;
use openmind_core::social::PeopleShown;

use super::Saved;
use super::marketing::Kept;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    pub id: Id<StoredFile>,
    pub kind: PictureKind,
    pub bytes: u32,
    /// Two files with the same mark are the same.
    pub mark: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaRow {
    pub id: Id<MediaItem>,
    pub file: FileRow,
    pub title: String,
    pub alt_text: String,
    pub people: PeopleShown,
    pub credit: String,
    pub width: u32,
    pub height: u32,
    pub kept: Kept,
    pub version: u32,
}

pub trait MediaRepo {
    /// The newest first, without the removed ones.
    fn list(&self) -> Result<Vec<MediaRow>, DbFault>;
    /// Also a removed one, because old posts still name it.
    fn get(&self, media: &Id<MediaItem>) -> Result<Option<MediaRow>, DbFault>;
    fn add(&self, media: &MediaRow, at: Timestamp) -> Result<(), DbFault>;
    /// What people write about it. Writes only if the version is still that of the row, and adds
    /// one to it.
    fn change(&self, media: &MediaRow) -> Result<Saved, DbFault>;
    /// Whether a post has it that is not out yet.
    fn is_in_use(&self, media: &Id<MediaItem>) -> Result<bool, DbFault>;
    fn remove(&self, media: &Id<MediaItem>, at: Timestamp) -> Result<(), DbFault>;
}
