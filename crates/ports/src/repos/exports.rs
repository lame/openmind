//! What a studio takes with it when it leaves.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Export, Id, Merchant, Person};
use openmind_core::import::ImportPart;
use openmind_core::import::record::Record;
use serde_json::Value;

use crate::database::DbFault;

/// Some rows of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct WholeRows {
    /// Each has the values of its columns.
    pub rows: Vec<Vec<Value>>,
    /// Where the last one is.
    pub last: String,
}

/// Someone took everything along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportNote {
    pub id: Id<Export>,
    pub by: Id<Person>,
    pub at: Timestamp,
}

/// Where the rows about something are. What happened here and what happened before a move are kept
/// apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Era {
    Here,
    Before,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportedRow {
    /// The next rows come after it.
    pub key: String,
    pub record: Record,
    /// When it was bought. Which day that was depends on the time zone.
    pub at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowsWanted<'a> {
    pub part: ImportPart,
    pub era: Era,
    pub merchant: &'a Id<Merchant>,
    pub today: Date,
    /// Empty for the first ones.
    pub after: &'a str,
    pub most: u32,
}

/// The name of a table, and of its columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub name: String,
    pub columns: Vec<String>,
}

pub trait ExportRepo {
    fn note(&self, note: &ExportNote) -> Result<(), DbFault>;
    /// The newest first.
    fn notes(&self, most: u32) -> Result<Vec<ExportNote>, DbFault>;
    /// In the shape that an import reads. A gift card has its sealed code.
    fn rows(&self, wanted: &RowsWanted<'_>) -> Result<Vec<ExportedRow>, DbFault>;
    fn shapes(&self) -> Result<Vec<Shape>, DbFault>;
    /// The next rows of one table. `None` when there are no more.
    fn page(
        &self,
        table: &str,
        after: Option<&str>,
        most: u16,
    ) -> Result<Option<WholeRows>, DbFault>;
}
