//! Who works here, and what each of them may do.

use openmind_core::access::{Permission, Role};
use openmind_core::contact::Email;
use openmind_core::id::{CustomRole, Id, Person, RoleGrant, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed, or_blank};

/// One of the roles that every company has, or one that this company made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoleChoice {
    Named { role: Role },
    Custom { custom_role_id: Id<CustomRole> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HeldRole {
    pub role: RoleChoice,
    /// Of a role the company made. The app has the names of the others, in each language.
    pub custom_name: Option<String>,
    /// Without one, the role is held in the whole company.
    pub studio_id: Option<Id<Studio>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Team {
    pub items: Vec<TeamMember>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TeamMember {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// Their powers add up.
    pub roles: Vec<GivenRole>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GivenRole {
    /// To take the role away again.
    pub role_grant_id: Id<RoleGrant>,
    pub held: HeldRole,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Roles {
    /// Those that every company has. They cannot be changed.
    pub named: Vec<NamedRole>,
    /// Those that this company made.
    pub custom: Vec<CustomRoleInfo>,
    /// What a role of the company can hold. The rest is only for owners and admins.
    pub can_pick: Vec<Permission>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NamedRole {
    pub role: Role,
    pub permissions: Vec<Permission>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CustomRoleInfo {
    pub custom_role_id: Id<CustomRole>,
    pub name: String,
    pub permissions: Vec<Permission>,
    /// To send with the next change.
    pub version: u32,
}

/// Makes a role that the company puts together itself, such as "Weekend desk".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateRole {
    pub name: Line<1, 80>,
    #[schemars(length(min = 1))]
    pub permissions: Vec<Permission>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RoleCreated {
    pub custom_role_id: Id<CustomRole>,
}

/// Replaces the name and the permissions. It counts at once for everyone who holds the role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRole {
    pub custom_role_id: Id<CustomRole>,
    pub name: Line<1, 80>,
    #[schemars(length(min = 1))]
    pub permissions: Vec<Permission>,
    /// The version that was seen before the change. A stale one is refused.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveRole {
    pub custom_role_id: Id<CustomRole>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GiveRole {
    pub person_id: Id<Person>,
    pub role: RoleChoice,
    /// Without one, the role is for the whole company. That of an owner or an admin always is.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// Needed with the first role and with that of an owner, and only then: the email with which they
    /// sign in, as they told it. It is added if they do not have it yet, and every other way into
    /// their account ends.
    #[serde(default, deserialize_with = "or_blank")]
    pub email: Option<Typed<Email>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RoleGiven {
    pub role_grant_id: Id<RoleGrant>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeRole {
    pub role_grant_id: Id<RoleGrant>,
}
