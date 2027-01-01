//! Feature flags, and the segments of visitors that they use.

use openmind_core::looks::As;
use openmind_core::slug::Slug;
use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::flag::{
    Environment, FlagStep, Purpose, Segment, SegmentRule, Setting, ValueKind, Variation,
};
use openmind_core::id::{FlagPlan, FlagTest, FlagTrigger, Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::sign_in::Token;
use crate::typed::{Line, Lines, Typed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlagState {
    Active,
    /// Still decides, but is not to be used for anything new.
    Deprecated,
    /// Decides nothing any more. A page that still asks shows what it has.
    Archived,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFlag {
    /// Its name in code, such as `new-heading`. Small letters, digits and dashes. It never changes.
    pub key: Typed<Slug>,
    pub name: Line<1, 80>,
    #[serde(default)]
    pub description: Lines<0, 5000>,
    pub purpose: Purpose,
    pub value_kind: ValueKind,
    /// 2 to 20. A switch may leave them out, and then has `on` and `off`.
    #[serde(default)]
    pub variations: Vec<Variation>,
    /// Whether a web page may ask for it. Then anyone can see its values.
    pub for_sites: bool,
    #[serde(default)]
    pub tags: Vec<Line<1, 40>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagCreated {
    pub key: String,
}

/// Everything about a flag but its settings. Its variations are the same in both environments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeFlag {
    pub key: Typed<Slug>,
    pub name: Line<1, 80>,
    #[serde(default)]
    pub description: Lines<0, 5000>,
    pub purpose: Purpose,
    /// Once the flag was set, more can be added, but none taken away or given another value.
    pub variations: Vec<Variation>,
    #[serde(default)]
    pub tags: Vec<Line<1, 40>>,
    /// Whom to ask about it.
    #[serde(default)]
    pub keeper_id: Option<Id<Person>>,
    /// Whether a change of the live setting needs a second person. Turning it off never does. Left
    /// out, it stays as it is. Only whoever runs the company ends it.
    #[serde(default)]
    pub two_people: Option<bool>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFlagState {
    pub key: Typed<Slug>,
    pub state: FlagState,
    /// Whether a web page may ask for it. Then anyone can see its values.
    pub for_sites: bool,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFlag {
    pub key: Typed<Slug>,
    pub environment: Environment,
    /// All of them are made, or none.
    pub steps: Vec<FlagStep>,
    /// Why. It stays in the history.
    #[serde(default)]
    pub note: Line<0, 300>,
    /// The version of the setting that was seen.
    pub version: u32,
    /// The version of the flag itself that was seen, because its values belong to what is set.
    pub flag_version: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Flags {
    pub items: Vec<FlagInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagInfo {
    pub key: String,
    pub name: String,
    pub description: String,
    pub purpose: Purpose,
    pub value_kind: ValueKind,
    pub variations: Vec<Variation>,
    pub for_sites: bool,
    /// Whether a change of the live setting needs a second person.
    pub two_people: bool,
    pub tags: Vec<String>,
    pub keeper_id: Option<Id<Person>>,
    pub state: FlagState,
    #[schemars(with = "String")]
    pub created_at: Timestamp,
    /// To send with the next change of the flag itself.
    pub version: u32,
    pub live: SettingInfo,
    pub test: SettingInfo,
    /// It was for a while only, everyone has had the same for a week or longer, and no other flag
    /// needs it. The code can go
    /// on without it, and then it can be archived.
    pub can_go: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SettingInfo {
    pub setting: Setting,
    /// The variation that everyone gets, if there is one. Not of a flag that was never set.
    pub same_for_all: Option<String>,
    /// To send with the next change of this setting.
    pub version: u32,
    #[schemars(with = "String")]
    pub changed_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetFlagHistory {
    pub key: Typed<Slug>,
    pub environment: Environment,
    /// Only those before this version.
    #[serde(default)]
    pub before: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagHistory {
    /// The newest first, 50 at most. To go back to one, send it with the step `replace`.
    pub items: Vec<FlagChange>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagChange {
    pub version: u32,
    pub setting: Setting,
    pub note: String,
    /// Missing when Openmind did it itself.
    pub changed_by: Option<Id<Person>>,
    pub changed_by_name: Option<String>,
    #[schemars(with = "String")]
    pub changed_at: Timestamp,
}

/// What the flags give someone, for a page or an app that shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagValues {
    /// By the key of the flag. One that is missing decides nothing: use what the page has.
    pub flags: BTreeMap<String, FlagValue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagValue {
    pub variation: String,
    pub value: Value,
    /// The test that counts this visitor. Tell `note_flag_seen` when the value is on their screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag_test_id: Option<Id<FlagTest>>,
}

/// What the server of a website decides flags by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagRules {
    /// The key of the draws. With it one can tell what a visitor gets, so it stays on the server.
    pub draw_key: Token,
    /// By the key of the flag.
    pub flags: BTreeMap<String, RulesOfFlag>,
    /// The flags that only we can decide: ask `evaluate_flags` for these. One that is in neither
    /// decides nothing.
    pub asks: Vec<String>,
    /// Those that these flags ask for.
    pub segments: BTreeMap<String, Segment>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RulesOfFlag {
    pub setting: Setting,
    /// The value of each variation.
    pub values: BTreeMap<String, Value>,
    /// The tests that run.
    pub tests: Vec<TestAtRule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TestAtRule {
    pub flag_test_id: Id<FlagTest>,
    /// The rule whose split or gradual change it compares. `null` for that of everyone else.
    pub rule: Option<String>,
}

/// What the flags would give someone, and why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagsTried {
    pub items: Vec<FlagTried>,
    /// The segments they are in.
    pub segments: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTried {
    pub key: String,
    pub variation: String,
    pub value: Value,
    pub why: FlagReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FlagReason {
    Off,
    /// This other flag is off, or gives something else than what is needed.
    Needs {
        flag: String,
    },
    /// Named in the setting.
    Chosen,
    Rule {
        id: String,
    },
    Otherwise,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagSegments {
    pub items: Vec<FlagSegmentInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagSegmentInfo {
    pub key: String,
    pub name: String,
    pub description: String,
    pub rules: Vec<SegmentRule>,
    /// How many are named in it, and how many are named as not in it.
    pub included: u32,
    pub excluded: u32,
    /// The flags and segments that ask for it.
    pub used_by: Vec<String>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveFlagSegment {
    /// Small letters, digits and dashes. It never changes.
    pub key: Typed<Slug>,
    pub name: Line<1, 80>,
    #[serde(default)]
    pub description: Lines<0, 5000>,
    /// Whoever fits one of them is in it.
    #[serde(default)]
    pub rules: Vec<SegmentRule>,
    /// 0 for a new one.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveFlagSegment {
    pub key: Typed<Slug>,
    pub version: u32,
}

/// Names people or visitors in a segment, up to 1,000 at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInSegment {
    pub segment: String,
    /// What the keys name, such as `visitor` or `person`.
    pub kind: String,
    pub keys: Vec<String>,
    pub place: SegmentPlace,
    /// From then on only the rules count for them again.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub until: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SegmentPlace {
    /// In it, whatever the rules say.
    Included,
    /// Not in it, whatever the rules say.
    Excluded,
    /// Not named any more.
    ByRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSegmentKeys {
    pub segment: String,
    /// The last one of the page before.
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SegmentKeys {
    pub items: Vec<SegmentKey>,
    /// To send as `after` for the next page.
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SegmentKey {
    pub kind: String,
    pub key: String,
    pub is_in: bool,
    #[schemars(with = "Option<String>")]
    pub until: Option<Timestamp>,
}

/// Writes a change down. It is made once someone who may approved it, and not before its time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanFlagChange {
    pub key: Typed<Slug>,
    pub environment: Environment,
    /// All of them are made, or none.
    pub steps: Vec<FlagStep>,
    /// Why.
    #[serde(default)]
    pub note: Line<0, 300>,
    /// Without it, as soon as it is approved.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagChangePlanned {
    pub flag_plan_id: Id<FlagPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveFlagPlan {
    pub flag_plan_id: Id<FlagPlan>,
}

/// Before it was made. Also takes back an approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelFlagPlan {
    pub flag_plan_id: Id<FlagPlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlagPlanState {
    /// Waits for someone who may approve it.
    Asked,
    /// Approved, and waits for its time.
    Planned,
    Done,
    /// It did not fit any more when its time came, so nothing was changed.
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagPlans {
    /// Those that wait, and the last 100 others. The newest first.
    pub items: Vec<FlagPlanInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagPlanInfo {
    pub flag_plan_id: Id<FlagPlan>,
    pub key: String,
    pub environment: Environment,
    pub steps: Vec<FlagStep>,
    pub note: String,
    #[schemars(with = "Option<String>")]
    pub at: Option<Timestamp>,
    pub state: FlagPlanState,
    pub made_by: Id<Person>,
    pub made_by_name: String,
    #[schemars(with = "String")]
    pub made_at: Timestamp,
    /// Who approved or cancelled it.
    pub decided_by_name: Option<String>,
    #[schemars(with = "Option<String>")]
    pub ended_at: Option<Timestamp>,
}

/// Makes an address that turns a flag on or off when another service calls it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFlagTrigger {
    pub key: Typed<Slug>,
    pub environment: Environment,
    pub turns_on: bool,
}

/// Shown once. Whoever has the address can use it, so it is kept like a password.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct FlagTriggerMade {
    pub flag_trigger_id: Id<FlagTrigger>,
    /// To be called with POST. What is sent with it does not matter.
    #[schemars(with = "String")]
    pub address: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveFlagTrigger {
    pub flag_trigger_id: Id<FlagTrigger>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTriggers {
    pub items: Vec<FlagTriggerInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagTriggerInfo {
    pub flag_trigger_id: Id<FlagTrigger>,
    pub key: String,
    pub environment: Environment,
    pub turns_on: bool,
    #[schemars(with = "String")]
    pub made_at: Timestamp,
    pub made_by_name: String,
    #[schemars(with = "Option<String>")]
    pub used_at: Option<Timestamp>,
    /// Since then it does nothing.
    #[schemars(with = "Option<String>")]
    pub ended_at: Option<Timestamp>,
    pub uses: u32,
}

/// How often the page showed each variation of each flag since it last said so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteFlagsShown {
    pub environment: Environment,
    /// By the key of the flag, and then of the variation. Up to 50 flags, and
    /// 100 variations of all of them together.
    pub shown: BTreeMap<String, BTreeMap<String, u32>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagUse {
    /// Only pages can say it, so of a flag that no page may ask for nothing is ever counted.
    pub for_sites: bool,
    /// The last day on which any page said how often it showed any flag here. Missing if none ever
    /// did. Then an empty list says nothing about this flag.
    pub last_said_on: Option<String>,
    pub items: Vec<FlagUseDay>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagUseDay {
    pub on: String,
    pub variation: String,
    /// As pages say, so about right.
    pub times: i64,
}
