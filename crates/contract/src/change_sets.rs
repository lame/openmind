//! Changes that belong together. They are looked at first, and then made whole or not at all.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{ChangeSet, Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::problem::Problem;

/// Proposes up to 50 changes. Nothing happens until they are applied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposeChanges {
    /// What they are for, in the words of the person, such as `Classes for January`.
    #[schemars(length(min = 1, max = 120))]
    pub title: String,
    #[schemars(length(min = 1, max = 50))]
    pub changes: Vec<ProposedChange>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposedChange {
    /// The name of the action, such as `create_series`.
    pub action: String,
    /// What the action takes. In place of an id that an earlier change makes, write
    /// `{ "made_by": 1, "field": "service_id" }`: the field `service_id` in the answer of the
    /// first change.
    pub input: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetChangeSet {
    pub change_set_id: Id<ChangeSet>,
}

/// Those of the caller, or of everyone for who runs the company. The newest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListChangeSets {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangeSets {
    pub items: Vec<ChangeSetLine>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSetState {
    Open,
    Applied,
    Refused,
    /// Nobody decided in time.
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangeSetLine {
    pub change_set_id: Id<ChangeSet>,
    pub title: String,
    pub state: ChangeSetState,
    /// An agent cannot apply it. A person has to.
    pub needs_person: bool,
    /// Who proposed it, or for whom an agent did.
    pub person_id: Id<Person>,
    pub person_name: String,
    /// The program that proposed it, if one did.
    pub program: Option<String>,
    #[schemars(with = "String")]
    pub proposed_at: Timestamp,
    #[schemars(with = "String")]
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangeSetInfo {
    #[serde(flatten)]
    pub about: ChangeSetLine,
    /// Where a person looks at it and decides.
    pub address: String,
    /// What each change would do now, or did.
    pub changes: Vec<ChangePreview>,
    /// The names of the things that the changes are about, by id. What a change makes has a key
    /// such as `1.service_id`.
    pub names: BTreeMap<String, String>,
    /// What the amounts are in, such as `USD`. It is missing when the company uses several.
    pub currency: Option<String>,
    /// To send when applying. It is missing when the changes cannot be made as they stand.
    pub preview_hash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangePreview {
    pub action: String,
    pub input: Map<String, Value>,
    /// How often each thing happens, by the kind of event.
    pub happens: BTreeMap<String, u32>,
    /// How many planned sessions it adds, or takes away.
    pub sessions: i32,
    /// Why it cannot be made. The changes after it were not tried.
    pub problem: Option<Problem>,
}

/// Tries up to 50 changes and keeps nothing: neither the changes nor a proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewChanges {
    #[schemars(length(min = 1, max = 50))]
    pub changes: Vec<ProposedChange>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangesPreview {
    /// A program could not make them alone. A person would have to agree.
    pub needs_person: bool,
    pub changes: Vec<ChangePreview>,
    /// As in a proposal.
    pub names: BTreeMap<String, String>,
    pub currency: Option<String>,
}

/// Makes all the changes, or none if one of them is no longer what was looked at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyChanges {
    pub change_set_id: Id<ChangeSet>,
    /// From what was looked at.
    pub preview_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangesApplied {
    /// The answer of each change, in order.
    pub answers: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefuseChanges {
    pub change_set_id: Id<ChangeSet>,
}
