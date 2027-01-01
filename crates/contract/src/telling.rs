//! What people decide about the emails they get.

use openmind_core::id::{Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::Within;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyReminders {
    /// Someone they look after. If it is left out, it is about the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Reminders {
    /// 0 is never. Missing for someone who left it to the studio.
    pub hours_before: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyReminders {
    /// Someone they look after. If it is left out, it is about the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// 0 is never. If it is left out, the studio decides. A week at the most.
    #[serde(default)]
    pub hours_before: Option<Within<u16, 0, 168>>,
}
