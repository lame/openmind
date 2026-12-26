//! Codes that make a sale cheaper.

use std::num::NonZeroU32;

use jiff::Timestamp;
use openmind_core::discount::{DiscountCode, DiscountFacts};
use openmind_core::id::{Discount, Id, Merchant, Order, Person};
use openmind_core::money::Cents;
use openmind_core::order::Discount as Off;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscountRow {
    pub id: Id<Discount>,
    pub merchant: Id<Merchant>,
    pub code: DiscountCode,
    pub off: Off,
    pub from: Timestamp,
    pub until: Option<Timestamp>,
    pub most: Option<NonZeroU32>,
    pub most_each: Option<NonZeroU32>,
    pub version: u32,
}

impl DiscountRow {
    pub fn facts(&self, (used, used_by_buyer): (u32, u32)) -> DiscountFacts {
        DiscountFacts {
            from: self.from,
            until: self.until,
            most: self.most,
            most_each: self.most_each,
            used,
            used_by_buyer,
        }
    }
}

pub trait DiscountRepo {
    /// The newest first, each with how often it was used.
    fn all(&self) -> Result<Vec<(DiscountRow, u32)>, DbFault>;
    fn get(&self, discount: &Id<Discount>) -> Result<Option<DiscountRow>, DbFault>;
    fn by_code(
        &self,
        merchant: &Id<Merchant>,
        code: &DiscountCode,
    ) -> Result<Option<DiscountRow>, DbFault>;
    fn add(&self, row: &DiscountRow) -> Result<(), DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it.
    fn change(&self, row: &DiscountRow) -> Result<Saved, DbFault>;
    /// By everyone, and by this person. An order that was given up does not count.
    fn uses(
        &self,
        discount: &Id<Discount>,
        buyer: Option<&Id<Person>>,
    ) -> Result<(u32, u32), DbFault>;
    fn add_use(
        &self,
        discount: &Id<Discount>,
        order: &Id<Order>,
        buyer: Option<&Id<Person>>,
        amount: Cents,
    ) -> Result<(), DbFault>;
}
