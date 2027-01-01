//! Posts of a channel on the studio's own website.

use jiff::Timestamp;
use openmind_core::feed::Hashtag;
use openmind_core::id::{Channel, Id, SocialFeed, SocialPost};
use openmind_core::social::Network;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::media::MediaInfo;
use crate::typed::{Line, Typed, Within, or_blank};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FeedLayout {
    /// As many beside each other as there is room for.
    Grid,
    /// One row that is moved sideways.
    Row,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFeed {
    pub channel_id: Id<Channel>,
    /// For staff. Visitors do not see it.
    pub name: Line<1, 80>,
    /// Only posts with this hashtag.
    #[serde(default, deserialize_with = "or_blank")]
    pub hashtag: Option<Typed<Hashtag>>,
    /// How many posts it shows, the newest first.
    pub most: Within<u8, 1, 24>,
    pub layout: FeedLayout,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeedCreated {
    pub feed_id: Id<SocialFeed>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeFeed {
    pub feed_id: Id<SocialFeed>,
    pub name: Line<1, 80>,
    #[serde(default, deserialize_with = "or_blank")]
    pub hashtag: Option<Typed<Hashtag>>,
    pub most: Within<u8, 1, 24>,
    pub layout: FeedLayout,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveFeed {
    pub feed_id: Id<SocialFeed>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HideFeedPost {
    pub feed_id: Id<SocialFeed>,
    pub post_id: Id<SocialPost>,
    /// `false` shows it again.
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeedInfo {
    pub feed_id: Id<SocialFeed>,
    pub channel_id: Id<Channel>,
    pub name: String,
    /// Without the sign.
    pub hashtag: Option<String>,
    pub most: u8,
    pub layout: FeedLayout,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Feeds {
    pub items: Vec<FeedInfo>,
}

/// What a website shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeedShown {
    pub network: Network,
    /// The name of the page or profile.
    pub channel: String,
    /// Its page at the network.
    pub link: Option<String>,
    pub layout: FeedLayout,
    /// The newest first.
    pub items: Vec<FeedPost>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeedPost {
    pub post_id: Id<SocialPost>,
    pub text: String,
    /// The post at the network, or else the page of the channel.
    pub link: Option<String>,
    #[schemars(with = "String")]
    pub posted_at: Timestamp,
    /// Where anyone can load its first picture from.
    pub picture: String,
    /// What a screen reader says in place of the picture. May be empty.
    pub alt_text: String,
    /// How many pictures and clips the post has.
    pub media: u32,
}

/// A post that the feed shows, or would show if it were not hidden.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeedChoice {
    pub post: FeedPost,
    /// The picture, as staff load it: that of a hidden post is not public.
    pub medium: MediaInfo,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeedChoices {
    pub items: Vec<FeedChoice>,
}
