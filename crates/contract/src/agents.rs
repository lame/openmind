//! Letting a program act for a person, and stopping it.

use jiff::Timestamp;
use openmind_core::access::ApiScope;
use openmind_core::id::{ApiGrant, Id, Person};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// What a program sent the person here with, as it stands in the address (OAuth 2.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetAccessAsked {
    pub client_id: String,
    pub redirect_uri: String,
    pub response_type: Option<String>,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub resource: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AccessAsked {
    /// For the person to decide.
    Ask(AccessInfo),
    /// The program asked in a wrong way. Send the person back, so that it can tell them.
    Back { address: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AccessInfo {
    /// The name the program gives itself. Nobody checked it.
    pub program: String,
    /// The site that describes it. `None` for one that the company wrote down.
    pub site: Option<String>,
    /// It says that it is a tool of Openmind's own. Any program can say so.
    pub is_built_in: bool,
    pub returns_to: ReturnPlace,
    /// What it asks for, and what is of use for this person.
    pub scopes: Vec<ApiScope>,
    /// Where to send the person if they say no.
    pub refuse_address: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReturnPlace {
    Site {
        host: String,
    },
    ThisComputer,
    /// Our own page shows a code, and the person types it into the program.
    ShownCode,
    App {
        scheme: String,
    },
}

/// The person says yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AllowAgent {
    pub asked: GetAccessAsked,
    /// Some of those that were asked for.
    pub scopes: Vec<ApiScope>,
    #[schemars(range(min = 1, max = 365))]
    pub days: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AgentAllowed {
    /// Where to send the person now. It holds a code that works once.
    pub address: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Grants {
    pub items: Vec<GrantInfo>,
    /// What an assistant is given to connect: our MCP server.
    pub address: String,
    /// What an API key can be allowed.
    pub scopes: Vec<ApiScope>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GrantInfo {
    pub api_grant_id: Id<ApiGrant>,
    pub program: String,
    /// It has a key, and no person takes part when it signs in.
    pub is_key: bool,
    pub person_id: Id<Person>,
    pub person_name: String,
    pub scopes: Vec<ApiScope>,
    #[schemars(with = "String")]
    pub granted_at: Timestamp,
    /// To the hour.
    #[schemars(with = "Option<String>")]
    pub last_used_at: Option<Timestamp>,
    #[schemars(with = "String")]
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndGrant {
    pub api_grant_id: Id<ApiGrant>,
}

/// Ends all grants at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StopAgents {
    /// Those of everyone, not only one's own.
    pub everyone: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateApiKey {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub scopes: Vec<ApiScope>,
    #[schemars(range(min = 1, max = 365))]
    pub days: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ApiKeyMade {
    pub api_grant_id: Id<ApiGrant>,
    /// Shown only now. Sent as `Authorization: Bearer ...`.
    pub key: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Programs {
    pub items: Vec<ProgramInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProgramInfo {
    /// What the program sends as `client_id`.
    pub client_id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
}

/// For a program that does not describe itself at an address of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddProgram {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[schemars(length(min = 1, max = 10))]
    pub redirect_uris: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveProgram {
    pub client_id: String,
}
