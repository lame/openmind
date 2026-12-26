//! Discount codes as marketing uses them: which plan they belong to, and what they brought in.

use jiff::Timestamp;
use openmind_core::id::{Discount, Id, MarketingPlan};
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::discounts::CodeOff;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarketingCodes {
    pub items: Vec<MarketingCodeInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarketingCodeInfo {
    pub discount_id: Id<Discount>,
    pub code: String,
    pub off: CodeOff,
    /// Whose sales it is for. Two merchants can have a code of the same name.
    pub merchant_name: String,
    /// Three letters, such as `USD`.
    pub currency: String,
    /// The days of the code are days there.
    pub time_zone: String,
    #[schemars(with = "String")]
    pub from: Timestamp,
    /// The first moment it no longer works.
    #[schemars(with = "Option<String>")]
    pub until: Option<Timestamp>,
    /// Whether it can be used now.
    pub works: bool,
    pub plan_id: Option<Id<MarketingPlan>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CodeResults {
    /// Of the codes that were used.
    pub items: Vec<CodeResult>,
}

/// Of paid sales, in the studios where the caller does marketing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CodeResult {
    pub discount_id: Id<Discount>,
    /// Without those that were given back in full.
    pub sales: u32,
    /// Of these, how many were the first thing that a client bought.
    pub new_clients: u32,
    /// Three letters, such as `USD`. Both amounts are in it.
    pub currency: String,
    /// What came in and stayed, without tax and tips. What went back as credit stayed. What was paid
    /// from a gift card or with credit came in before, so it does not count again.
    pub income: Cents,
    /// What the code took off.
    pub given: Cents,
}

/// Sales with the code count for its plan from then on, also those of before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPlanOfCode {
    pub discount_id: Id<Discount>,
    /// Nothing takes it out of its plan.
    #[serde(default)]
    pub plan_id: Option<Id<MarketingPlan>>,
}
