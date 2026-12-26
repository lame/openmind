//! The books of a merchant: a statement over some days, and closing a month.

use jiff::civil::Date;
use openmind_core::books::Group;
use openmind_core::id::{Id, Merchant};
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoneyStatement {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    /// Three letters, such as `USD`. Every amount is in it.
    pub currency: String,
    /// What was earned and what it cost, over the days asked for.
    pub earned: Vec<StatementLine>,
    pub income: Cents,
    pub costs: Cents,
    /// Income less costs.
    pub result: Cents,
    /// What the studio has and owes at the end of the last day.
    pub standing: Vec<StatementLine>,
    /// The last day of the last closed month.
    #[schemars(with = "Option<String>")]
    pub closed_through: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StatementLine {
    /// Such as `revenue_classes` or `deferred_revenue`.
    pub account: String,
    pub group: Group,
    /// Income and debts are above zero.
    pub amount: Cents,
    /// Another merchant of the franchise, when this is owed by it, or to it when below zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_merchant_id: Option<Id<Merchant>>,
}

/// Closes the books up to a day. Nothing can be written there afterwards, and it cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseMonth {
    /// Whose books. It may be left out when the company has only one merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// The last day of a month that is over, such as `2026-11-30`.
    #[schemars(with = "String")]
    pub through: Date,
}
