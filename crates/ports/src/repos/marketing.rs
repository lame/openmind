//! Channels, plans, ideas and posts.

use jiff::Timestamp;
use jiff::civil::{Date, Time, Weekday};
use openmind_contract::marketing::{PlanGoal, PostBody};
use openmind_core::id::{Channel, Id, Idea, MarketingPlan, Person, SocialPost, Studio};
use openmind_core::posting::PostState;
use openmind_core::slug::Slug;
use openmind_core::social::{Network, PostKind};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Yes,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRow {
    pub id: Id<Channel>,
    pub network: Network,
    pub name: String,
    pub link: Option<String>,
    pub studio: Option<Id<Studio>>,
    pub kept: Kept,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanRow {
    pub id: Id<MarketingPlan>,
    pub name: String,
    pub tag: Slug,
    pub goal: Option<PlanGoal>,
    pub first_day: Date,
    pub last_day: Date,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdeaRow {
    pub id: Id<Idea>,
    pub title: String,
    pub note: String,
    pub plan: Option<Id<MarketingPlan>>,
    pub author: Id<Person>,
    pub version: u32,
}

/// Each `change_*` writes only if the version is still that of the row, and adds one to it.
pub trait MarketingRepo {
    /// The archived ones too, because old posts still name them.
    fn channels(&self) -> Result<Vec<ChannelRow>, DbFault>;
    fn add_channel(&self, channel: &ChannelRow) -> Result<(), DbFault>;
    /// Its name and link.
    fn change_channel(&self, channel: &ChannelRow) -> Result<Saved, DbFault>;
    fn archive_channel(&self, channel: &Id<Channel>, at: Timestamp) -> Result<(), DbFault>;
    /// From Monday on.
    fn posting_times(&self, channel: &Id<Channel>) -> Result<Vec<(Weekday, Time)>, DbFault>;
    /// Counts as a change of the channel, so `version` has to be the one it has.
    fn set_posting_times(
        &self,
        channel: &Id<Channel>,
        times: &[(Weekday, Time)],
        version: u32,
    ) -> Result<Saved, DbFault>;

    /// By their first day, without the archived ones.
    fn plans(&self) -> Result<Vec<PlanRow>, DbFault>;
    /// Also of an archived one, because its links are still out there.
    fn plan_tag(&self, plan: &Id<MarketingPlan>) -> Result<Option<Slug>, DbFault>;
    /// Those of the archived ones too, so the visits of two plans are never counted as one.
    fn plan_tags(&self) -> Result<Vec<Slug>, DbFault>;
    fn add_plan(&self, plan: &PlanRow) -> Result<(), DbFault>;
    /// Everything but the tag.
    fn change_plan(&self, plan: &PlanRow) -> Result<Saved, DbFault>;
    fn archive_plan(&self, plan: &Id<MarketingPlan>, at: Timestamp) -> Result<(), DbFault>;

    /// The newest first, each with the number of its posts. Without the archived ones.
    fn ideas(&self) -> Result<Vec<(IdeaRow, u32)>, DbFault>;
    fn add_idea(&self, idea: &IdeaRow, at: Timestamp) -> Result<(), DbFault>;
    fn change_idea(&self, idea: &IdeaRow) -> Result<Saved, DbFault>;
    fn archive_idea(&self, idea: &Id<Idea>, at: Timestamp) -> Result<(), DbFault>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostRow {
    pub id: Id<SocialPost>,
    pub channel: Id<Channel>,
    pub idea: Option<Id<Idea>>,
    pub plan: Option<Id<MarketingPlan>>,
    pub kind: PostKind,
    pub body: PostBody,
    pub state: PostState,
    pub publish_at: Option<Timestamp>,
    pub author: Id<Person>,
    pub approved_by: Option<Id<Person>>,
    pub approver_note: Option<String>,
    pub published_at: Option<Timestamp>,
    pub link: Option<String>,
    pub version: u32,
}

/// `None` leaves a question out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PostFilter {
    pub state: Option<PostState>,
    pub plan: Option<Id<MarketingPlan>>,
    pub idea: Option<Id<Idea>>,
    /// Only older ones than this.
    pub after: Option<Id<SocialPost>>,
    pub at_most: u16,
}

pub trait PostRepo {
    fn get(&self, post: &Id<SocialPost>) -> Result<Option<PostRow>, DbFault>;
    /// The newest first.
    fn list(&self, filter: &PostFilter) -> Result<Vec<PostRow>, DbFault>;
    /// The earliest first, without the cancelled ones. `until` is not part of it.
    fn between(&self, from: Timestamp, until: Timestamp) -> Result<Vec<PostRow>, DbFault>;
    /// What went out to a channel, the newest first.
    fn published(&self, channel: &Id<Channel>, at_most: u16) -> Result<Vec<PostRow>, DbFault>;
    /// The times that posts of a channel have or ask for, from `from` on.
    fn times_taken(
        &self,
        channel: &Id<Channel>,
        from: Timestamp,
        but: &Id<SocialPost>,
    ) -> Result<Vec<Timestamp>, DbFault>;
    /// Whether posts of a channel still wait for something.
    fn is_channel_in_use(&self, channel: &Id<Channel>) -> Result<bool, DbFault>;
    /// Cancels what was never planned for a channel, or did not go out there. Answers which.
    fn cancel_leftovers(&self, channel: &Id<Channel>) -> Result<Vec<Id<SocialPost>>, DbFault>;
    fn add(&self, post: &PostRow, at: Timestamp) -> Result<(), DbFault>;
    /// Everything but the channel, the idea and the author. Writes only if the version is still
    /// that of the row, and adds one to it.
    fn change(&self, post: &PostRow) -> Result<Saved, DbFault>;
}
