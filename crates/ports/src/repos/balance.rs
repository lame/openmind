//! What was read of the balance that a provider keeps for a merchant.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::balance::{BalanceLine, Share};
use openmind_core::id::{Connection, Id, Merchant, Order, Payment, Payout};
use openmind_core::money::{Cents, Currency};

use crate::database::DbFault;
use crate::payments::{ProviderMove, ProviderPayout};
use crate::service::SafeCode;

/// How far an account was read, and what was in it then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// What came before is not looked at.
    pub from: Timestamp,
    pub until: Timestamp,
    pub held: Share,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineRow {
    pub merchant: Id<Merchant>,
    pub known_as: ProviderMove,
    pub at: Timestamp,
    pub line: BalanceLine,
    /// The provider's own word, for a line that we do not know.
    pub word: Option<SafeCode>,
    pub currency: Currency,
    pub share: Share,
    pub payment: Option<Id<Payment>>,
    pub payout: Option<Id<Payout>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayoutRow {
    pub id: Id<Payout>,
    pub merchant: Id<Merchant>,
    pub known_as: ProviderPayout,
    /// Above zero, it went to the bank.
    pub amount: Cents,
    pub arrives_on: Date,
    pub has_failed: bool,
}

/// A line that a person has to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OddLine {
    pub row: LineRow,
    /// The sale that it is about.
    pub order: Option<Id<Order>>,
}

pub trait BalanceRepo {
    /// `None` for an account that was never connected.
    fn reading(&self, account: &Id<Connection>) -> Result<Option<Reading>, DbFault>;
    fn keep_reading(&self, account: &Id<Connection>, reading: &Reading) -> Result<(), DbFault>;
    fn has(&self, merchant: &Id<Merchant>, line: &ProviderMove) -> Result<bool, DbFault>;
    fn add(&self, row: &LineRow) -> Result<(), DbFault>;
    /// Notes what was taken from a payment when it came in.
    fn keep_fees(&self, payment: &Id<Payment>, line: &BalanceLine) -> Result<(), DbFault>;
    fn payout(
        &self,
        merchant: &Id<Merchant>,
        known_as: &ProviderPayout,
    ) -> Result<Option<PayoutRow>, DbFault>;
    fn add_payout(&self, row: &PayoutRow) -> Result<(), DbFault>;
    fn payout_failed(&self, id: &Id<Payout>) -> Result<(), DbFault>;
    /// The line with which a payout left.
    fn line_of(&self, payout: &Id<Payout>) -> Result<Option<LineRow>, DbFault>;
    /// The newest first, each with what of it was from elsewhere.
    fn payouts(
        &self,
        merchant: &Id<Merchant>,
        most: u32,
    ) -> Result<Vec<(PayoutRow, Cents)>, DbFault>;
    /// Those that a person has to look at, the newest first.
    fn odd_lines(
        &self,
        merchant: &Id<Merchant>,
        since: Timestamp,
        most: u32,
    ) -> Result<Vec<OddLine>, DbFault>;
}
