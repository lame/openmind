//! The books: one function for each thing that happens to money. Each gives an entry whose debits
//! and credits are equal, and nothing else can make one.
//!
//! A sale and its payments are separate entries that meet in `receivable`. So a sale paid with two
//! means, or weeks later, needs no rule of its own.

use std::collections::BTreeMap;
use std::fmt;

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::expense::{ExpenseKind, PaidFrom};
use crate::id::{Id, Merchant};
use crate::money::{AmountError, Cents};
use crate::pay::PaidHow;

macro_rules! accounts {
    ($($(#[$about:meta])* $name:ident = $word:literal),+ $(,)?) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Account {
            $($(#[$about])* $name,)+
            /// What this merchant is owed by another one of the franchise. Below zero, it owes.
            DueBetweenStudios(Id<Merchant>),
        }

        const DUE: &str = "due_between_studios";

        impl Account {
            /// Its name in the database.
            pub fn word(&self) -> &'static str {
                match self {
                    $(Self::$name => $word,)+
                    Self::DueBetweenStudios(_) => DUE,
                }
            }

            /// The account of a stored line. `None` when the word and the other merchant do not
            /// go together.
            pub fn read(word: &str, other: Option<Id<Merchant>>) -> Option<Self> {
                match (word, other) {
                    (DUE, Some(other)) => Some(Self::DueBetweenStudios(other)),
                    $(($word, None) => Some(Self::$name),)+
                    _ => None,
                }
            }

            /// Who owes or is owed, between two merchants of a franchise.
            pub fn other_merchant(&self) -> Option<&Id<Merchant>> {
                if let Self::DueBetweenStudios(other) = self {
                    Some(other)
                } else {
                    None
                }
            }

            /// Every name there is.
            pub const WORDS: &[&str] = &[$($word,)+ DUE];
        }
    };
}

accounts! {
    CashOnHand = "cash_on_hand",
    /// What the payment provider holds for the merchant.
    ProviderClearing = "provider_clearing",
    Bank = "bank",
    /// Sold and not paid yet. Below zero while an order is paid in part.
    Receivable = "receivable",
    /// Paid and not given yet: visits, days of a membership, sessions to come.
    DeferredRevenue = "deferred_revenue",
    GiftCardLiability = "gift_card_liability",
    ClientCredit = "client_credit",
    TaxPayable = "tax_payable",
    TipsPayable = "tips_payable",
    InstructorPayable = "instructor_payable",
    RevenueClasses = "revenue_classes",
    RevenueCourses = "revenue_courses",
    RevenueMemberships = "revenue_memberships",
    RevenueRetail = "revenue_retail",
    RevenueRental = "revenue_rental",
    RevenueVideo = "revenue_video",
    RevenueFees = "revenue_fees",
    /// Paid for and never used.
    BreakageIncome = "breakage_income",
    ProcessingFees = "processing_fees",
    PlatformFees = "platform_fees",
    InstructorCost = "instructor_cost",
    OtherExpense = "other_expense",
    DisputeLoss = "dispute_loss",
    OpeningEquity = "opening_equity",
}

/// Where an account stands in a statement.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Income,
    Cost,
    /// What the studio has, or is owed.
    Has,
    /// What it owes, to clients, instructors or the state.
    Owes,
    /// What it started with.
    Start,
}

impl Account {
    pub fn group(&self) -> Group {
        match self {
            Self::RevenueClasses
            | Self::RevenueCourses
            | Self::RevenueMemberships
            | Self::RevenueRetail
            | Self::RevenueRental
            | Self::RevenueVideo
            | Self::RevenueFees
            | Self::BreakageIncome => Group::Income,
            Self::ProcessingFees
            | Self::PlatformFees
            | Self::InstructorCost
            | Self::OtherExpense
            | Self::DisputeLoss => Group::Cost,
            Self::CashOnHand
            | Self::ProviderClearing
            | Self::Bank
            | Self::Receivable
            | Self::DueBetweenStudios(_) => Group::Has,
            Self::DeferredRevenue
            | Self::GiftCardLiability
            | Self::ClientCredit
            | Self::TaxPayable
            | Self::TipsPayable
            | Self::InstructorPayable => Group::Owes,
            Self::OpeningEquity => Group::Start,
        }
    }
}

impl Line {
    /// The amount as people say it: income and debts are above zero, although they are credits.
    pub fn plain(&self) -> Cents {
        match self.account.group() {
            Group::Has | Group::Cost => self.amount,
            Group::Income | Group::Owes | Group::Start => self.amount.negated(),
        }
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Sale,
    Payment,
    Fee,
    Refund,
    Dispute,
    Payout,
    RevenueEarned,
    Breakage,
    GiftIssued,
    CreditChange,
    InstructorPay,
    Expense,
    OpeningBalance,
    Reversal,
    Adjustment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooksError {
    /// Debits and credits differ by this much.
    NotBalanced(Cents),
    Amount(AmountError),
}

impl fmt::Display for BooksError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotBalanced(by) => write!(f, "debits and credits differ by {by}"),
            Self::Amount(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for BooksError {}

impl From<AmountError> for BooksError {
    fn from(error: AmountError) -> Self {
        Self::Amount(error)
    }
}

/// A debit is above zero, a credit below.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub account: Account,
    pub amount: Cents,
}

/// What an entry is about. Each thing has one entry of a kind, so writing it twice is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Order,
    Payment,
    Refund,
    /// A line of the balance at the provider: a fee, a dispute, a payout.
    BalanceLine,
    PassUse,
    /// The same use, in the books of the merchant whose studio the visit was in, when another one
    /// sold the pass.
    HostedUse,
    Pass,
    /// The days of memberships that one run of the job earned at one studio.
    BillingPeriod,
    GiftCard,
    CreditMove,
    CashCount,
    /// What someone who works here is owed, when it was released.
    PayStatement,
    /// The same one, when it was paid.
    PaidStatement,
    /// Rent, supplies and whatever else a person wrote down.
    Expense,
    ImportRun,
    /// An old backup that came back, and what it can't explain of the money since.
    Restore,
    /// The entry that is taken back.
    JournalEntry,
}

fn debit(account: Account, amount: Cents) -> Line {
    Line { account, amount }
}

fn credit(account: Account, amount: Cents) -> Line {
    debit(account, amount.negated())
}

/// Lines that sum to zero. It has at least two, none of them zero, and one for each account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BalancedEntry {
    kind: EntryKind,
    lines: Vec<Line>,
}

/// `None`: no money moved, so there is nothing to write.
pub type Posting = Result<Option<BalancedEntry>, BooksError>;

impl BalancedEntry {
    pub fn new(kind: EntryKind, lines: impl IntoIterator<Item = Line>) -> Posting {
        let mut by_account = BTreeMap::new();
        for line in lines {
            let sum = by_account.entry(line.account).or_insert(Cents::ZERO);
            *sum = sum.plus(line.amount)?;
        }
        let off = Cents::sum(by_account.values().copied())?;
        if !off.is_zero() {
            return Err(BooksError::NotBalanced(off));
        }
        let lines: Vec<_> = by_account
            .into_iter()
            .map(|(account, amount)| Line { account, amount })
            .filter(|line| !line.amount.is_zero())
            .collect();
        Ok((!lines.is_empty()).then_some(Self { kind, lines }))
    }

    pub fn kind(&self) -> EntryKind {
        self.kind
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The entry that takes this one back.
    #[must_use]
    pub fn reversed(&self) -> Self {
        let lines = self.lines.iter().cloned();
        Self {
            kind: EntryKind::Reversal,
            lines: lines
                .map(|line| credit(line.account, line.amount))
                .collect(),
        }
    }
}

/// What the client gets for a line of an order, as far as the books care.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SoldAs {
    /// Visits of a pass, or one session.
    Classes,
    /// The rest of the price of a private session that took place, so it is income at once.
    Session,
    Courses,
    Memberships,
    Rental,
    Video,
    /// Handed over at once.
    Retail,
    /// For a late cancel, a no-show or signing up.
    Fee,
    GiftCard,
}

impl SoldAs {
    /// Where the money is once it is earned. `None`: selling a gift card earns nothing.
    fn revenue(self) -> Option<Account> {
        match self {
            Self::Classes | Self::Session => Some(Account::RevenueClasses),
            Self::Courses => Some(Account::RevenueCourses),
            Self::Memberships => Some(Account::RevenueMemberships),
            Self::Rental => Some(Account::RevenueRental),
            Self::Video => Some(Account::RevenueVideo),
            Self::Retail => Some(Account::RevenueRetail),
            Self::Fee => Some(Account::RevenueFees),
            Self::GiftCard => None,
        }
    }

    fn earned(self) -> Account {
        self.revenue().unwrap_or(Account::GiftCardLiability)
    }

    /// Where the money waits until then.
    fn unearned(self) -> Account {
        match self {
            Self::Classes | Self::Courses | Self::Memberships | Self::Rental | Self::Video => {
                Account::DeferredRevenue
            }
            Self::Session | Self::Retail | Self::Fee | Self::GiftCard => self.earned(),
        }
    }
}

/// How money comes in.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tender {
    Card,
    /// A bank payment through the provider.
    Bank,
    Cash,
    Check,
    GiftCard,
    Credit,
    /// Paid outside of Openmind, such as by a transfer to the studio.
    External,
}

