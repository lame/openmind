//! Emails to groups of clients.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::campaign::CampaignState;
use openmind_core::id::{Campaign, Id, MarketingPlan, MediaItem, Person, Service, Studio, Tag};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudienceOf {
    /// Who has booked at the studio that the email speaks for.
    #[default]
    Studio,
    /// Everyone the company knows, or that part of it which belongs to the same legal entity.
    Company,
}

/// What someone has now to come with, at the legal entity of the studio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Holds {
    /// One that runs, also while it is frozen or a payment is late.
    Membership,
    /// Visits or days left on a pass, and no membership.
    Pass,
    /// Neither, nor do they pay for a membership, wait for one to begin, or have a child who can
    /// come. A place in a course does not count as a pass.
    Nothing,
}

/// Who an email is for. Only those of them who agreed to marketing email ever get it. A person
/// must fit everything that is said here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Audience {
    #[serde(default)]
    pub of: AudienceOf,
    /// With at least one of these tags.
    #[serde(default)]
    pub tag_ids: Vec<Id<Tag>>,
    /// With none of these tags. If one of them is removed later, nobody fits.
    #[serde(default)]
    pub without_tag_ids: Vec<Id<Tag>>,
    /// Who came to at least one of these. If it is said, only visits to them count for
    /// `visited_within_days`, `min_visits` and `max_visits`.
    #[serde(default)]
    pub service_ids: Vec<Id<Service>>,
    /// Who came at least once in so many days.
    #[serde(default)]
    #[schemars(range(min = 1, max = 3650))]
    pub visited_within_days: Option<u16>,
    /// Who came before, but not for so many days, and has nothing booked.
    #[serde(default)]
    #[schemars(range(min = 1, max = 3650))]
    pub away_for_days: Option<u16>,
    /// Who came at least so many times, in `visited_within_days` if that is said, or ever.
    #[serde(default)]
    #[schemars(range(min = 1, max = 10_000))]
    pub min_visits: Option<u16>,
    /// Who came no more than so many times, by the same rule. 0 is for who did not come in those
    /// days, or not to those `service_ids`, or never. With a larger number, someone who never came
    /// fits only if neither days nor services are said.
    #[serde(default)]
    #[schemars(range(max = 10_000))]
    pub max_visits: Option<u16>,
    /// Whose first visit to anything, at the studios of `of`, was in so many days.
    #[serde(default)]
    #[schemars(range(min = 1, max = 3650))]
    pub first_visit_within_days: Option<u16>,
    /// Whose last pass that still has visits ends in so many days. Who has a membership, or a pass
    /// whose end is not known, does not fit: one without an end, one that is frozen, and one that
    /// begins with its first visit and was not used yet.
    #[serde(default)]
    #[schemars(range(max = 3650))]
    pub pass_ends_within_days: Option<u16>,
    /// Who has at least one visit left on passes, and no more than so many. Who has a membership,
    /// or a pass without a limit, does not fit.
    #[serde(default)]
    #[schemars(range(min = 1, max = 10_000))]
    pub max_visits_left: Option<u16>,
    #[serde(default)]
    pub holds: Option<Holds>,
}

/// The words in one language. `{name}` stands for the first name of whoever gets it. The studio's
/// name and address and the way to stop these emails are added at the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CampaignLetter {
    #[schemars(length(min = 1, max = 150))]
    pub subject: String,
    #[schemars(length(min = 1, max = 10_000))]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Campaigns {
    /// The newest first.
    pub items: Vec<CampaignInfo>,
    /// Whether this instance has an email service that takes marketing. Without one, emails can
    /// be written, but not sent.
    pub can_send: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CampaignInfo {
    pub campaign_id: Id<Campaign>,
    pub studio_id: Id<Studio>,
    pub plan_id: Option<Id<MarketingPlan>>,
    pub name: String,
    pub audience: Audience,
    /// By language, such as `en` or `es-US`.
    pub letters: BTreeMap<String, CampaignLetter>,
    /// The first stands above the words, the others below, in every language.
    pub pictures: Vec<Id<MediaItem>>,
    pub state: CampaignState,
    #[schemars(with = "Option<String>")]
    pub send_at: Option<Timestamp>,
    pub author_id: Id<Person>,
    pub approved_by: Option<Id<Person>>,
    pub people: CampaignCounts,
    pub version: u32,
}

/// How many people it went to so far. All 0 before its time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CampaignCounts {
    pub waiting: u32,
    /// The email service has taken it. Whether it arrived is not known.
    pub sent: u32,
    /// They took their yes back before their turn came, or no email reaches them any more.
    pub skipped: u32,
    pub failed: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateCampaign {
    /// The studio it speaks for.
    pub studio_id: Id<Studio>,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
    /// Only staff see it.
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub audience: Audience,
    /// By language. That of the company is needed.
    pub letters: BTreeMap<String, CampaignLetter>,
    /// The first stands above the words, the others below, in every language.
    #[serde(default)]
    #[schemars(length(max = 5))]
    pub pictures: Vec<Id<MediaItem>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CampaignCreated {
    pub campaign_id: Id<Campaign>,
}

/// Replaces everything but the studio. One that was approved is a draft again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeCampaign {
    pub campaign_id: Id<Campaign>,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub audience: Audience,
    pub letters: BTreeMap<String, CampaignLetter>,
    /// The first stands above the words, the others below, in every language. Send those it has as
    /// well: leaving them out takes them away.
    #[serde(default)]
    #[schemars(length(max = 5))]
    pub pictures: Vec<Id<MediaItem>>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduleCampaign {
    pub campaign_id: Id<Campaign>,
    /// Within a year. If it is left out, it goes out at once.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub send_at: Option<Timestamp>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelCampaign {
    pub campaign_id: Id<Campaign>,
    pub version: u32,
}

/// Asks about an email as it was saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CountAudience {
    pub campaign_id: Id<Campaign>,
}

/// Sends a copy of an email to clients, as it was saved, to the address of whoever asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestCampaign {
    pub campaign_id: Id<Campaign>,
    /// One of those the email is written in, such as `en` or `es-US`.
    pub language: String,
}

/// Where a test went, and whether emails there came back before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TestOnItsWay {
    pub address: String,
    /// Whether emails to that address came back before, so the test may not arrive.
    pub comes_back: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AudienceCounts {
    /// Who fits.
    pub people: u32,
    /// Who of them agreed to marketing email.
    pub agreed: u32,
    /// How many emails go out now: one to each address of those who agreed.
    pub emails: u32,
}
