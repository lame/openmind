//! Who came from which marketing plan.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, MarketingPlan, Person};
use openmind_core::slug::Slug;

use crate::database::DbFault;

/// What the address said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub plan: Id<MarketingPlan>,
    pub source: Slug,
    pub medium: Slug,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRow {
    pub source: Slug,
    pub medium: Slug,
    pub visits: u32,
    pub sign_ups: u32,
    pub bookings: u32,
}

pub trait ArrivalRepo {
    /// Also of a plan that was put away, because its links are still out there.
    fn plan_of_tag(&self, tag: &str) -> Result<Option<Id<MarketingPlan>>, DbFault>;
    /// The newest first.
    fn since(&self, person: &Id<Person>, since: Timestamp) -> Result<Vec<Origin>, DbFault>;
    /// It is someone new when their account was made after `new_since` and they never came before.
    fn add(
        &self,
        person: &Id<Person>,
        origin: &Origin,
        at: Timestamp,
        new_since: Timestamp,
    ) -> Result<(), DbFault>;
    fn forget_before(&self, time: Timestamp) -> Result<(), DbFault>;
    /// By source. A booking counts for the last arrival before it, if that is at most `within` ago.
    fn result(
        &self,
        plan: &Id<MarketingPlan>,
        within: SignedDuration,
    ) -> Result<Vec<SourceRow>, DbFault>;
}
