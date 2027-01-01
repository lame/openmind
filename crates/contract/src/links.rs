//! Short links for posts, emails and printed codes.

use openmind_core::id::{Discount, Id, MarketingPlan};
use openmind_core::looks::WebAddress;
use openmind_core::slug::Slug;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::Typed;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateShortLink {
    /// The page it leads to, beginning with `https://`.
    pub target: Typed<WebAddress>,
    /// Where it will stand, such as `instagram` or `door-poster`. Small letters and dashes.
    pub source: Typed<Slug>,
    /// What kind of place that is, such as `social`, `email` or `print`.
    pub medium: Typed<Slug>,
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
    /// A discount code to bring along, as `discount` in the address. The page of prices fills it in.
    #[serde(default)]
    pub discount_id: Option<Id<Discount>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ShortLinkInfo {
    pub code: String,
    /// What to copy.
    pub link: String,
    pub target: String,
    pub source: String,
    pub medium: String,
    pub plan_id: Option<Id<MarketingPlan>>,
    /// The discount code that it brings along.
    pub discount_code: Option<String>,
    /// How often it was opened, by people and by programs that look ahead.
    pub clicks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ShortLinks {
    pub items: Vec<ShortLinkInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeShortLink {
    pub code: String,
    /// The new page. What is already printed or posted leads there too.
    pub target: Typed<WebAddress>,
}
