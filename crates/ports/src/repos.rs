//! What the commands read and write, as traits, so they never see SQL. `store` has the one
//! implementation; it runs in the Durable Object and, in tests, on rusqlite.

use jiff::Timestamp;
use openmind_contract::instance::Brand;
use openmind_core::access::Actor;
use openmind_core::locale::Locale;

use crate::database::DbFault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Keep,
    Undo,
}

/// What to do inside one transaction.
pub type Work<'a, T> = &'a mut dyn FnMut(&dyn Repos) -> Result<T, DbFault>;

/// One company's data.
pub trait Store {
    /// All or nothing. An `Err` or [`Ending::Undo`] leaves everything as it was. `work` is not
    /// async, so nothing can wait for the network inside. It is called once.
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault>;

    /// For questions. Whatever `work` writes is undone.
    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault>;
}

/// Every repository, for one transaction.
pub trait Repos {
    fn company(&self) -> &dyn CompanyRepo;
    fn events(&self) -> &dyn EventRepo;
    fn receipts(&self) -> &dyn ReceiptRepo;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Yes,
    SomeoneElseChangedIt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Company {
    pub name: String,
    pub default_locale: Locale,
    pub brand: Brand,
    pub version: u32,
}

pub trait CompanyRepo {
    /// `None` until the set-up is finished.
    fn get(&self) -> Result<Option<Company>, DbFault>;
    /// The languages of its studios, each one once.
    fn studio_locales(&self) -> Result<Vec<Locale>, DbFault>;
    /// Writes only if the version is still `company.version`, and adds one to it.
    fn change(&self, company: &Company) -> Result<Saved, DbFault>;
}

/// What happened, with ids and codes only. Never a name or an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomainEvent {
    CompanyChanged { version: u32 },
}

pub trait EventRepo {
    fn add(&self, event: DomainEvent, by: &Actor, at: Timestamp) -> Result<(), DbFault>;
}

/// The proof that a command ran, and its answer, for when the same request comes again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub command: String,
    pub request_hash: String,
    pub answer_json: String,
}

/// Whose key it is: two people may send the same one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiptKey {
    pub actor: String,
    pub idempotency_key: String,
}

pub trait ReceiptRepo {
    fn find(&self, key: &ReceiptKey) -> Result<Option<Receipt>, DbFault>;
    fn keep(&self, key: &ReceiptKey, receipt: &Receipt, at: Timestamp) -> Result<(), DbFault>;
}