impl Tender {
    fn account(self) -> Account {
        match self {
            Self::Card | Self::Bank => Account::ProviderClearing,
            Self::Cash => Account::CashOnHand,
            Self::Check | Self::External => Account::Bank,
            Self::GiftCard => Account::GiftCardLiability,
            Self::Credit => Account::ClientCredit,
        }
    }
}

/// An order that is paid, or that is owed from now on. Amounts of goods are without tax.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sale {
    pub goods: Vec<(SoldAs, Cents)>,
    pub tax: Cents,
    pub tips: Cents,
}

pub fn sale(sale: &Sale) -> Posting {
    let goods = sale.goods.iter().map(|(_, amount)| *amount);
    let total = Cents::sum(goods.chain([sale.tax, sale.tips]))?;
    let goods = sale
        .goods
        .iter()
        .map(|(sold, amount)| credit(sold.unearned(), *amount));
    let rest = [
        credit(Account::TaxPayable, sale.tax),
        credit(Account::TipsPayable, sale.tips),
        debit(Account::Receivable, total),
    ];
    BalancedEntry::new(EntryKind::Sale, goods.chain(rest))
}

pub fn payment(tender: Tender, amount: Cents) -> Posting {
    let lines = [
        debit(tender.account(), amount),
        credit(Account::Receivable, amount),
    ];
    BalancedEntry::new(EntryKind::Payment, lines)
}

