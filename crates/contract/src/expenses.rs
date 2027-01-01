//! What a studio spends besides what the books know by themselves.

use jiff::civil::Date;
use openmind_core::expense::{ExpenseKind, PaidFrom};
use openmind_core::id::{Expense, Id, Merchant, Studio};
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed};

/// Writes down what was paid. Fees of Stripe and pay that was released are in the books already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddExpense {
    /// Whose books. It may be left out when the company has only one merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// The studio it is for. It has to be there when the money came from the drawer.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// When it was paid, at the earliest when the books began here. If that month is closed, it
    /// counts today.
    #[schemars(with = "Typed<Date>")]
    pub day: Date,
    pub kind: ExpenseKind,
    /// Who got the money.
    pub payee: Line<1, 100>,
    pub amount: Cents,
    pub from: PaidFrom,
    #[serde(default)]
    pub note: Option<Line<0, 300>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExpenseAdded {
    pub expense_id: Id<Expense>,
    /// The day it counts in the books.
    #[schemars(with = "String")]
    pub counts_on: Date,
}

/// It was wrong. If its month is closed, it is taken back today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveExpense {
    pub expense_id: Id<Expense>,
}

/// What was written down, as it counts in the books over some days. The amounts add up to what the
/// report of the month says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Expenses {
    pub merchant_id: Id<Merchant>,
    pub currency: String,
    /// The newest first.
    pub items: Vec<ExpenseInfo>,
    /// There were more than fit in here.
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExpenseInfo {
    pub expense_id: Id<Expense>,
    /// The studio it is for, when it was said.
    pub studio_id: Option<Id<Studio>>,
    pub studio: Option<String>,
    /// When it was paid.
    #[schemars(with = "String")]
    pub day: Date,
    /// The day it counts in the books. It is a later one when the month was closed.
    #[schemars(with = "String")]
    pub counts_on: Date,
    pub kind: ExpenseKind,
    pub payee: String,
    /// Below zero, one of a closed month was taken back.
    pub amount: Cents,
    pub from: PaidFrom,
    pub note: Option<String>,
    /// It was taken back, here or in a later month.
    pub is_removed: bool,
}
