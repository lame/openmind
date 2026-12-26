//! Metrics, and tests on a flag that compare its variations by them.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::flag::{By, Environment, Share, Who};
use openmind_core::id::{FlagTest, Id};
use openmind_core::measure::{Judging, Measure, Reading, Says, Versus};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What tests are judged by. How it counts never changes, so make another one for that.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateMetric {
    /// Such as `trial-booked`. Small letters, digits and dashes. It never changes.
    pub key: String,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub measure: Measure,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MetricCreated {
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeMetric {
    pub key: String,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Not to be used for new tests any more. Those that run go on with it.
    pub is_archived: bool,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Metrics {
    pub items: Vec<MetricInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MetricInfo {
    pub key: String,
    pub name: String,
    pub description: String,
    pub measure: Measure,
    pub is_archived: bool,
    pub version: u32,
}

/// What happens by itself when a measure gets worse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhenWorse {
    /// Everyone gets the variation of today again.
    GoBack,
    /// A gradual change stays at the share it has.
    Hold,
}

/// Everything about a test that a person decides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FlagTestPlan {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// What we expect, and why. Write it down before the start.
    #[serde(default)]
    pub hypothesis: String,
    /// The variation that is there today, which the others are compared with.
    pub present: String,
    /// The keys of 1 to 10 metrics. The first one decides, and the others must not get worse.
    pub metrics: Vec<String>,
    pub judging: Judging,
    /// How long it must run before `chances` and `fixed` say anything. Two full weeks are usual.
    #[schemars(range(min = 1, max = 92))]
    pub days: u16,
    /// How many visitors each variation needs before anything is said.
    #[schemars(range(min = 20, max = 1_000_000))]
    pub visitors: u32,
    /// Up to 3 things to know of each visitor, such as `country` of a `visitor` or `level` of a
    /// `person`, as it was at the first view. The result then also says what each group did. Never
    /// anything that names someone, and nothing inside another attribute.
    #[serde(default)]
    #[schemars(length(max = 3))]
    pub groups_by: Vec<By>,
    /// Checked every few minutes while it runs, once there are enough visitors. Only for a gradual
    /// change, where someone approved both what is there today and the new one.
    #[serde(default)]
    pub when_worse: Option<WhenWorse>,
}

/// A test counts what comes of a split or of a gradual change that the flag already has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFlagTest {
    /// Of the flag.
    pub key: String,
    pub environment: Environment,
    /// The rule whose split or gradual change is tested. Without it, that of everyone else.
    #[serde(default)]
    pub rule_id: Option<String>,
    pub plan: FlagTestPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTestCreated {
    pub flag_test_id: Id<FlagTest>,
}

/// Only before the start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeFlagTest {
    pub flag_test_id: Id<FlagTest>,
    pub plan: FlagTestPlan,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartFlagTest {
    pub flag_test_id: Id<FlagTest>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StopFlagTest {
    pub flag_test_id: Id<FlagTest>,
    /// Everyone whom the test was about gets this variation from now on. Without it, the flag stays
    /// as it is.
    #[serde(default)]
    pub keep: Option<String>,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlagTestState {
    Draft,
    Running,
    Ended,
    /// It never ran.
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhyEnded {
    /// A person stopped it.
    Stopped,
    /// A measure got worse, and the flag went back or was held.
    GotWorse,
    /// The numbers of visitors were not as the shares say, so the change was held.
    SharesWrong,
    /// Someone changed what was tested.
    FlagChanged,
    /// The gradual change reached everyone, or the test ran for 92 days.
    Finished,
    /// The gradual change reached everyone before enough visitors came to say whether it does harm.
    TooFew,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTests {
    pub items: Vec<FlagTestInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTestInfo {
    pub flag_test_id: Id<FlagTest>,
    pub key: String,
    pub environment: Environment,
    pub rule_id: Option<String>,
    pub plan: FlagTestPlan,
    pub state: FlagTestState,
    /// The variations that are compared, with their shares. Empty before the start.
    pub compared: Vec<Share>,
    pub why_ended: Option<WhyEnded>,
    /// The metric that got worse.
    pub worse_metric: Option<String>,
    #[schemars(with = "Option<String>")]
    pub started_at: Option<Timestamp>,
    #[schemars(with = "Option<String>")]
    pub ended_at: Option<Timestamp>,
    pub version: u32,
}

/// What a test found so far, or in the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTestFound {
    pub says: Says,
    /// How many saw each variation, in the order of `compared`.
    pub seen: Vec<u32>,
    /// How likely chance alone ever makes these numbers as uneven as they are.
    pub shares_fit: f64,
    pub days: u16,
    pub metrics: Vec<MetricFound>,
    /// The 20 largest groups of each of `groups_by`, of 10 visitors or more. The correction for many
    /// comparisons counts all of them together. Still, take them for ideas and not for proof.
    #[serde(default)]
    pub groups: Vec<GroupFound>,
}

/// The visitors who have something in common.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GroupFound {
    /// The kind and the attribute, such as `visitor.country`.
    pub by: String,
    /// What they have there, such as `US`.
    pub group: String,
    /// In the order of `compared`.
    pub seen: Vec<u32>,
    pub metrics: Vec<MetricFound>,
}

/// One visitor of a test, without a name. An amount or a day can still give someone away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTestVisitor {
    /// Another one for the same visitor in each test.
    pub visitor: String,
    pub variation: String,
    /// The day of the first view.
    pub seen_on: String,
    pub knows: BTreeMap<String, String>,
    /// The number for each metric of the test they did something for.
    pub did: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTestVisitors {
    pub items: Vec<FlagTestVisitor>,
    /// For the next page.
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MetricFound {
    pub key: String,
    pub readings: Vec<Reading>,
    pub versus: Vec<Versus>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTestResults {
    pub test: FlagTestInfo,
    /// Missing before the start.
    pub found: Option<FlagTestFound>,
}

/// A visitor had on their screen what the flag gave them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteFlagSeen {
    /// As it came with the value of the flag.
    pub flag_test_id: Id<FlagTest>,
    pub variation: String,
    /// The same random id as the flag was asked with. Not needed for someone who is signed in,
    /// where the flag draws by person.
    #[serde(default)]
    pub visitor: Option<String>,
    /// What the flag was asked with. Only what the test wants to know is kept.
    #[serde(default)]
    pub who: Option<Who>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrackFlagEvent {
    /// A random id that the page makes for each event. The same one again counts nothing, so a
    /// request that got no answer can be sent once more.
    pub event_id: String,
    /// Such as `trial-form-sent`. Not one of Openmind's own, `order-paid` and `class-booked`.
    pub event: String,
    /// A whole number for metrics that add up amounts: money in cents, time in milliseconds.
    #[serde(default)]
    pub amount: Option<i64>,
    #[serde(default)]
    pub visitor: Option<String>,
}
