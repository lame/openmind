//! The journal: entries that are added and never changed.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{BalancedEntry, Check, EntryKind, Line, Mismatch, SourceKind};
use openmind_core::business::{Business, Lines};
use openmind_core::id::{CashCount, Id, JournalEntry, Merchant, Person, Studio};
use openmind_core::import::plan::SignedOff;
use openmind_core::merchant::{KeepsBooks, LiveMerchant, MerchantState};
use openmind_core::money::{Cents, Currency};
use openmind_core::order::TaxMode;
use openmind_core::report::Days;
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
    /// While it changes over one line at a time.
    pub lines: Lines,
}

impl MerchantRow {
    /// How it stands for one line of business. `None`: for what hangs on no line.
    pub fn state_of(&self, line: Option<Business>) -> MerchantState {
        line.map_or(self.state, |line| self.lines.state_of(line, self.state))
    }

    /// Since when this line runs on Openmind.
    pub fn live_from(&self, line: Option<Business>) -> Option<Timestamp> {
        line.map_or(self.live_from, |line| {
            self.lines.live_from(line, self.live_from)
        })
    }

    /// Since when all of its lines run on Openmind. `None`: it is not live, or the old system still
    /// keeps some of what its clients do.
    pub fn all_live_from(&self) -> Option<Timestamp> {
        if self.state != MerchantState::Live || self.lines.follow_any() {
            return None;
        }
        let lines = Business::ALL.into_iter().map(Some).chain([None]);
        lines.filter_map(|line| self.live_from(line)).max()
    }

    /// The proof that something of this line may move money or reach a client.
    pub fn live(&self, line: Option<Business>) -> Option<LiveMerchant> {
        LiveMerchant::check(self.id.clone(), self.zone.clone(), self.state_of(line))
    }

    /// The proof that something of this line is in the books here.
    pub fn keeps_books(&self, line: Option<Business>) -> Option<KeepsBooks> {
        KeepsBooks::check(self.id.clone(), self.zone.clone(), self.state_of(line))
    }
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
    /// From now on it changes over one line at a time, and each still follows the other system.
    fn begin_lines(&self, merchant: &Id<Merchant>) -> Result<(), DbFault>;
    /// From now on this line of one that does so runs on Openmind.
    fn start_line(
        &self,
        merchant: &Id<Merchant>,
        line: Business,
        signed: &SignedOff,
        now: Timestamp,
    ) -> Result<(), DbFault>;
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
    /// The days of the first and the last entry.
    fn first_and_last(&self, merchant: &Id<Merchant>) -> Result<Option<(Date, Date)>, DbFault>;
    /// How many entries each of these days has.
    fn busy_days(
        &self,
        merchant: &Id<Merchant>,
        days: Days,
    ) -> Result<BTreeMap<Date, u32>, DbFault>;
    /// The sum of each account over some days, both included. `None`: from the start.
    fn totals(
        &self,
        merchant: &Id<Merchant>,
        from: Option<Date>,
        until: Date,
    ) -> Result<Vec<Line>, DbFault>;
}
