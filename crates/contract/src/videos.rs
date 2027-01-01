//! The studio's videos.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Product, Video};
use openmind_core::video::{Access, VideoAccess, VideoState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;
use crate::typed::{Line, Lines};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VideoCopy {
    pub title: Line<1, 120>,
    /// Several lines, or empty.
    #[serde(default)]
    pub description: Lines<0, 2000>,
}

/// What someone can watch, and what they could.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Videos {
    /// The newest first.
    pub items: Vec<VideoShown>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VideoShown {
    pub video_id: Id<Video>,
    /// By language.
    pub copy: BTreeMap<String, VideoCopy>,
    pub seconds: Option<u32>,
    pub access: Access,
    /// Whether the caller can watch it now.
    pub may_watch: bool,
    /// What opens it, of what is for sale. Only said where the caller cannot watch.
    pub comes_with: Vec<ComesWith>,
}

/// A membership or a pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ComesWith {
    pub product_id: Id<Product>,
    /// By language.
    pub name: BTreeMap<String, String>,
}

/// Where a video plays, for whoever asked, for a while.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VideoAddress {
    /// The page of a player, to show in a frame. Whoever has this address can watch, so it is not to
    /// be kept or passed on.
    pub url: Token,
    /// The moment it stops working.
    #[schemars(with = "String")]
    pub until: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeVideos {
    /// Whether an account that keeps videos is set up here.
    pub is_set_up: bool,
    pub items: Vec<VideoInfo>,
    /// What a new video begins with.
    pub usual: VideoAccess,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VideoInfo {
    pub video_id: Id<Video>,
    pub copy: BTreeMap<String, VideoCopy>,
    pub state: VideoState,
    /// How much of it is made ready, of 100.
    pub percent: u8,
    pub seconds: Option<u32>,
    pub access: VideoAccess,
    /// The names of the people in `access`.
    pub people: Vec<NamedPerson>,
    #[schemars(with = "String")]
    pub created_at: Timestamp,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NamedPerson {
    pub person_id: Id<Person>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartVideo {
    /// By language. The company's own language must be there.
    pub copy: BTreeMap<String, VideoCopy>,
    /// The size of the file.
    pub bytes: u64,
    /// How long it is, if the browser could tell. It must fit in what is left of the storage.
    #[serde(default)]
    pub seconds: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VideoStarted {
    pub video_id: Id<Video>,
    /// Where the file goes, in pieces, by the tus protocol. It takes this one file and nothing else.
    pub upload_url: Token,
    /// Until when it can go on.
    #[schemars(with = "String")]
    pub until: Timestamp,
}

/// Asks how the videos that are on their way are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckVideos {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeVideo {
    pub video_id: Id<Video>,
    pub copy: BTreeMap<String, VideoCopy>,
    pub access: VideoAccess,
    pub version: u32,
}

/// What a new video begins with. People by name stay with their own video.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetUsualAccess {
    pub access: Access,
    pub product_ids: Vec<Id<Product>>,
}

/// Takes over the videos that the account at Cloudflare had before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BringInVideos {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VideosBroughtIn {
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveVideo {
    pub video_id: Id<Video>,
}
