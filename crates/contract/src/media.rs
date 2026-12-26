//! Pictures for posts.

use openmind_core::id::{Id, MediaItem};
use openmind_core::social::PeopleShown;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MediaInfo {
    pub media_id: Id<MediaItem>,
    pub title: String,
    /// What a screen reader says in place of the picture. Empty until someone writes it.
    pub alt_text: String,
    pub people: PeopleShown,
    /// Who took it. May be empty.
    pub credit: String,
    pub width: u32,
    pub height: u32,
    /// Where staff who are signed in can load it from.
    pub address: String,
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
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMedia {
    pub media_id: Id<MediaItem>,
}
