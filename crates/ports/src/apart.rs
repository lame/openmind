//! The copy that reports are read from, apart from the database that bookings are made in
//! (`docs/design/32-slow-work.md`). It is told what changed, and answers questions. It can change
//! nothing but itself, and reaches nobody.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::backup::{Change, Stock};
use openmind_core::books::Check;
use openmind_core::id::{Id, Merchant};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;
use crate::repos::report_sales::ReportSalesRepo;
use crate::repos::reports::ReportRepo;
use crate::service::ServiceFault;

/// The last line of a change in the ledger. Its mark tells it from any other with its number, also
/// after the database went back in time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub number: i64,
    pub mark: String,
}

/// Where filling the copy has come to: the rows of this table after this key are next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filling {
    pub table: String,
    pub after: Option<String>,
}

/// What the copy has. It holds all until a place, apart from the rows that it is still filled with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stands {
    pub place: Place,
    /// When that change was made.
    pub at: Timestamp,
    /// `None`: it is full.
    pub filling: Option<Filling>,
}

/// Some rows to fill the copy with, as they are after the changes that come with them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rows {
    pub of: Filling,
    /// Each a JSON array, on a line of its own.
    pub rows: String,
    /// What did not fit in there of a long text.
    pub rests: Vec<Change>,
    pub next: Option<Filling>,
}

/// Whole changes, one after the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    pub from: Place,
    /// Each with the name of its table.
    pub changes: Vec<(String, Change)>,
    pub until: Place,
    pub at: Timestamp,
    pub rows: Option<Rows>,
}

/// What comes next for a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// It has everything.
    Nothing,
    Batch(Box<Batch>),
    /// What happened cannot be told in lines, so the copy has to be filled anew.
    BeginAnew,
}

/// Some rows that are compared at one place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub table: String,
    pub after: Option<String>,
    pub at_most: u32,
}

/// The live database, as the source of a copy.
pub trait Original {
    /// From now on what changes is kept for the copy.
    fn begin(&self) -> Result<Place, DbFault>;
    /// Whether a copy at this place can be told what comes after it.
    fn goes_on_from(&self, place: &Place) -> Result<bool, DbFault>;
    /// The next whole changes, and once there are no more, the next rows to fill it with.
    fn next(&self, stands: &Stands) -> Result<Next, DbFault>;
    /// The copy has all until there, so it is kept no longer.
    fn has_read(&self, place: &Place) -> Result<(), DbFault>;
    /// How many changed rows wait for the copy. `None`: nothing is kept for it.
    fn waiting(&self) -> Result<Option<i64>, DbFault>;
    /// Nothing is kept for the copy any more. What was kept goes with `tidy`.
    fn leave(&self) -> Result<(), DbFault>;
    /// Throws away some of what nobody waits for. Whether there is more.
    fn tidy(&self) -> Result<bool, DbFault>;
    /// What some rows of the copy should hold, and the names of all its tables in order.
    fn count(&self, range: &Range) -> Result<Stock, DbFault>;
    fn tables(&self) -> Vec<&'static str>;
}

/// A question that was allowed, as text, with what it may be about.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Question(pub String);

/// What the copy said to a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Told {
    Answer(String),
    /// It is not at the place that it was asked about, or is not full yet.
    NotNow,
}

/// The way to the copy. Whoever gets a fault knows nothing of what became of it.
#[async_trait(?Send)]
pub trait ReportsCopy {
    /// `None`: it is empty.
    async fn stands(&self) -> Result<Option<Stands>, ServiceFault>;
    /// Throws away all it has, and begins at this place.
    async fn begin(&self, place: &Place, at: Timestamp) -> Result<Stands, ServiceFault>;
    /// Takes a batch if it goes on from where the copy is. Either way it says where that is now.
    async fn take(&self, batch: &Batch) -> Result<Option<Stands>, ServiceFault>;
    /// Asked about the copy as it is at this place.
    async fn ask(&self, place: &Place, question: &Question) -> Result<Told, ServiceFault>;
    /// `None` if it is not at this place.
    async fn count(&self, place: &Place, range: &Range) -> Result<Option<Stock>, ServiceFault>;
}

/// What the copy counted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub answer: String,
    /// What changed later is not in it.
    pub until: Timestamp,
}

/// Whoever brings the copy up to date and asks it.
#[async_trait(?Send)]
pub trait AsksCopy {
    /// `None`: it cannot be asked now.
    async fn ask(&self, question: &Question) -> Option<Said>;
}

/// What a report may read. Nothing here can change anything, or reach what is not about numbers.
pub trait Numbers {
    fn reports(&self) -> &dyn ReportRepo;
    fn report_sales(&self) -> &dyn ReportSalesRepo;
    /// Of a service, a product or a person.
    fn name_of(&self, id: &str) -> Result<Option<String>, DbFault>;
    /// Each part of the books next to what it should be. It reads all of them.
    fn compare_books(&self, merchant: &Id<Merchant>) -> Result<Vec<Check>, DbFault>;
}

/// What to do with the numbers, as they are at one moment.
pub type Count<'a> = &'a mut dyn FnMut(&dyn Numbers) -> Result<(), DbFault>;
