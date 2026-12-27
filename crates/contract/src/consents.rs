//! Who agreed to get marketing email.

use jiff::Timestamp;
use openmind_core::consent::{ConsentState, Evidence};
use openmind_core::id::{Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Consents {
    pub marketing_email: ConsentState,
    /// Missing when nobody ever said anything.
    pub evidence: Option<Evidence>,
    #[schemars(with = "Option<String>")]
    pub at: Option<Timestamp>,
    /// Since when emails to their address come back. Until one arrives, no news go out to it.
    #[schemars(with = "Option<String>")]
    pub comes_back_since: Option<Timestamp>,
    /// They want no emails that ask them to come back.
    /// `None` for anyone who reads about someone else: it is between them and their mailbox.
    #[serde(default)]
    pub no_we_miss_you: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetWeMissYou {
    /// Whether the studio may write when they have not come for a while. It takes a yes to news and
    /// offers too.
    pub is_wanted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PauseWeMissYou {
    /// From the link at the end of the email.
    pub token: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyConsents {
    /// Whether the studio may send news and offers by email.
    pub marketing_email: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPersonConsents {
    pub person_id: Id<Person>,
}

/// What the person said to someone who works there. Their own no can't be turned into a yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPersonConsents {
    pub person_id: Id<Person>,
    pub marketing_email: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StopMarketing {
    /// From the link at the end of the email.
    pub token: String,
}
