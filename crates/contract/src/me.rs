//! What a person sees and changes about themselves.

use crate::levels::LevelNow;
use crate::sign_in::SecondWay;
use crate::site_sessions::SiteSessionInfo;
use crate::team::HeldRole;
use jiff::Timestamp;
use openmind_core::access::Permission;
use openmind_core::id::{AuthSession, Id, Person, Studio};
use openmind_core::sign_in::{Client, Proof};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Me {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// Empty for a client.
    pub roles: Vec<HeldRole>,
    /// What the roles let them do. The app shows only that.
    pub permissions: Vec<HeldPermission>,
    /// As a client.
    pub level: Option<LevelNow>,
    pub has_password: bool,
    /// The second factors that would be asked for at the next sign-in.
    pub second_ways: Vec<SecondWay>,
    /// Whether they may take serious steps now, such as a refund, without signing in again.
    pub strong: bool,
    /// They work here, but this sign-in showed only one factor. Until it shows a second one, they are
    /// only a client, and `roles` and `permissions` are empty.
    pub needs_second_factor: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HeldPermission {
    pub permission: Permission,
    /// Without one, it counts in the whole company.
    pub studio_id: Option<Id<Studio>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateMe {
    #[schemars(length(min = 1, max = 80))]
    pub given_name: String,
    /// May be empty.
    #[schemars(length(max = 80))]
    pub family_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sessions {
    pub items: Vec<SessionInfo>,
    /// Apart from those: the studio's websites.
    pub sites: Vec<SiteSessionInfo>,
}

/// One place where the person is signed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionInfo {
    pub session_id: Id<AuthSession>,
    pub client: Client,
    pub proof: Proof,
    #[schemars(with = "String")]
    pub created_at: Timestamp,
    #[schemars(with = "String")]
    pub last_seen_at: Timestamp,
    /// The one that asks.
    pub current: bool,
}

/// Signs another browser or phone out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndSession {
    pub session_id: Id<AuthSession>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SignOut {}

/// Nothing more to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Done {}
