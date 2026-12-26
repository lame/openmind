//! Refunds that a provider carries out, from the first request until the money arrived.

use jiff::Timestamp;
use openmind_core::id::{Id, Merchant, OrderLine, Payment, Refund};
use openmind_core::money::Cents;
use openmind_core::payment::RefundState;

use crate::database::DbFault;
use crate::payments::ProviderRefund;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardRefundRow {
    pub id: Id<Refund>,
    pub payment: Id<Payment>,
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

pub trait CardRefundRepo {
    fn get(&self, id: &Id<Refund>) -> Result<Option<CardRefundRow>, DbFault>;
    fn of_payment(&self, payment: &Id<Payment>) -> Result<Vec<CardRefundRow>, DbFault>;
    /// Its state and its number at the provider.
    fn change(&self, row: &CardRefundRow) -> Result<(), DbFault>;
    /// Whether a refund of this merchant is not over yet.
    fn any_open(&self, merchant: &Id<Merchant>) -> Result<bool, DbFault>;
}
