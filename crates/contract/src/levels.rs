//! Levels of clients, such as "Member" and "Gold". The highest one that a client has counts.

use jiff::civil::Date;
use openmind_core::id::{ClientLevel, Id, Person, PersonLevel};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed, or_blank};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientLevels {
    /// The lowest first.
    pub items: Vec<ClientLevelInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientLevelInfo {
    pub client_level_id: Id<ClientLevel>,
    pub name: String,
}

/// The level that counts for someone today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LevelNow {
    pub client_level_id: Id<ClientLevel>,
    pub name: String,
    /// The last day it counts, if there is one.
    #[schemars(with = "Option<String>")]
    pub last_day: Option<Date>,
}

/// Adds a level above all the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateClientLevel {
    pub name: Line<1, 80>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientLevelCreated {
    pub client_level_id: Id<ClientLevel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameClientLevel {
    pub client_level_id: Id<ClientLevel>,
    pub name: Line<1, 80>,
}

/// Says which level is above which.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrderClientLevels {
    /// All of them, the lowest first.
    pub client_level_ids: Vec<Id<ClientLevel>>,
}

/// Whoever has the level no longer does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveClientLevel {
    pub client_level_id: Id<ClientLevel>,
}

/// Gives a client a level by hand. It takes the place of the same level given before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GiveClientLevel {
    pub person_id: Id<Person>,
    pub client_level_id: Id<ClientLevel>,
    /// The last day it counts, such as `2027-06-30`. Without one, it counts until someone ends it.
    #[serde(default, deserialize_with = "or_blank")]
    pub last_day: Option<Typed<Date>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientLevelGiven {
    pub person_level_id: Id<PersonLevel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndClientLevel {
    pub person_level_id: Id<PersonLevel>,
}
