//! What someone has on their own home page.

use openmind_core::slug::Slug;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::Typed;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyFavorites {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyFavorites {
    /// The short names of actions and pages of the app, in their order. `None`: nothing was chosen, so
    /// the app shows the start for the role. A name that the app no longer knows is left out there.
    pub keys: Option<Vec<String>>,
}

/// Replaces all of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyFavorites {
    /// Each once, in the order they are shown. Empty: none at all. `None`: back to the start for the
    /// role.
    #[schemars(length(max = 24))]
    pub keys: Option<Vec<Typed<Slug>>>,
}
