//! Photos of people, so that whoever works at the desk knows who is there.

use openmind_core::id::{Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The photo was kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PhotoKept {
    /// Where the app loads it from.
    pub photo: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemovePhoto {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMyPhoto {
    /// Someone you look after. Without it, it is your own.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyPhotos {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyPhotos {
    /// You first, then those you look after and may book for.
    pub items: Vec<MyPhoto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyPhoto {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// Where the app loads it from.
    pub photo: Option<String>,
}
