//! The variables and secrets of this instance, for what is live, for all tests, and for one test
//! deployment.

use jiff::Timestamp;
use openmind_core::variable::Variable;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// For whom a value counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "of", rename_all = "snake_case", deny_unknown_fields)]
pub enum VariablePlace {
    /// What visitors see.
    Live,
    /// Every test deployment that has no value of its own.
    Test,
    /// One test deployment, by its name, such as `pr-12`.
    Deployment { name: String },
}

/// Sets a value, or puts a new one in its place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveVariable {
    pub name: Variable,
    pub place: VariablePlace,
    pub value: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveVariable {
    pub name: Variable,
    pub place: VariablePlace,
}

/// Takes a test deployment off the list, with the values that are its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForgetDeployment {
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeTestKey {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveTestKey {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TestKey {
    /// Shown only now.
    pub key: Token,
}

/// Sent by a test deployment itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadTestVariables {
    pub key: Token,
    /// The name of the one that asks. Without one, it gets what counts for all.
    pub deployment: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TestVariables {
    pub values: Vec<TestVariable>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TestVariable {
    /// Text, because the one that asks can be of another release and know fewer.
    pub name: String,
    pub value: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Variables {
    /// This is a test deployment. It gets its values from the live one, and nothing can be changed
    /// here.
    pub is_test: bool,
    /// Every one there is, also without a value.
    pub items: Vec<VariableInfo>,
    /// Those that asked for their values, or have one of their own.
    pub deployments: Vec<DeploymentInfo>,
    /// When the key was made with which test deployments ask. `None`: none can.
    #[schemars(with = "Option<String>")]
    pub test_key_made_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VariableInfo {
    pub name: Variable,
    /// Its values are never shown.
    pub is_secret: bool,
    /// What this deployment was given at Cloudflare. It counts where no value is set.
    pub given: Option<GivenVariable>,
    pub values: Vec<VariableValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GivenVariable {
    /// `None` for a secret.
    pub value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VariableValue {
    pub place: VariablePlace,
    /// `None` for a secret.
    pub value: Option<String>,
    /// `false`: the root key is another one now, so it has to be set again.
    pub works: bool,
    #[schemars(with = "String")]
    pub changed_at: Timestamp,
    pub changed_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeploymentInfo {
    pub name: String,
    /// When it last asked for its values. `None`: never yet.
    #[schemars(with = "Option<String>")]
    pub seen_at: Option<Timestamp>,
}
