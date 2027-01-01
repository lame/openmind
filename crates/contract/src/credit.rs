//! Money that a studio owes a client, for them to spend there.

use jiff::Timestamp;
use openmind_core::credit::CreditReason;
use openmind_core::id::{Id, Merchant, Person, Studio};
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The credit of a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientCredit {
    pub person_id: Id<Person>,
}

/// The caller's own credit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyCredit {}

/// One for each merchant where they ever had some. Credit of one cannot be spent at another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Credits {
    pub items: Vec<CreditInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CreditInfo {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    /// The studios where it can be spent.
    pub studio_ids: Vec<Id<Studio>>,
    /// Three letters, such as `USD`.
    pub currency: String,
    /// The clock of the merchant, such as `America/New_York`.
    pub time_zone: String,
    /// What they can spend.
    pub left: Cents,
    /// What stands still besides, because a bank took back the money that it came from.
    pub stopped: Cents,
    /// The old system still keeps it, so it cannot be spent here yet.
    pub followed: bool,
    /// The last 50, the newest first.
    pub moves: Vec<CreditMoveInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CreditMoveInfo {
    /// Below zero when it was spent or taken back.
    pub amount: Cents,
    pub reason: CreditReason,
    /// What staff wrote, for staff only.
    pub note: Option<String>,
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// Gives a client credit for nothing, or takes some back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeCredit {
    /// It can be spent at every studio of the same merchant.
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    /// Below zero to take some back.
    pub amount: Cents,
    /// Why, for staff.
    #[schemars(length(min = 1, max = 300))]
    pub note: String,
}
