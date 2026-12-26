//! Memberships, their periods and their freezes.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{
    Id, Membership, Merchant, Order, OrderLine, Pass, Person, Product, Studio,
};
use openmind_core::level::HeldLevel;
use openmind_core::membership::{Agreement, Days, MembershipState};
use openmind_core::money::Cents;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU8;

use super::Saved;
use crate::database::DbFault;

/// Why billing stands still, although the membership goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillingHold {
    NoPaymentMethod,
    /// A person has to look at it first.
    Staff,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MembershipRow {
    pub id: Id<Membership>,
    pub person: Id<Person>,
    pub payer: Id<Person>,
    pub product: Id<Product>,
    pub merchant: Id<Merchant>,
    /// Where they joined.
    pub studio: Id<Studio>,
    pub state: MembershipState,
    pub agreement: Agreement,
    pub anchor: NonZeroU8,
    pub started_on: Date,
    /// The first day that no period covers yet.
    pub next_bill_on: Date,
    pub committed_until: Option<Date>,
    pub not_before: Option<Date>,
    /// The first day without it.
    pub end_on: Option<Date>,
    pub hold: Option<BillingHold>,
    pub created_at: Timestamp,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodState {
    /// It is owed.
    Due,
    Paid,
    /// It is owed, and a saved card is charged at `next_try_at`, or just now if there is none.
    Retrying,
    /// Nobody has to pay for it.
    Waived,
    /// Nobody paid for it in time.
    Uncollected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bill {
    pub order: Id<Order>,
    pub line: Id<OrderLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeriodRow {
    pub membership: Id<Membership>,
    pub days: Days,
    /// 1 for the first. Days made up after a freeze are 0.
    pub number: u32,
    /// Without tax.
    pub amount: Cents,
    /// How much of it is in the books as income.
    pub earned: Cents,
    /// The days before this one are.
    pub earned_until: Option<Date>,
    /// What it was sold or billed with.
    pub bill: Option<Bill>,
    pub state: PeriodState,
    /// How often a saved card was charged for it.
    pub tries: u32,
    /// When a card is charged again, or otherwise when waiting for the money ends. `None` also while
    /// a try is under way.
    pub next_try_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreezeState {
    Planned,
    Running,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreezeRow {
    pub days: Days,
    pub state: FreezeState,
}

/// A pass and the number of its period.
pub type PeriodPass = (Id<Pass>, u32);

pub trait MembershipRepo {
    fn add(&self, membership: &MembershipRow) -> Result<(), DbFault>;
    fn get(&self, membership: &Id<Membership>) -> Result<Option<MembershipRow>, DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it.
    fn change(&self, membership: &MembershipRow) -> Result<Saved, DbFault>;
    /// Those they have or pay for, the newest first, with the ones that ended.
    fn of(&self, person: &Id<Person>) -> Result<Vec<MembershipRow>, DbFault>;
    /// Whether this person has one of this product that did not end.
    fn has(&self, person: &Id<Person>, product: &Id<Product>) -> Result<bool, DbFault>;
    /// The levels that come with what this person has.
    fn levels_of(&self, person: &Id<Person>) -> Result<Vec<HeldLevel>, DbFault>;
    /// Those of a merchant with something to do today: a period to bill, a last day that is over,
    /// or a freeze that begins or ends. One can be there more than once.
    fn due(
        &self,
        merchant: &Id<Merchant>,
        today: Date,
        most: u32,
    ) -> Result<Vec<Id<Membership>>, DbFault>;

    fn add_period(&self, period: &PeriodRow) -> Result<(), DbFault>;
    /// Everything but its days and its number.
    fn change_period(&self, period: &PeriodRow) -> Result<(), DbFault>;
    fn period_of(&self, line: &Id<OrderLine>) -> Result<Option<PeriodRow>, DbFault>;
    /// The newest first.
    fn periods(&self, membership: &Id<Membership>) -> Result<Vec<PeriodRow>, DbFault>;
    /// Those of a merchant with a period that is tried again now, or that nobody paid in time. While
    /// a person has to look at one, it is not tried.
    fn unpaid(
        &self,
        merchant: &Id<Merchant>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<Id<Membership>>, DbFault>;
    /// Those of a merchant with days before today that are not in the books.
    fn unearned(
        &self,
        merchant: &Id<Merchant>,
        today: Date,
        most: u32,
    ) -> Result<Vec<PeriodRow>, DbFault>;

    /// Stops the billing of one that cannot be worked on, until a person looks at it. `false`: it
    /// had stopped.
    fn hold(&self, membership: &Id<Membership>) -> Result<bool, DbFault>;
    /// Whether a booking has a place with one of its passes on these days.
    fn has_place(&self, membership: &Id<Membership>, days: Days) -> Result<bool, DbFault>;

    /// Its passes, also those that ended, with the number of the period of each.
    fn passes(&self, membership: &Id<Membership>) -> Result<Vec<PeriodPass>, DbFault>;

    /// The oldest first.
    fn freezes(&self, membership: &Id<Membership>) -> Result<Vec<FreezeRow>, DbFault>;
    /// Adds one, or changes the last day and the state of the one that begins on the same day.
    fn put_freeze(&self, membership: &Id<Membership>, freeze: &FreezeRow) -> Result<(), DbFault>;
    /// As if it was never planned.
    fn drop_freeze(&self, membership: &Id<Membership>, from: Date) -> Result<(), DbFault>;
}

/// What a pass of a membership comes from: one for each period.
pub fn pass_source(membership: &Id<Membership>, number: u32) -> String {
    format!("{membership}/{number}")
}
