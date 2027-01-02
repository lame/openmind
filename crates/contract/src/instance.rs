//! What an app asks an instance first: who it is, and what it can do.

use openmind_core::connection::Connection;
use openmind_core::looks::Color;
use openmind_core::outside::Provider;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Typed, or_blank};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Instance {
    /// The company's name.
    pub name: String,
    pub brand: Brand,
    /// The languages the company uses, its default one first.
    pub languages: Vec<String>,
    /// The other services that people can sign in with.
    pub sign_in_with: Vec<OutsideService>,
    pub api: ApiVersions,
    /// How this browser reached the instance. With an `older` connection a client should be told to
    /// update it, and whoever works here cannot sign in.
    pub connection: Connection,
    /// What this instance offers beyond the basics. An app hides what is not here, and ignores
    /// a word it does not know.
    pub features: Vec<String>,
    /// Whether the studio keeps this browser ready at its front desk. While nobody is at it, the app
    /// asks there for a name and a PIN.
    #[serde(default)]
    pub desk_computer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OutsideService {
    pub provider: Provider,
    pub name: String,
}

/// How the company looks. Everything may be missing: the app has its own look.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Brand {
    /// The main colour, such as `#336699`.
    #[serde(default, deserialize_with = "or_blank")]
    pub color: Option<Typed<Color>>,
}

/// The versions of the API this instance answers, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ApiVersions {
    pub oldest: u16,
    pub newest: u16,
}

pub const API: ApiVersions = ApiVersions {
    oldest: 1,
    newest: 1,
};
