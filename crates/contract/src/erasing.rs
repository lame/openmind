//! A studio erases a client, or a client erases themselves.

use jiff::Timestamp;
use openmind_core::erasing::{MentionIn, Unsettled};
use openmind_core::id::{Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::Line;

/// What still stands in the way, and where their name still stands, before a record can be erased.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LookAtErasure {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ErasureLook {
    pub unsettled: Vec<Unsettled>,
    pub mentions: Vec<Mention>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Mention {
    #[serde(rename = "in")]
    pub r#in: MentionIn,
    /// Where the name stands, such as the title of a task or the person of a note.
    pub about: String,
}

/// Erases a client. It cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ErasePerson {
    pub person_id: Id<Person>,
    /// The name on the record, typed again to be sure.
    pub typed_name: Line<1, 200>,
}

/// What still stands in the way of erasing oneself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LookAtMyErasure {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyErasureLook {
    pub unsettled: Vec<Unsettled>,
}

/// Erases oneself. It cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EraseMe {
    /// The name on the record, typed again to be sure.
    pub typed_name: Line<1, 200>,
}

/// Who was erased, and where another company still has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListErasures {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Erasures {
    /// The newest first, and at most a hundred.
    pub items: Vec<ErasureInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ErasureInfo {
    pub person_id: Id<Person>,
    #[schemars(with = "String")]
    pub erased_at: Timestamp,
    /// The services that still have an errand to do for them.
    pub open_at: Vec<String>,
    /// Whether the bucket of the backups says so too. Until then, a restore of a lost database could
    /// bring them back.
    pub is_kept: bool,
}
