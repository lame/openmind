//! Clients who bring a friend.

use jiff::Timestamp;
use openmind_core::discount::DiscountCode;
use openmind_core::id::{CreditMove, Id, Merchant, Order, Person, Studio};
use openmind_core::money::Cents;
use openmind_core::order::{Discount as Off, OrderState};
use openmind_core::referral::ReferralState;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferralOfferRow {
    pub merchant: Id<Merchant>,
    pub is_on: bool,
    /// What the friend gets off the first sale.
    pub off: Off,
    /// What the client gets.
    pub reward: Cents,
    pub version: u32,
}

/// A sale to a friend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferralRow {
    pub order: Id<Order>,
    pub merchant: Id<Merchant>,
    pub referrer: Id<Person>,
    pub friend: Id<Person>,
    pub reward: Cents,
    pub state: ReferralState,
    pub created_at: Timestamp,
}

/// One that waits, with what decides about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueReferral {
    pub row: ReferralRow,
    pub studio: Id<Studio>,
    pub sale: OrderState,
    /// The friend, or whoever they bought for.
    pub has_come: bool,
}

/// Of the friends who paid, and did not get all of it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferralSums {
    pub merchant: Id<Merchant>,
    pub friends: u32,
    pub rewarded: u32,
    pub income: Cents,
    /// Off the first sales.
    pub given: Cents,
    pub rewards: Cents,
}

/// What came of the friends of one client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brought {
    pub merchant: Id<Merchant>,
    /// They bought something, and nobody got the reward yet.
    pub waiting: u32,
    pub rewarded: u32,
    pub rewards: Cents,
}

pub trait ReferralRepo {
    fn offers(&self) -> Result<Vec<ReferralOfferRow>, DbFault>;
    /// One with version 0 is new. Any other is written only if the version is still that of the row.
    fn set_offer(&self, row: &ReferralOfferRow) -> Result<Saved, DbFault>;
    fn code_of(&self, person: &Id<Person>) -> Result<Option<DiscountCode>, DbFault>;
    fn whose(&self, code: &DiscountCode) -> Result<Option<Id<Person>>, DbFault>;
    fn add_code(&self, code: &DiscountCode, person: &Id<Person>) -> Result<(), DbFault>;
    /// Whether an email address of one is an email address of the other.
    fn share_address(&self, one: &Id<Person>, other: &Id<Person>) -> Result<bool, DbFault>;
    /// Whether they are paying, or have paid, for something with the code of a client.
    fn has_begun(&self, friend: &Id<Person>) -> Result<bool, DbFault>;
    fn add(&self, row: &ReferralRow) -> Result<(), DbFault>;
    fn of_order(&self, order: &Id<Order>) -> Result<Option<ReferralRow>, DbFault>;
    /// Those that can be decided, of clients who are still here. A visit counts if it was over by `came_by`.
    fn due(&self, came_by: Timestamp, most: u32) -> Result<Vec<DueReferral>, DbFault>;
    /// `credit` is the reward, and there is one exactly when it is rewarded.
    fn settle(
        &self,
        order: &Id<Order>,
        state: ReferralState,
        credit: Option<&Id<CreditMove>>,
    ) -> Result<(), DbFault>;
    /// The money of this sale did not go back after all, so nobody is refused for it.
    fn wait_again(&self, order: &Id<Order>) -> Result<(), DbFault>;
    fn brought_by(&self, referrer: &Id<Person>) -> Result<Vec<Brought>, DbFault>;
    /// In these studios.
    fn sums(&self, studios: &[Id<Studio>]) -> Result<Vec<ReferralSums>, DbFault>;
}
