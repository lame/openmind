//! The company's own settings.

use openmind_core::id::{Id, Merchant};
use openmind_core::locale::Locale;
use openmind_core::merchant::MerchantState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::instance::Brand;
use crate::typed::{Line, Typed};

/// What the company says about itself, for whoever may change it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CompanyInfo {
    pub name: String,
    pub default_language: String,
    pub brand: Brand,
    /// Who takes the money: one, or one for each owner in a franchise.
    pub merchants: Vec<MerchantInfo>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MerchantInfo {
    pub merchant_id: Id<Merchant>,
    pub name: String,
    /// Clients can book only with one that is `live`.
    pub state: MerchantState,
}

/// The company's name, language and look, all replaced at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeCompany {
    /// Shown to clients on every page and message.
    pub name: Line<1, 80>,
    /// Used when nobody has chosen a language, such as `en` or `es-US`.
    pub default_language: Typed<Locale>,
    pub brand: Brand,
    /// The version that was seen before the change. A stale one is refused.
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CompanyChanged {
    /// To send with the next change.
    pub version: u32,
}
