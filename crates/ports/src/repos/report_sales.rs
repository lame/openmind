//! What reports count of the money: what was sold, what went back, and what visits were worth.

use jiff::Timestamp;
use openmind_core::id::{Id, Order, Person, Product, Service, Studio};
use openmind_core::money::Cents;
use openmind_core::report::SalesBehind;

use super::people::PersonName;
use super::reports::Asked;
use crate::database::DbFault;

/// The days of a report at one studio, as moments of its clock. `before` is no longer in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFor {
    pub studio: Id<Studio>,
    pub since: Timestamp,
    pub before: Timestamp,
}

/// Orders that were paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrdersPaid {
    pub orders: u32,
    pub tips: Cents,
    pub tax: Cents,
}

/// Without tax and tips.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoldRow {
    pub product: Id<Product>,
    /// Money for later, so no sale yet.
    pub is_gift_card: bool,
    pub count: u32,
    pub sold: Cents,
    pub discounts: Cents,
    /// Given back in these days, also of what was sold before them.
    pub refunded: Cents,
}

/// What the visits to a service were worth, by the instructor of the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorthRow {
    pub service: Id<Service>,
    pub instructor: Option<Id<Person>>,
    pub worth: Cents,
}

/// Which orders of a report.
#[derive(Clone, Copy, Debug)]
pub struct OrdersBehind<'a> {
    pub number: SalesBehind,
    /// Not for tips.
    pub product: Option<&'a Id<Product>>,
    /// Only those with a lower number: the last one of the page before.
    pub below: Option<u32>,
    pub most: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderBehindRow {
    pub order: Id<Order>,
    pub number: u32,
    pub studio: Id<Studio>,
    /// Missing for a sale at the desk to someone who gave no name.
    pub buyer: Option<PersonName>,
    pub amount: Cents,
    /// When it was paid, or when money last went back.
    pub at: Timestamp,
}

pub trait ReportSalesRepo {
    fn paid(&self, spans: &[OpenFor]) -> Result<OrdersPaid, DbFault>;
    fn sold(&self, spans: &[OpenFor]) -> Result<Vec<SoldRow>, DbFault>;
    fn worth(&self, asked: Asked<'_>) -> Result<Vec<WorthRow>, DbFault>;
    /// The latest order first.
    fn orders_behind(
        &self,
        spans: &[OpenFor],
        behind: OrdersBehind<'_>,
    ) -> Result<Vec<OrderBehindRow>, DbFault>;
}
