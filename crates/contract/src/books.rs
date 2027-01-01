//! The books of a merchant: a statement over some days, and closing a month.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::balance::{LineKind, PayoutState};
use openmind_core::books::{EntryKind, Group, Mismatch, SourceKind};
use openmind_core::expense::ExpenseKind;
use openmind_core::id::{CashCount, Id, JournalEntry, Merchant, Order, Payout, Studio};
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoneyStatement {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    /// Three letters, such as `USD`. Every amount is in it.
    pub currency: String,
    /// What was earned and what it cost, over the days asked for.
    pub earned: Vec<StatementLine>,
    pub income: Cents,
    pub costs: Cents,
    /// Income less costs.
    pub result: Cents,
    /// What the studio has and owes at the end of the last day.
    pub standing: Vec<StatementLine>,
    /// The last day of the last closed month.
    #[schemars(with = "Option<String>")]
    pub closed_through: Option<Date>,
    /// What the last check found. Nothing before the first one.
    pub check: Option<BooksCheck>,
    /// All merchants of the company, whose books can be asked for in the same way.
    pub merchants: Vec<BookOwner>,
}

/// Each night the books are counted a second time, from orders, passes, gift cards and credit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BooksCheck {
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// Where the two counts differ. Empty: all is well. It is a mistake in Openmind, and is never
    /// put right by itself.
    pub off: Vec<Mismatch>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookOwner {
    pub merchant_id: Id<Merchant>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StatementLine {
    /// Such as `revenue_classes` or `deferred_revenue`.
    pub account: String,
    pub group: Group,
    /// Income and debts are above zero.
    pub amount: Cents,
    /// Another merchant of the franchise, when this is owed by it, or to it when below zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_merchant_id: Option<Id<Merchant>>,
}

/// What a month brought and cost, next to the month before and the same month a year before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MonthReport {
    pub merchant_id: Id<Merchant>,
    pub currency: String,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub state: MonthState,
    /// The day it is for this merchant.
    #[schemars(with = "String")]
    pub today: Date,
    /// The studios of this merchant.
    pub studios: Vec<BookStudio>,
    /// Whether the books have anything of the month before.
    pub has_before: bool,
    pub has_year_before: bool,
    pub lines: Vec<MonthReportLine>,
    pub income: Compared,
    pub costs: Compared,
    /// Income less costs.
    pub result: Compared,
    /// The tax that clients paid with what they bought. It is no income.
    pub tax: Compared,
    /// What to look at before a month that is over is closed. None of it is in the way.
    pub to_do: Vec<BeforeClosing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonthState {
    /// The numbers are those so far, next to whole months.
    NotOver,
    Over,
    /// It never changes any more.
    Closed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookStudio {
    pub studio_id: Id<Studio>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MonthReportLine {
    /// Such as `revenue_classes` or `other_expense`.
    pub account: String,
    pub group: Group,
    /// What it was for, when a person wrote it down.
    pub expense: Option<ExpenseKind>,
    pub amounts: Compared,
}

/// Income is above zero, and so are costs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Compared {
    pub amount: Cents,
    pub before: Cents,
    pub year_before: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "what")]
pub enum BeforeClosing {
    /// Pay for days of this month or before was not released, so it is no cost yet.
    PayNotReleased {
        studio_id: Id<Studio>,
        studio: String,
        people: usize,
        /// A day of the last such pay period.
        #[schemars(with = "String")]
        day: Date,
    },
    /// Paid in both months before, and not written down in this one.
    ExpenseMissing { expense: ExpenseKind },
    /// There is cash by the books, and nobody counted it since the month began.
    CashNotCounted {
        studio_id: Id<Studio>,
        studio: String,
    },
    /// Stripe was not read to the end of the month, so fees may be missing.
    StripeNotRead,
    /// The second count of the books did not match.
    BooksOff,
}

/// Every entry of the books over some days, for the accountant. It names no client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Journal {
    pub merchant_id: Id<Merchant>,
    pub currency: String,
    /// The oldest first.
    pub items: Vec<JournalInfo>,
    /// Ask again with this as `after`. Nothing: these were the last.
    pub next: Option<Id<JournalEntry>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct JournalInfo {
    pub entry_id: Id<JournalEntry>,
    #[schemars(with = "String")]
    pub day: Date,
    pub kind: EntryKind,
    /// What it is about, such as an order, and its number.
    pub source: SourceKind,
    pub source_id: String,
    pub studio: Option<String>,
    /// Who was paid, when it is an expense.
    pub payee: Option<String>,
    /// They add up to zero.
    pub lines: Vec<JournalLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct JournalLine {
    pub account: String,
    /// Another merchant of the franchise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_merchant_id: Option<Id<Merchant>>,
    /// Above zero it is a debit, and below zero a credit.
    pub amount: Cents,
}

/// Closes the books up to a day. Nothing can be written there afterwards, and it cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseMonth {
    /// Whose books. It may be left out when the company has only one merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// The last day of a month that is over, such as `2026-11-30`.
    #[schemars(with = "Typed<Date>")]
    pub through: Date,
}

/// What Stripe has for a merchant, and what it sent to the bank. The same account may take money
/// that was not paid here, such as on an old website. The books do not have that.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Payouts {
    pub merchant_id: Id<Merchant>,
    pub currency: String,
    /// Until when the account was read. Nothing when the merchant takes no cards.
    #[schemars(with = "Option<String>")]
    pub read_until: Option<Timestamp>,
    /// It should have been read again since then. The account is disconnected, or something is in the
    /// way.
    pub is_behind: bool,
    /// What was in the account then, and is on the way to the bank next.
    pub waiting: Cents,
    /// The part of it that was not paid here.
    pub waiting_elsewhere: Cents,
    /// The newest first.
    pub items: Vec<PayoutInfo>,
    /// Of the last 90 days, what a person has to look at in Stripe.
    pub to_look_at: Vec<OddMove>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayoutInfo {
    pub payout_id: Id<Payout>,
    /// Below zero, Stripe took it from the bank.
    pub amount: Cents,
    /// The part of it that was not paid here.
    pub elsewhere: Cents,
    #[schemars(with = "String")]
    pub arrives_on: Date,
    pub state: PayoutState,
}

/// Something in the account that the books cannot tell the whole of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OddMove {
    /// Its number at Stripe.
    pub reference: String,
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// A `dispute`, a refund that was made at Stripe itself (`paid_back_there`), or something
    /// `unknown`.
    pub kind: LineKind,
    /// Below zero, it left the account.
    pub amount: Cents,
    pub currency: String,
    /// The sale that it is about.
    pub order_id: Option<Id<Order>>,
}

/// Says what is in the drawer of a studio. The books follow it, and a difference is a cost, or takes
/// one away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CountCash {
    pub studio_id: Id<Studio>,
    /// What should have been in it when it was counted, as `get_cash_drawer` said. If something was
    /// sold since, the count is refused.
    pub expected: Cents,
    /// All the money that was in it.
    pub counted: Cents,
    /// What was then taken out for the bank.
    #[serde(default)]
    pub banked: Cents,
    #[serde(default)]
    pub note: Option<Line<0, 300>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CashDrawer {
    pub currency: String,
    /// What should be in it now.
    pub expected: Cents,
    /// The newest first.
    pub items: Vec<CashCounted>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CashCounted {
    pub cash_count_id: Id<CashCount>,
    #[schemars(with = "String")]
    pub at: Timestamp,
    pub by_name: String,
    /// What should have been in it.
    pub expected: Cents,
    pub counted: Cents,
    pub banked: Cents,
    pub note: Option<String>,
}