/// What the provider kept of a payment for itself, and for Openmind Cloud.
pub fn fee(processing: Cents, platform: Cents) -> Posting {
    let lines = [
        debit(Account::ProcessingFees, processing),
        debit(Account::PlatformFees, platform),
        credit(Account::ProviderClearing, processing),
        credit(Account::ProviderClearing, platform),
    ];
    BalancedEntry::new(EntryKind::Fee, lines)
}

/// A visit took place, a day of a membership passed, or a rental ended.
pub fn earned(sold: SoldAs, amount: Cents) -> Posting {
    let lines = [
        debit(sold.unearned(), amount),
        credit(sold.earned(), amount),
    ];
    BalancedEntry::new(EntryKind::RevenueEarned, lines)
}

/// A pass or a gift card ran out with this much left on it.
pub fn breakage(sold: SoldAs, amount: Cents) -> Posting {
    let lines = [
        debit(sold.unearned(), amount),
        credit(Account::BreakageIncome, amount),
    ];
    BalancedEntry::new(EntryKind::Breakage, lines)
}

/// The two entries of a visit at one merchant with a pass another one sold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwayVisit {
    pub seller: Option<BalancedEntry>,
    pub host: Option<BalancedEntry>,
}

pub fn earned_elsewhere(
    seller: &Id<Merchant>,
    host: &Id<Merchant>,
    sold: SoldAs,
    amount: Cents,
) -> Result<AwayVisit, BooksError> {
    let owes_host = credit(Account::DueBetweenStudios(host.clone()), amount);
    let owed_by_seller = debit(Account::DueBetweenStudios(seller.clone()), amount);
    let kind = EntryKind::RevenueEarned;
    Ok(AwayVisit {
        seller: BalancedEntry::new(kind, [debit(sold.unearned(), amount), owes_host])?,
        host: BalancedEntry::new(kind, [owed_by_seller, credit(sold.earned(), amount)])?,
    })
}

