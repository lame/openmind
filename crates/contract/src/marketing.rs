//! The marketing hub: channels, plans, ideas and posts.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Channel, Id, Idea, MarketingPlan, MediaItem, Person, SocialPost, Studio};
use openmind_core::posting::PostState;
use openmind_core::social::{Network, NetworkRules, PostKind, PostProblem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Networks {
    pub items: Vec<NetworkInfo>,
}

/// What a network takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NetworkInfo {
    pub network: Network,
    pub rules: &'static NetworkRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Channels {
    pub items: Vec<ChannelInfo>,
}

/// A page or profile at a network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChannelInfo {
    pub channel_id: Id<Channel>,
    pub network: Network,
    pub name: String,
    /// Its public page.
    pub link: Option<String>,
    /// Missing when it speaks for the whole company.
    pub studio_id: Option<Id<Studio>>,
    /// The clock of its posting times.
    pub time_zone: String,
    pub posting_times: Vec<PostingTime>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PostingDay {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PostingTime {
    pub weekday: PostingDay,
    /// On the channel's clock, such as `09:30`.
    pub time: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateChannel {
    pub network: Network,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// Its public page, beginning with `https://`.
    #[serde(default)]
    pub link: Option<String>,
    /// Leave it out when the channel speaks for the whole company.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChannelCreated {
    pub channel_id: Id<Channel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeChannel {
    pub channel_id: Id<Channel>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub link: Option<String>,
    pub version: u32,
}

/// Replaces all weekly times of a channel. Posts that are planned keep theirs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPostingTimes {
    pub channel_id: Id<Channel>,
    pub posting_times: Vec<PostingTime>,
    /// Of the channel, as it was read.
    pub version: u32,
}

/// Refused while posts for it are still planned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveChannel {
    pub channel_id: Id<Channel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanMeasure {
    Visits,
    SignUps,
    Bookings,
    Sales,
    NewClients,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanGoal {
    pub measure: PlanMeasure,
    #[schemars(range(min = 1, max = 1_000_000))]
    pub target: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarketingPlans {
    pub items: Vec<MarketingPlanInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarketingPlanInfo {
    pub plan_id: Id<MarketingPlan>,
    pub name: String,
    /// The campaign name in every link of the plan.
    pub tag: String,
    pub goal: Option<PlanGoal>,
    #[schemars(with = "String")]
    pub first_day: Date,
    #[schemars(with = "String")]
    pub last_day: Date,
    pub version: u32,
}

/// Something to promote, with a goal and dates. Posts can belong to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateMarketingPlan {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub goal: Option<PlanGoal>,
    /// Such as `2027-01-04`.
    pub first_day: String,
    pub last_day: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarketingPlanCreated {
    pub plan_id: Id<MarketingPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeMarketingPlan {
    pub plan_id: Id<MarketingPlan>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub goal: Option<PlanGoal>,
    pub first_day: String,
    pub last_day: String,
    pub version: u32,
}

/// Takes it off the list. Its posts stay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveMarketingPlan {
    pub plan_id: Id<MarketingPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ideas {
    /// The newest first.
    pub items: Vec<IdeaInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct IdeaInfo {
    pub idea_id: Id<Idea>,
    pub title: String,
    pub note: String,
    pub plan_id: Option<Id<MarketingPlan>>,
    pub author_id: Id<Person>,
    /// How many posts came from it, without the cancelled ones.
    pub posts: u32,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateIdea {
    #[schemars(length(min = 1, max = 80))]
    pub title: String,
    #[serde(default)]
    #[schemars(length(max = 5000))]
    pub note: String,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct IdeaCreated {
    pub idea_id: Id<Idea>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeIdea {
    pub idea_id: Id<Idea>,
    #[schemars(length(min = 1, max = 80))]
    pub title: String,
    #[serde(default)]
    #[schemars(length(max = 5000))]
    pub note: String,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveIdea {
    pub idea_id: Id<Idea>,
}

/// The words of a post.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PostBody {
    /// Only some networks show one.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// The studio's own first comment, where the network allows it.
    #[serde(default)]
    pub first_comment: String,
    /// In the order they are shown.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub media: Vec<Id<MediaItem>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PostInfo {
    pub post_id: Id<SocialPost>,
    pub channel_id: Id<Channel>,
    pub idea_id: Option<Id<Idea>>,
    pub plan_id: Option<Id<MarketingPlan>>,
    pub kind: PostKind,
    pub body: PostBody,
    pub state: PostState,
    /// Before it is approved, the time that is asked for.
    #[schemars(with = "Option<String>")]
    pub publish_at: Option<Timestamp>,
    /// What keeps it from being planned. None: it is ready.
    pub problems: Vec<PostProblem>,
    pub author_id: Id<Person>,
    pub approved_by: Option<Id<Person>>,
    /// Why it was sent back.
    pub approver_note: Option<String>,
    #[schemars(with = "Option<String>")]
    pub published_at: Option<Timestamp>,
    /// Where it stands.
    pub link: Option<String>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Posts {
    /// The newest first.
    pub items: Vec<PostInfo>,
    /// To send as `after` for the next ones.
    pub next: Option<Id<SocialPost>>,
}

/// Everything between two days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarketingCalendar {
    /// The clock of the two days.
    pub time_zone: String,
    pub plans: Vec<MarketingPlanInfo>,
    /// The earliest first. Without the cancelled ones.
    pub posts: Vec<PostInfo>,
}

/// Writes the same post for several channels. Each can then be changed on its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePosts {
    #[schemars(length(min = 1, max = 20))]
    pub channel_ids: Vec<Id<Channel>>,
    pub kind: PostKind,
    pub body: PostBody,
    #[serde(default)]
    pub idea_id: Option<Id<Idea>>,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PostsCreated {
    /// In the order of the channels.
    pub items: Vec<PostInfo>,
}

/// New words for a post. If they were approved before, it asks for approval again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePost {
    pub post_id: Id<SocialPost>,
    pub kind: PostKind,
    pub body: PostBody,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PostWhen {
    /// The first weekly time of the channel that no other post has.
    NextFreeTime,
    At {
        #[schemars(with = "String")]
        at: Timestamp,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskApproval {
    pub post_id: Id<SocialPost>,
    /// Leave it out to let the approver pick.
    #[serde(default)]
    pub when: Option<PostWhen>,
    pub version: u32,
}

/// Approves the words as they are, and plans the post.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApprovePost {
    pub post_id: Id<SocialPost>,
    /// Leave it out to take the time that was asked for.
    #[serde(default)]
    pub when: Option<PostWhen>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SendPostBack {
    pub post_id: Id<SocialPost>,
    /// What should change.
    #[schemars(length(min = 1, max = 1000))]
    pub note: String,
    pub version: u32,
}

/// Another time for a post that waits for approval or for its time. The approval stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MovePost {
    pub post_id: Id<SocialPost>,
    pub when: PostWhen,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelPost {
    pub post_id: Id<SocialPost>,
    pub version: u32,
}

/// A person has posted it by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkPosted {
    pub post_id: Id<SocialPost>,
    /// Where it stands, beginning with `https://`.
    #[serde(default)]
    pub link: Option<String>,
    pub version: u32,
}
