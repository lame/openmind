//! Refunds that a provider carries out, from the first request until the money arrived.

use jiff::Timestamp;
use openmind_core::id::{Id, Merchant, Order, OrderLine, Payment, Person, Refund, Studio};
use openmind_core::money::Cents;
use openmind_core::payment::RefundState;

use crate::database::DbFault;
use crate::payments::ProviderRefund;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardRefundRow {
    pub id: Id<Refund>,
    pub payment: Id<Payment>,
    /// The order got nothing for this money, so all of it goes back, and the books never saw it.
    pub is_unused: bool,
    /// `None`: the tip.
    pub line: Option<Id<OrderLine>>,
    pub amount: Cents,
    /// Taken from what the client had still to get.
    pub unearned: Cents,
    /// Taken from what the client had already.
    pub earned: Cents,
    pub state: RefundState,
    /// `None` until the provider told us.
    pub provider: Option<ProviderRefund>,
    pub created_at: Timestamp,
}

/// Money that came for nothing, and has not gone back yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedMoney {
    pub payment: Id<Payment>,
    pub order: Id<Order>,
    pub amount: Cents,
    /// Of the last try.
    pub state: RefundState,
    pub since: Timestamp,
}

pub trait CardRefundRepo {
    /// One of money that came for nothing. The others come with what they take from an order.
    fn add_unused(
        &self,
        row: &CardRefundRow,
        reason: &str,
        by: Option<&Id<Person>>,
    ) -> Result<(), DbFault>;
    /// Of the orders of a studio, the oldest first.
    fn unused_money(&self, studio: &Id<Studio>, most: u32) -> Result<Vec<UnusedMoney>, DbFault>;
    fn get(&self, id: &Id<Refund>) -> Result<Option<CardRefundRow>, DbFault>;
    fn of_payment(&self, payment: &Id<Payment>) -> Result<Vec<CardRefundRow>, DbFault>;
    /// Its state and its number at the provider.
    fn change(&self, row: &CardRefundRow) -> Result<(), DbFault>;
    /// Payments of a merchant that came for nothing, and whose last try to go back failed.
    fn given_up(&self, merchant: &Id<Merchant>) -> Result<Vec<Id<Payment>>, DbFault>;
    /// Those of a merchant that are not over yet.
    fn open_of(&self, merchant: &Id<Merchant>) -> Result<Vec<CardRefundRow>, DbFault>;
}
