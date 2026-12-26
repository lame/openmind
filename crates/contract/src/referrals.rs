//! A client brings a friend: the friend pays less, and the client gets credit.

use openmind_core::id::{Id, Merchant, Studio};
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::discounts::CodeOff;

/// What a merchant promises.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReferralOffer {
    /// While it is off, no code of a client works. What was promised before is still given.
    pub is_on: bool,
    /// What the friend gets off the first sale.
    pub off: CodeOff,
    /// The credit that the client gets, once the friend has come.
    pub reward: Cents,
    /// To send with the next change.
    pub version: u32,
}

/// Those of the studios where the caller does marketing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReferralResults {
    pub items: Vec<ReferralResult>,
}

/// One merchant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReferralResult {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    /// Three letters, such as `USD`. All amounts are in it.
    pub currency: String,
    /// Nothing until someone has set it.
    pub offer: Option<ReferralOffer>,
    /// Who bought something with the code of a client, and did not get all of it back.
    pub friends: u32,
    /// For how many a client got the reward.
    pub rewarded: u32,
    /// What came in and stayed of the first sales, without tax and tips.
    pub income: Cents,
    /// What the friends got off.
    pub given: Cents,
    /// The credit that clients got.
    pub rewards: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetReferralOffer {
    pub merchant_id: Id<Merchant>,
    pub is_on: bool,
    pub off: CodeOff,
    /// More than zero.
    pub reward: Cents,
    /// That of the offer so far, or 0 when there is none.
    pub version: u32,
}

/// The caller's own code, and what became of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyReferrals {
    /// Nothing until the caller has asked for one.
    pub code: Option<String>,
    /// The page of prices with the code filled in.
    pub link: Option<String>,
    /// Who promises something now, and who did when the caller brought someone.
    pub items: Vec<MyReferral>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyReferral {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    /// The studios where the code works.
    pub studio_ids: Vec<Id<Studio>>,
    /// Three letters, such as `USD`.
    pub currency: String,
    /// Nothing while the offer is off.
    pub offer: Option<ReferralPromise>,
    /// For how many friends who bought something the reward is still to come. It never says who.
    pub waiting: u32,
    /// For how many the caller got credit.
    pub rewarded: u32,
    pub rewards: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReferralPromise {
    /// What a friend gets off the first sale.
    pub off: CodeOff,
    /// The credit that the caller gets, once the friend has come.
    pub reward: Cents,
}

/// Gives the caller a code to pass on. Whoever has one keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartReferring {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReferralCode {
    pub code: String,
    pub link: String,
}