/// The parts of a refund for one line of an order. `order::refund_line` works them out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefundParts {
    pub sold: SoldAs,
    pub tax: Cents,
    /// Taken from what the client had still to get.
    pub unearned: Cents,
    /// Taken from what the client had already.
    pub earned: Cents,
}

/// Where the money of a refund comes from: the way it was paid, or the client's credit.
pub fn refund(lines: &[RefundParts], tips: Cents, back_to: Tender) -> Posting {
    let mut wanted = vec![debit(Account::TipsPayable, tips)];
    let mut paid = tips;
    for line in lines {
        paid = Cents::sum([paid, line.tax, line.unearned, line.earned])?;
        wanted.extend([
            debit(Account::TaxPayable, line.tax),
            debit(line.sold.unearned(), line.unearned),
            debit(line.sold.earned(), line.earned),
        ]);
    }
    wanted.push(credit(back_to.account(), paid));
    BalancedEntry::new(EntryKind::Refund, wanted)
}

/// A client's bank took a payment back for now. Below zero, the studio won it. The provider's own fee for it is a [`fee`].
pub fn dispute_opened(amount: Cents) -> Posting {
    let lines = [
        debit(Account::DisputeLoss, amount),
        credit(Account::ProviderClearing, amount),
    ];
    BalancedEntry::new(EntryKind::Dispute, lines)
}

/// The provider paid a client back, and nobody said here what for. So it is a cost, until someone
/// looks at it.
pub fn paid_back_elsewhere(amount: Cents) -> Posting {
    let lines = [
        debit(Account::OtherExpense, amount),
        credit(Account::ProviderClearing, amount),
    ];
    BalancedEntry::new(EntryKind::Refund, lines)
}

/// The provider sent money to the bank. Below zero, it took some.
pub fn payout(amount: Cents) -> Posting {
    let lines = [
        debit(Account::Bank, amount),
        credit(Account::ProviderClearing, amount),
    ];
    BalancedEntry::new(EntryKind::Payout, lines)
}

/// A gift card became the credit of a client.
pub fn gift_card_used(amount: Cents) -> Posting {
    let lines = [
        debit(Account::GiftCardLiability, amount),
        credit(Account::ClientCredit, amount),
    ];
    BalancedEntry::new(EntryKind::CreditChange, lines)
}

/// Credit given to a client for nothing. Below zero, it is taken back.
pub fn credit_given(amount: Cents) -> Posting {
    let lines = [
        debit(Account::OtherExpense, amount),
        credit(Account::ClientCredit, amount),
    ];
    BalancedEntry::new(EntryKind::CreditChange, lines)
}

/// The drawer was counted, and the books follow what is in it. Some of it is taken to the bank.
pub fn cash_counted(expected: Cents, counted: Cents, banked: Cents) -> Posting {
    let more = counted.minus(expected)?;
    let lines = [
        debit(Account::CashOnHand, more),
        credit(Account::OtherExpense, more),
        debit(Account::Bank, banked),
        credit(Account::CashOnHand, banked),
    ];
    BalancedEntry::new(EntryKind::Adjustment, lines)
}

/// What someone who works here is owed from now on. Below zero, it was too much before.
pub fn pay_released(amount: Cents) -> Posting {
    let lines = [
        debit(Account::InstructorCost, amount),
        credit(Account::InstructorPayable, amount),
    ];
    BalancedEntry::new(EntryKind::InstructorPay, lines)
}

/// They got it.
pub fn pay_paid(how: PaidHow, amount: Cents) -> Posting {
    let from = match how {
        PaidHow::Cash => Account::CashOnHand,
        PaidHow::Bank | PaidHow::Check | PaidHow::Payroll => Account::Bank,
    };
    let lines = [
        debit(Account::InstructorPayable, amount),
        credit(from, amount),
    ];
    BalancedEntry::new(EntryKind::InstructorPay, lines)
}

