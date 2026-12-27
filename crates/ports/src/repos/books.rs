//! The journal: entries that are added and never changed.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{BalancedEntry, Check, EntryKind, Line, Mismatch, SourceKind};
use openmind_core::id::{CashCount, Id, JournalEntry, Merchant, Person, Studio};
use openmind_core::merchant::MerchantState;
use openmind_core::money::{Cents, Currency};
use openmind_core::order::TaxMode;
use openmind_core::zone::Zone;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerchantRow {
    pub id: Id<Merchant>,
    pub name: String,
    pub currency: Currency,
    pub zone: Zone,
    pub tax_mode: TaxMode,
    pub state: MerchantState,
    /// Since when it runs on Openmind.
    pub live_from: Option<Timestamp>,
}

/// What an entry is about, such as one order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub kind: SourceKind,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRow {
    pub id: Id<JournalEntry>,
    pub merchant: Id<Merchant>,
    pub studio: Option<Id<Studio>>,
    pub on_day: Date,
    pub source: Source,
    /// 1, or more when it was written again after a correction.
    pub revision: u32,
    /// The entry it takes back.
    pub reverses: Option<Id<JournalEntry>>,
    pub entry: BalancedEntry,
}

/// The last entry about something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastEntry {
    pub row: EntryRow,
    pub standing: Standing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Counts,
    TakenBack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CashCountRow {
    pub id: Id<CashCount>,
    pub merchant: Id<Merchant>,
    pub studio: Id<Studio>,
    pub by: Id<Person>,
    /// What the books said.
    pub expected: Cents,
    pub counted: Cents,
    /// Taken out for the bank after that.
    pub banked: Cents,
    pub note: Option<String>,
    pub at: Timestamp,
}

/// An entry as the accountant sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalRow {
    pub id: Id<JournalEntry>,
    pub on_day: Date,
    pub kind: EntryKind,
    pub source: Source,
    pub studio: Option<String>,
    /// Who was paid, when it is an expense or takes one back.
    pub payee: Option<String>,
    pub lines: Vec<Line>,
}

/// Which entries. Both days are included.
#[derive(Clone, Copy, Debug)]
pub struct JournalAsked<'a> {
    pub merchant: &'a Id<Merchant>,
    pub from: Date,
    pub until: Date,
    pub after: Option<&'a Id<JournalEntry>>,
    pub most: u32,
}

/// What the last check of the books found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub at: Timestamp,
    /// Empty: all is well.
    pub off: Vec<Mismatch>,
}

pub trait BookRepo {
    /// Each part of the books next to what it should be, counted from orders, passes, periods,
    /// gift cards and credit. It reads all of them.
    fn compare(&self, merchant: &Id<Merchant>) -> Result<Vec<Check>, DbFault>;
    /// Forgets the check before.
    fn keep_check(&self, merchant: &Id<Merchant>, checked: &Checked) -> Result<(), DbFault>;
    /// `None`: there was none yet.
    fn last_check(&self, merchant: &Id<Merchant>) -> Result<Option<Checked>, DbFault>;
    /// What should be in the drawer of a studio.
    fn cash_in(&self, studio: &Id<Studio>) -> Result<Cents, DbFault>;
    fn add_cash_count(&self, row: &CashCountRow) -> Result<(), DbFault>;
    /// The newest first, each with the name of who counted.
    fn cash_counts(
        &self,
        studio: &Id<Studio>,
        most: u32,
    ) -> Result<Vec<(CashCountRow, String)>, DbFault>;
    /// The oldest first.
    fn merchants(&self) -> Result<Vec<MerchantRow>, DbFault>;
    /// From now on it runs on Openmind.
    fn go_live(&self, merchant: &Id<Merchant>, now: Timestamp) -> Result<(), DbFault>;
    /// Between the first set-up and the start, while another system still runs the studio.
    fn set_state(&self, merchant: &Id<Merchant>, state: MerchantState) -> Result<(), DbFault>;
    /// The last day of the last closed month.
    fn closed_through(&self, merchant: &Id<Merchant>) -> Result<Option<Date>, DbFault>;
    fn close(
        &self,
        merchant: &Id<Merchant>,
        through: Date,
        by: &Id<Person>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Fails if there is one about the same already.
    fn write(&self, row: &EntryRow, at: Timestamp) -> Result<(), DbFault>;
    /// The oldest first.
    fn journal(&self, asked: JournalAsked<'_>) -> Result<Vec<JournalRow>, DbFault>;
    fn last(&self, kind: EntryKind, source: &Source) -> Result<Option<LastEntry>, DbFault>;
    /// Whether anything was written down for these days, also if it adds up to nothing.
    fn has_entries(
        &self,
        merchant: &Id<Merchant>,
        from: Date,
        until: Date,
    ) -> Result<bool, DbFault>;
    /// The sum of each account over some days, both included. `None`: from the start.
    fn totals(
        &self,
        merchant: &Id<Merchant>,
        from: Option<Date>,
        until: Date,
    ) -> Result<Vec<Line>, DbFault>;
}
