//! Pictures and clips for posts.

use openmind_core::id::{Id, MediaItem, StoredFile};
use openmind_core::social::PeopleShown;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MediaInfo {
    pub media_id: Id<MediaItem>,
    pub title: String,
    /// What a screen reader says in place of it. Empty until someone writes it.
    pub alt_text: String,
    pub people: PeopleShown,
    /// Who took it. May be empty.
    pub credit: String,
    /// Words to find it by, in small letters.
    pub tags: Vec<String>,
    /// Such as `image/jpeg` or `video/mp4`.
    pub media_type: String,
    /// Only a clip has them.
    pub seconds: Option<u32>,
    pub width: u32,
    pub height: u32,
    /// Where staff who are signed in can load it from. A clip also in pieces.
    pub address: String,
    /// The same for the small copy of a picture, if there is one.
    pub small_address: Option<String>,
    /// Whether an email can show it: a picture that is not too large, or has a small copy.
    pub fits_email: bool,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MediaList {
    /// The newest first.
    pub items: Vec<MediaInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeMedia {
    pub media_id: Id<MediaItem>,
    #[schemars(length(min = 1, max = 80))]
    pub title: String,
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub alt_text: String,
    pub people: PeopleShown,
    #[serde(default)]
    #[schemars(length(max = 80))]
    pub credit: String,
    /// Words to find it by, without commas and up to 40 letters each. They become small letters.
    /// Send those it has as well: leaving them out takes them away.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub tags: Vec<String>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMedia {
    pub media_id: Id<MediaItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartClip {
    #[schemars(length(min = 1, max = 80))]
    pub title: String,
    /// How long the whole file is.
    #[schemars(range(min = 1, max = 500_000_000))]
    pub bytes: u32,
}

/// Send the parts in any order, each to the address for parts. Then say that the clip is whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClipStarted {
    pub upload_id: Id<StoredFile>,
    /// Every part but the last is this long.
    pub part_bytes: u32,
    pub parts: u32,
}
