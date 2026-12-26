//! Who teaches, as clients see them. A person may not want to be public, so this is kept apart.

use std::collections::BTreeMap;

use openmind_core::id::{Id, Person, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Instructors {
    pub items: Vec<InstructorInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InstructorInfo {
    pub person_id: Id<Person>,
    /// Their part of a web address.
    pub slug: String,
    /// By language.
    pub copy: BTreeMap<String, InstructorCopy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstructorCopy {
    /// As clients know them.
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[serde(default)]
    #[schemars(length(max = 300))]
    pub summary: String,
    #[serde(default)]
    #[schemars(length(max = 5000))]
    pub description: String,
}

/// Who can be put in front of a class in a studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListStaff {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Staff {
    pub items: Vec<StaffLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StaffLine {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// What clients see. Missing until someone writes it.
    pub copy: Option<BTreeMap<String, InstructorCopy>>,
    pub position: u32,
    /// Clients see them.
    pub published: bool,
}

/// Writes what clients see about someone who teaches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInstructor {
    pub person_id: Id<Person>,
    /// By language. It must have the company's own.
    pub copy: BTreeMap<String, InstructorCopy>,
    /// The lower, the earlier in the list.
    pub position: u32,
    pub published: bool,
}