/// A bill was paid. What was kept for others, such as sales tax, is no cost: less is owed.
pub fn spent(on: ExpenseKind, from: PaidFrom, amount: Cents) -> Posting {
    let from = match from {
        PaidFrom::Bank => Account::Bank,
        PaidFrom::Drawer => Account::CashOnHand,
    };
    let lines = [debit(on.account(), amount), credit(from, amount)];
    BalancedEntry::new(EntryKind::Expense, lines)
}

/// What the books start with, when a studio comes from another system.
pub fn opening(balances: impl IntoIterator<Item = Line>) -> Posting {
    let mut lines: Vec<_> = balances.into_iter().collect();
    let sum = Cents::sum(lines.iter().map(|line| line.amount))?;
    lines.push(credit(Account::OpeningEquity, sum));
    BalancedEntry::new(EntryKind::OpeningBalance, lines)
}

/// The day an entry is written on. A closed month takes no more, so what belongs there is dated
/// today.
pub fn entry_day(happened_on: Date, closed_through: Option<Date>, today: Date) -> Date {
    if closed_through.is_some_and(|closed| happened_on <= closed) {
        today
    } else {
        happened_on
    }
}

/// What of the books is counted a second time each night.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckedPart {
    /// Both sides of each entry are equal.
    Entries,
    /// What clients owe, by the bills that are open.
    Receivable,
    /// What clients still have to get, by their passes and memberships.
    DeferredRevenue,
    /// By the gift cards that nobody used.
    GiftCardLiability,
    /// By what each client has to spend.
    ClientCredit,
    /// What those who work here still have to get, by their statements.
    InstructorPayable,
}

/// A part of the books next to what it should be by another count. Debits are above zero, so what
/// is owed to clients is below.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub part: CheckedPart,
    pub books: Cents,
    pub counted: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Mismatch {
    pub part: CheckedPart,
    /// How much more the books say. A debt counts as below zero.
    pub over: Cents,
}

impl CheckedPart {
    /// What it is in the books. `None` for the entries themselves.
    pub fn account(self) -> Option<Account> {
        match self {
            Self::Entries => None,
            Self::Receivable => Some(Account::Receivable),
            Self::DeferredRevenue => Some(Account::DeferredRevenue),
            Self::GiftCardLiability => Some(Account::GiftCardLiability),
            Self::ClientCredit => Some(Account::ClientCredit),
            Self::InstructorPayable => Some(Account::InstructorPayable),
        }
    }
}

/// How much is missing in the books.
fn missing(checks: &[Check], part: CheckedPart) -> Result<Cents, AmountError> {
    let found = checks.iter().find(|check| check.part == part);
    found.map_or(Ok(Cents::ZERO), |check| check.counted.minus(check.books))
}

/// What an old copy says after today's refunds and the like were put into it, next to what it said
/// before. Where the two differ, something came over whose other half the copy does not have, such as
/// credit that was spent on an order from yesterday. The client has nothing more to get for it, so it
/// is income. What was wrong in the copy itself stays wrong, so that a person sees it.
pub fn after_restore(before: &[Check], after: &[Check]) -> Posting {
    let mut lines = Vec::new();
    let mut rest = Cents::ZERO;
    for check in after {
        if let Some(account) = check.part.account() {
            let change = missing(after, check.part)?.minus(missing(before, check.part)?)?;
            rest = rest.minus(change)?;
            lines.push(debit(account, change));
        }
    }
    lines.push(debit(Account::BreakageIncome, rest));
    BalancedEntry::new(EntryKind::Adjustment, lines)
}

/// The checks that failed. A person looks at them. Nothing is ever put right by itself.
pub fn mismatches(checks: &[Check]) -> Result<Vec<Mismatch>, AmountError> {
    let mut found = Vec::new();
    for Check {
        part,
        books,
        counted,
    } in checks
    {
        let over = books.minus(*counted)?;
        if !over.is_zero() {
            found.push(Mismatch { part: *part, over });
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
