//! Signing in with another service, such as Google.

use openmind_core::id::{Challenge, Id};
use openmind_core::outside::Provider;
use openmind_core::sign_in::Client;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartOutsideSignIn {
    pub provider: Provider,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OutsideStarted {
    /// The service sends the same text back as `state`.
    pub challenge_id: Id<Challenge>,
    /// Where to send the person.
    pub address: String,
    /// To keep in this browser until the person comes back. It is not in the address, so nobody
    /// can make someone finish a sign-in that they did not begin.
    pub browser_secret: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishOutsideSignIn {
    pub challenge_id: Id<Challenge>,
    pub browser_secret: Token,
    /// What the service gave the person to bring back.
    pub code: Token,
    pub client: Client,
}

/// Turns a service on, or changes our name and secret there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetSignInProvider {
    pub provider: Provider,
    pub client_id: String,
    pub secret: ServiceSecret,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServiceSecret {
    /// The "client secret" of most services.
    Text { secret: Token },
    /// What Apple gives in its place.
    AppleKey {
        team_id: String,
        key_id: String,
        /// The text of the `.p8` file.
        private_key: Token,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveSignInProvider {
    pub provider: Provider,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignInProviders {
    /// Every service there could be.
    pub items: Vec<ProviderInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProviderInfo {
    pub provider: Provider,
    pub name: String,
    /// Our name there. Missing while it is off.
    pub client_id: Option<String>,
    /// To enter at the service as the place where people come back.
    pub return_address: String,
}
