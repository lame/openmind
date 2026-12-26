//! Posts of a channel on the studio's own website.

use openmind_contract::feeds::FeedLayout;
use openmind_core::id::{Channel, Id, SocialFeed, SocialPost};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedRow {
    pub id: Id<SocialFeed>,
    pub channel: Id<Channel>,
    pub name: String,
    /// In small letters, without the sign.
    pub hashtag: Option<String>,
    pub most: u8,
    pub layout: FeedLayout,
    pub version: u32,
}

pub trait FeedRepo {
    fn list(&self) -> Result<Vec<FeedRow>, DbFault>;
    fn get(&self, feed: &Id<SocialFeed>) -> Result<Option<FeedRow>, DbFault>;
    fn add(&self, feed: &FeedRow) -> Result<(), DbFault>;
    /// Everything but the channel. Writes only if the version is still that of the row, and adds
    /// one to it.
    fn change(&self, feed: &FeedRow) -> Result<Saved, DbFault>;
    /// With what it hides.
    fn remove(&self, feed: &Id<SocialFeed>) -> Result<(), DbFault>;
    fn hidden(&self, feed: &Id<SocialFeed>) -> Result<Vec<Id<SocialPost>>, DbFault>;
    fn hide(&self, feed: &Id<SocialFeed>, post: &Id<SocialPost>) -> Result<(), DbFault>;
    fn show_again(&self, feed: &Id<SocialFeed>, post: &Id<SocialPost>) -> Result<(), DbFault>;
}
