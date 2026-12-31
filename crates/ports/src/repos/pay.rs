//! What people who work here are paid: what was agreed, what they did, and what was released.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::pay::PayPaid;
use openmind_core::id::{Id, PayAgreement, PayExtra, PayStatement, Person, Studio};
use openmind_core::money::Cents;
use openmind_core::pay::{Agreed, Extra, OwedLine, Paid, Taught};

use crate::database::DbFault;

/// Something of one person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Of<T> {
    pub person: Id<Person>,
    pub what: T,
}

/// Whose work, and which days. Both days are included.
#[derive(Clone, Copy, Debug)]
pub struct WorkAsked<'a> {
    pub studio: &'a Id<Studio>,
    /// `None` for everyone.
    pub person: Option<&'a Id<Person>>,
    pub from: Date,
    pub until: Date,
}

/// Who did something, and when.
#[derive(Clone, Copy, Debug)]
pub struct Done<'a> {
    pub by: &'a Id<Person>,
    pub at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatementRow {
    pub id: Id<PayStatement>,
    pub person: Id<Person>,
    pub studio: Id<Studio>,
    pub from: Date,
    pub until: Date,
    pub total: Cents,
    /// Below zero, or nothing.
    pub carried: Cents,
    pub to_pay: Cents,
    pub paid: Option<PayPaid>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoldKey {
    pub studio: Id<Studio>,
    pub person: Id<Person>,
    /// The first day of the pay period.
    pub from: Date,
}

pub trait PayRepo {
    /// Also those that are over.
    fn agreed(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
    ) -> Result<Vec<Of<Agreed>>, DbFault>;
    fn agree(
        &self,
        studio: &Id<Studio>,
        agreed: &Of<Agreed>,
        done: Done<'_>,
    ) -> Result<(), DbFault>;
    fn end_agreed(&self, agreement: &Id<PayAgreement>, until: Date) -> Result<(), DbFault>;

    /// The classes and private sessions that people gave, as they are known at this time.
    fn taught(&self, asked: WorkAsked<'_>, now: Timestamp) -> Result<Vec<Of<Taught>>, DbFault>;
    /// Everyone who gave a class, wrote time down or got an extra since this day.
    fn who_worked(&self, studio: &Id<Studio>, since: Date) -> Result<Vec<Id<Person>>, DbFault>;
    /// Without those that were taken away.
    fn extras(&self, asked: WorkAsked<'_>) -> Result<Vec<Of<Extra>>, DbFault>;
    fn add_extra(
        &self,
        studio: &Id<Studio>,
        extra: &Of<Extra>,
        done: Done<'_>,
    ) -> Result<(), DbFault>;
    /// Unless it was taken away, or never was in this studio.
    fn extra(
        &self,
        studio: &Id<Studio>,
        extra: &Id<PayExtra>,
    ) -> Result<Option<Of<Extra>>, DbFault>;
    /// What it was. `None`: it is not there any more, or never was in this studio.
    fn remove_extra(
        &self,
        studio: &Id<Studio>,
        extra: &Id<PayExtra>,
        done: Done<'_>,
    ) -> Result<Option<Of<Extra>>, DbFault>;

    /// Why the statements of a period wait.
    fn holds(&self, studio: &Id<Studio>, from: Date) -> Result<Vec<Of<String>>, DbFault>;
    fn hold(&self, key: &HoldKey, because: &str, done: Done<'_>) -> Result<(), DbFault>;
    fn let_go(&self, key: &HoldKey) -> Result<(), DbFault>;

    /// Those that end on this day or later, the oldest first.
    fn statements(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
        since: Date,
    ) -> Result<Vec<StatementRow>, DbFault>;
    /// Those of other days that are not paid yet, or that share days with these.
    fn other_statements(
        &self,
        studio: &Id<Studio>,
        days: (Date, Date),
    ) -> Result<Vec<StatementRow>, DbFault>;
    fn statement(&self, statement: &Id<PayStatement>) -> Result<Option<StatementRow>, DbFault>;
    /// In every studio, the newest first.
    fn statements_of(
        &self,
        person: &Id<Person>,
        before: Option<Date>,
        most: u32,
    ) -> Result<Vec<StatementRow>, DbFault>;
    fn lines(&self, statement: &Id<PayStatement>) -> Result<Vec<OwedLine>, DbFault>;
    /// What the statements that end on this day or later paid for each thing.
    fn paid(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
        since: Date,
    ) -> Result<Vec<Of<Paid>>, DbFault>;
    /// What people were paid too much so far, and is still open. Never above zero.
    fn balances(
        &self,
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
    ) -> Result<Vec<Of<Cents>>, DbFault>;
    fn release(
        &self,
        statement: &StatementRow,
        lines: &[OwedLine],
        done: Done<'_>,
    ) -> Result<(), DbFault>;
    /// `None` takes it back.
    fn set_paid(
        &self,
        statement: &Id<PayStatement>,
        paid: Option<&PayPaid>,
        by: &Id<Person>,
    ) -> Result<(), DbFault>;
}
