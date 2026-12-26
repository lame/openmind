//! The company's own settings.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::instance::Brand;

/// What the company says about itself, for whoever may change it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CompanyInfo {
    pub name: String,
    pub default_language: String,
    pub brand: Brand,
    /// To send with the next change.
    pub version: u32,
}

/// The company's name, language and look, all replaced at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeCompany {
    /// Shown to clients on every page and message.
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// Used when nobody has chosen a language, such as `en` or `es-US`.
    pub default_language: String,
    pub brand: Brand,
    /// The version that was seen before the change. A stale one is refused.
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CompanyChanged {
    /// To send with the next change.
    pub version: u32,
}
