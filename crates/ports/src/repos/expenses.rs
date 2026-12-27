//! What people wrote down as spent.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::expense::{ExpenseKind, PaidFrom};
use openmind_core::id::{Expense, Id, Merchant, Person, Studio};
use openmind_core::money::Cents;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpenseRow {
    pub id: Id<Expense>,
    pub merchant: Id<Merchant>,
    pub studio: Option<Id<Studio>>,
    /// When it was paid.
    pub day: Date,
    pub kind: ExpenseKind,
    pub payee: String,
    pub amount: Cents,
    pub from: PaidFrom,
    pub note: Option<String>,
    pub is_removed: bool,
}

/// How an expense counts in the books: once as it was written down, and once more when it was taken
/// back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpentRow {
    pub expense: ExpenseRow,
    pub counts_on: Date,
    /// Below zero when it was taken back.
    pub amount: Cents,
}

pub trait ExpenseRepo {
    fn add(&self, row: &ExpenseRow, by: &Id<Person>, at: Timestamp) -> Result<(), DbFault>;
    /// `None`: it is not there, or was removed before.
    fn remove(
        &self,
        id: &Id<Expense>,
        by: &Id<Person>,
        at: Timestamp,
    ) -> Result<Option<ExpenseRow>, DbFault>;
    /// What counts on these days, the newest first. One that was also taken back on these days is
    /// left out.
    fn spent(
        &self,
        merchant: &Id<Merchant>,
        days: (Date, Date),
        most: u32,
    ) -> Result<Vec<SpentRow>, DbFault>;
    /// What these days add up to.
    fn sums(
        &self,
        merchant: &Id<Merchant>,
        days: (Date, Date),
    ) -> Result<Vec<(ExpenseKind, Cents)>, DbFault>;
}
