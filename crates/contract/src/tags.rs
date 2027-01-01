//! Tags that staff put on people.

use openmind_core::id::{Id, Person, Tag};
use openmind_core::looks::Color;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Tags {
    pub items: Vec<TagInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TagInfo {
    pub tag_id: Id<Tag>,
    pub name: String,
    /// Such as `#336699`.
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTag {
    pub name: Line<1, 80>,
    pub color: Typed<Color>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TagCreated {
    pub tag_id: Id<Tag>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeTag {
    pub tag_id: Id<Tag>,
    pub name: Line<1, 80>,
    pub color: Typed<Color>,
}

/// Nobody has it any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveTag {
    pub tag_id: Id<Tag>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagPerson {
    pub person_id: Id<Person>,
    pub tag_id: Id<Tag>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UntagPerson {
    pub person_id: Id<Person>,
    pub tag_id: Id<Tag>,
}
