//! Pictures: what the database knows of them.

use std::num::NonZeroU32;

use jiff::Timestamp;
use openmind_core::id::{Id, MediaItem, StoredFile};
use openmind_core::media::MediaKind;
use openmind_core::social::PeopleShown;

use serde::{Deserialize, Serialize};

use super::Saved;
use super::marketing::Kept;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    pub id: Id<StoredFile>,
    pub kind: MediaKind,
    pub bytes: u32,
    /// Two files with the same mark are the same.
    pub mark: String,
    pub clip: Option<ClipFacts>,
}

/// What a clip has and a picture has not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipFacts {
    pub seconds: u32,
    /// Every part but the last is this long.
    pub part_bytes: NonZeroU32,
}

impl FileRow {
    /// How long each part is. A picture has one.
    pub fn part_bytes(&self) -> NonZeroU32 {
        let whole = NonZeroU32::new(self.bytes).unwrap_or(NonZeroU32::MIN);
        self.clip.map_or(whole, |clip| clip.part_bytes)
    }

    pub fn parts(&self) -> u32 {
        self.bytes.div_ceil(self.part_bytes().get())
    }
}

/// A clip on its way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadRow {
    pub file: Id<StoredFile>,
    pub title: String,
    pub bytes: u32,
    pub part_bytes: NonZeroU32,
    pub state: UploadState,
}

impl UploadRow {
    pub fn parts(&self) -> u32 {
        self.bytes.div_ceil(self.part_bytes.get())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadState {
    Open,
    /// Too late: its bytes are being deleted.
    GivenUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartState {
    Coming,
    Here,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartRow {
    pub state: PartState,
    pub since: Timestamp,
}

pub trait UploadRepo {
    fn get(&self, file: &Id<StoredFile>) -> Result<Option<UploadRow>, DbFault>;
    fn add(&self, upload: &UploadRow) -> Result<(), DbFault>;
    fn give_up(&self, file: &Id<StoredFile>) -> Result<(), DbFault>;
    fn part(&self, file: &Id<StoredFile>, number: u32) -> Result<Option<PartRow>, DbFault>;
    fn set_part(&self, file: &Id<StoredFile>, number: u32, part: &PartRow) -> Result<(), DbFault>;
    fn forget_part(&self, file: &Id<StoredFile>, number: u32) -> Result<(), DbFault>;
    /// How many parts are here.
    fn parts_here(&self, file: &Id<StoredFile>) -> Result<u32, DbFault>;
    fn remove(&self, file: &Id<StoredFile>) -> Result<(), DbFault>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaRow {
    pub id: Id<MediaItem>,
    pub file: FileRow,
    pub title: String,
    pub alt_text: String,
    pub people: PeopleShown,
    pub credit: String,
    pub tags: Vec<String>,
    pub has_small: bool,
    pub width: u32,
    pub height: u32,
    pub kept: Kept,
    pub version: u32,
}

/// An uploaded file as the bucket has to have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub file: Id<StoredFile>,
    pub parts: u32,
    /// Everything in it is in the database too, as of a file of an import that was read.
    pub was_read: bool,
}

pub trait MediaRepo {
    /// The newest first, without the removed ones.
    fn list(&self) -> Result<Vec<MediaRow>, DbFault>;
    /// Also a removed one, because old posts still name it.
    fn get(&self, media: &Id<MediaItem>) -> Result<Option<MediaRow>, DbFault>;
    fn of_file(&self, file: &Id<StoredFile>) -> Result<Option<MediaRow>, DbFault>;
    fn add(&self, media: &MediaRow, at: Timestamp) -> Result<(), DbFault>;
    /// Its small copy, if it has one.
    fn small(&self, media: &Id<MediaItem>) -> Result<Option<FileRow>, DbFault>;
    fn set_small(
        &self,
        media: &Id<MediaItem>,
        file: &FileRow,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// What people write about it. Writes only if the version is still that of the row, and adds
    /// one to it.
    fn change(&self, media: &MediaRow) -> Result<Saved, DbFault>;
    /// Whether a post that is not out yet, or an email that still needs it, has it.
    fn is_in_use(&self, media: &Id<MediaItem>) -> Result<bool, DbFault>;
    /// Whether an email that was approved shows it.
    fn goes_out(&self, media: &Id<MediaItem>) -> Result<bool, DbFault>;
    fn remove(&self, media: &Id<MediaItem>, at: Timestamp) -> Result<(), DbFault>;
    /// Every uploaded file that has to be in the bucket, also those of an import, and how many of
    /// its parts are there. Not those that were removed.
    fn stored(&self) -> Result<Vec<Stored>, DbFault>;
    /// The same for one file. `None` if it does not have to be there.
    fn stored_one(&self, file: &Id<StoredFile>) -> Result<Option<Stored>, DbFault>;
}
