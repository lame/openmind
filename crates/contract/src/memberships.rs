//! Memberships: what members and staff do with one after it began. It begins with a sale.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Id, Membership, Order, Person, Product, Studio};
use openmind_core::membership::MembershipState;
use openmind_core::money::Cents;
use openmind_core::payment::PaymentFailure;
use openmind_core::product::{BillingInterval, FreezePolicy};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::saved_cards::SavedCard;
use crate::typed::Typed;

/// Stops a membership for some days. The paid days it takes are given back after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreezeMembership {
    pub membership_id: Id<Membership>,
    /// Today, or a later day that is paid for already.
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    /// The first day it goes on.
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}

/// The same, by the member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreezeMyMembership {
    pub membership_id: Id<Membership>,
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}

/// Ends a freeze today, or calls off one that is planned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnfreezeMembership {
    pub membership_id: Id<Membership>,
}

/// The same, by the member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnfreezeMyMembership {
    pub membership_id: Id<Membership>,
}

/// When a membership is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeaveWhen {
    /// After what is paid for, and after the months the member agreed to stay.
    AsAgreed,
    /// After what is paid for.
    PaidDaysOver,
    Today,
}

/// Ends a membership.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndMembership {
    pub membership_id: Id<Membership>,
    pub when: LeaveWhen,
}

/// Leaves, as agreed: after what is paid for and after the months the member agreed to stay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndMyMembership {
    pub membership_id: Id<Membership>,
}

/// The member stays after all.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeepMembership {
    pub membership_id: Id<Membership>,
}

/// The same, by the member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeepMyMembership {
    pub membership_id: Id<Membership>,
}

/// Lets go of a period that nobody paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaivePeriod {
    pub order_id: Id<Order>,
}

/// Goes on billing after it stood still. The periods that are over are not charged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResumeBilling {
    pub membership_id: Id<Membership>,
}

/// The memberships of a client, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientMemberships {
    pub person_id: Id<Person>,
}

/// The memberships of the caller, or of someone they look after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyMemberships {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

/// What clients still owe to a studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOwed {
    pub studio_id: Id<Studio>,
    /// Only those with a higher number, for the next page.
    #[serde(default)]
    pub above: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Memberships {
    pub items: Vec<MembershipInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MembershipInfo {
    pub membership_id: Id<Membership>,
    pub person_id: Id<Person>,
    pub payer_id: Id<Person>,
    pub product_id: Id<Product>,
    /// By language.
    pub name: BTreeMap<String, String>,
    pub state: MembershipState,
    /// For each period, before tax that is added. Missing for who may not see it.
    pub price: Option<Cents>,
    pub every: BillingInterval,
    pub freeze_policy: FreezePolicy,
    #[schemars(with = "String")]
    pub started_on: Date,
    /// The first day that is not paid for.
    #[schemars(with = "String")]
    pub next_bill_on: Date,
    /// The member agreed to stay until this day.
    #[schemars(with = "Option<String>")]
    pub committed_until: Option<Date>,
    /// The first day without it.
    #[schemars(with = "Option<String>")]
    pub end_on: Option<Date>,
    /// A freeze that runs or is planned.
    pub freeze: Option<FreezeInfo>,
    /// Billing waits until someone looks at it.
    pub is_on_hold: bool,
    /// What it is charged to. Missing if there is none, and for who may not see the price.
    pub card: Option<SavedCard>,
    pub owed: Vec<OwedPeriod>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FreezeInfo {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
}

/// A period that is not paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OwedPeriod {
    pub order_id: Id<Order>,
    #[schemars(with = "String")]
    pub from: Date,
    /// With tax.
    pub total: Cents,
    /// Three letters, such as `USD`.
    pub currency: String,
    /// When the saved card is charged again.
    #[schemars(with = "Option<String>")]
    pub next_try_at: Option<Timestamp>,
    /// What became of the last try by card.
    pub failure: Option<PaymentFailure>,
}
