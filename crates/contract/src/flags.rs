//! Feature flags, and the segments of visitors that they use.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::flag::{
    Environment, FlagStep, Purpose, SegmentRule, Setting, ValueKind, Variation,
};
use openmind_core::id::{Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    pub key: String,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub purpose: Purpose,
    pub value_kind: ValueKind,
    /// 2 to 20. A switch may leave them out, and then has `on` and `off`.
    #[serde(default)]
    pub variations: Vec<Variation>,
    /// Whether a web page may ask for it. Then anyone can see its values.
    pub for_sites: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlagCreated {
    pub key: String,
}

/// Everything about a flag but its settings. Its variations are the same in both environments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeFlag {
    pub key: String,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub purpose: Purpose,
    /// Once the flag was set, more can be added, but none taken away or given another value.
    pub variations: Vec<Variation>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Whom to ask about it.
    #[serde(default)]
    pub keeper_id: Option<Id<Person>>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFlagState {
    pub key: String,
    pub state: FlagState,
    /// Whether a web page may ask for it. Then anyone can see its values.
    pub for_sites: bool,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFlag {
    pub key: String,
    pub environment: Environment,
    /// All of them are made, or none.
    pub steps: Vec<FlagStep>,
    /// Why. It stays in the history.
    #[serde(default)]
    pub note: String,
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
    pub key: String,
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
    pub key: String,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Whoever fits one of them is in it.
    #[serde(default)]
    pub rules: Vec<SegmentRule>,
    /// 0 for a new one.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveFlagSegment {
    pub key: String,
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
    #[schemars(with = "Option<String>")]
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
