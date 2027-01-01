//! Codes that make a sale cheaper.

use jiff::Timestamp;
use openmind_core::discount::DiscountCode;
use openmind_core::id::{Discount, Id, Merchant};
use openmind_core::looks::As;
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Typed, Within};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Discounts {
    pub items: Vec<DiscountInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DiscountInfo {
    pub discount_id: Id<Discount>,
    pub merchant_id: Id<Merchant>,
    /// Three letters, such as `USD`.
    pub currency: String,
    pub plan: DiscountPlan,
    /// By sales that are paid, or that somebody is paying now.
    pub used: u32,
    /// To send with the next change.
    pub version: u32,
}

/// What a code does, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscountPlan {
    /// Letters, digits and dashes, with at least one letter. Small and large letters are the same.
    pub code: Typed<DiscountCode>,
    pub off: CodeOff,
    /// Nothing means from now on.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub from: Option<Timestamp>,
    /// The first moment it no longer works.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub until: Option<Timestamp>,
    /// How many sales it works for.
    #[serde(default)]
    pub most_uses: Option<Within<u32, 1, { u32::MAX }>>,
    /// How many sales of one client it works for.
    #[serde(default)]
    pub most_each: Option<Within<u32, 1, { u32::MAX }>>,
}

/// Off the whole sale, before tax that is added. Of a membership only the first payment is cheaper.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum CodeOff {
    /// In hundredths of a percent: 1000 is 10%.
    Percent {
        bps: Within<u16, 1, 10000>,
    },
    Amount {
        amount: Cents,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateDiscount {
    /// Whose sales. It may be left out when the company has only one merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    pub plan: DiscountPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DiscountCreated {
    pub discount_id: Id<Discount>,
}

/// Sales that were started keep what they had. To end a code, set `until` to now, or to its `from` if
/// it has not begun.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeDiscount {
    pub discount_id: Id<Discount>,
    pub plan: DiscountPlan,
    pub version: u32,
}
