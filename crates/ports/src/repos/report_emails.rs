//! Who gets the numbers of the reports by email, and how often.

use jiff::civil::Date;
use openmind_core::id::{Id, Person, Studio};
use openmind_core::report::Every;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportEmailRow {
    pub person: Id<Person>,
    pub every: Every,
    /// `None` for all that they may see.
    pub studio: Option<Id<Studio>>,
    /// The last day that an email was about, or would have been before they asked for it.
    pub sent_until: Date,
}

pub trait ReportEmailRepo {
    fn of(&self, person: &Id<Person>) -> Result<Option<ReportEmailRow>, DbFault>;
    fn all(&self) -> Result<Vec<ReportEmailRow>, DbFault>;
    fn set(&self, row: &ReportEmailRow) -> Result<(), DbFault>;
    fn stop(&self, person: &Id<Person>) -> Result<(), DbFault>;
}
