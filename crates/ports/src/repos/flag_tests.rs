//! Metrics, tests on a flag, and what their visitors did.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::flag_tests::{
    FlagTestFound, FlagTestPlan, FlagTestState, MetricInfo, WhyEnded,
};
use openmind_core::flag::{Environment, Share};
use openmind_core::id::{FlagTest, Id, Person};
use openmind_core::measure::{Had, Tally};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq)]
pub struct FlagTestRow {
    pub id: Id<FlagTest>,
    pub flag: String,
    pub environment: Environment,
    /// Missing for everyone whom no rule fits.
    pub rule: Option<String>,
    pub plan: FlagTestPlan,
    pub state: FlagTestState,
    /// Whether each person counts once, and not each browser.
    pub by_person: bool,
    pub compared: Vec<Share>,
    pub why_ended: Option<WhyEnded>,
    pub worse_metric: Option<String>,
    pub started_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    /// Kept at the end, because the marks of the visitors go later.
    pub found: Option<FlagTestFound>,
    pub version: u32,
}

/// A visitor in one test, known only by keyed hashes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestUnit {
    pub hash: String,
    /// Of who they are, once they signed in.
    pub person_hash: Option<String>,
    pub variation: String,
    pub seen_at: Timestamp,
}

/// How many visitors with this variation have this number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueCount {
    pub variation: String,
    pub had: Had,
}

/// The largest groups of a test by one thing that is known of its visitors.
#[derive(Clone, Copy, Debug)]
pub struct Largest<'a> {
    pub test: &'a Id<FlagTest>,
    /// The name of the trait.
    pub by: &'a str,
    pub most: u32,
    /// Smaller ones are left out.
    pub least: u32,
}

/// How many of a group saw each variation, or have each number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfGroup<T> {
    /// What they have in common, such as the name of a country.
    pub group: String,
    pub what: T,
}

/// A variation, and how many of the group saw it.
pub type SeenBy = OfGroup<(String, u32)>;

/// Everything that is kept about one visitor of a test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisitorRow {
    pub unit: TestUnit,
    /// By trait.
    pub knows: BTreeMap<String, String>,
    /// By metric.
    pub did: BTreeMap<String, i64>,
}

/// What one visitor did for one metric.
#[derive(Clone, Copy, Debug)]
pub struct Did<'a> {
    pub unit: &'a TestUnit,
    pub metric: &'a str,
    pub tally: Tally,
    /// The one number that they had until now. `None` if nothing was counted of them.
    pub was: Option<i64>,
    /// The one that the tally makes.
    pub value: i64,
}

pub trait FlagTestRepo {
    /// By key.
    fn metrics(&self) -> Result<Vec<MetricInfo>, DbFault>;
    fn add_metric(&self, metric: &MetricInfo) -> Result<(), DbFault>;
    /// Its name, its description and whether it is archived. Writes only if the version is still
    /// that of the row, and adds one to it.
    fn change_metric(&self, metric: &MetricInfo) -> Result<Saved, DbFault>;

    /// The newest first. Of one flag, or of all.
    fn tests(&self, flag: Option<&str>) -> Result<Vec<FlagTestRow>, DbFault>;
    fn test(&self, id: &Id<FlagTest>) -> Result<Option<FlagTestRow>, DbFault>;
    fn running(&self) -> Result<Vec<FlagTestRow>, DbFault>;
    fn add(&self, test: &FlagTestRow, at: Timestamp) -> Result<(), DbFault>;
    /// Everything but the flag and the place. Writes only if the version is still that of the row,
    /// and adds one to it.
    fn change(&self, test: &FlagTestRow) -> Result<Saved, DbFault>;

    fn unit(&self, test: &Id<FlagTest>, hash: &str) -> Result<Option<TestUnit>, DbFault>;
    /// The first one that belongs to this person.
    fn unit_of_person(&self, test: &Id<FlagTest>, hash: &str) -> Result<Option<TestUnit>, DbFault>;
    fn add_unit(&self, test: &Id<FlagTest>, unit: &TestUnit) -> Result<(), DbFault>;
    fn is_person(&self, test: &Id<FlagTest>, unit: &str, person: &str) -> Result<(), DbFault>;
    fn tally(
        &self,
        test: &Id<FlagTest>,
        unit: &str,
        metric: &str,
    ) -> Result<Option<Tally>, DbFault>;
    /// In place of what was there.
    fn set_tally(&self, test: &Id<FlagTest>, did: Did<'_>) -> Result<(), DbFault>;
    /// What this visitor did in as long a time before, for a metric they did nothing for yet.
    fn set_before(
        &self,
        test: &Id<FlagTest>,
        unit: &TestUnit,
        metric: &str,
        before: i64,
    ) -> Result<(), DbFault>;
    /// `None` if nothing was kept.
    fn before(&self, test: &Id<FlagTest>, unit: &str, metric: &str)
    -> Result<Option<i64>, DbFault>;
    /// How many orders this person decided on and paid for from one time until before the other, and
    /// what they paid without tax and tip.
    fn paid_between(
        &self,
        person: &Id<Person>,
        from: Timestamp,
        until: Timestamp,
    ) -> Result<Tally, DbFault>;
    /// How often they booked something themselves that is no course.
    fn booked_between(
        &self,
        person: &Id<Person>,
        from: Timestamp,
        until: Timestamp,
    ) -> Result<u32, DbFault>;
    /// Keeps the first that was said.
    fn note_trait(
        &self,
        test: &Id<FlagTest>,
        unit: &str,
        known: (&str, &str),
    ) -> Result<(), DbFault>;
    /// `false` if this event was there before.
    fn note_event(&self, test: &Id<FlagTest>, hash: &str) -> Result<bool, DbFault>;
    /// How many saw each variation.
    fn seen(&self, test: &Id<FlagTest>) -> Result<Vec<(String, u32)>, DbFault>;
    fn values(&self, test: &Id<FlagTest>, metric: &str) -> Result<Vec<ValueCount>, DbFault>;
    /// By what they have in common.
    fn seen_by(&self, which: &Largest<'_>) -> Result<Vec<SeenBy>, DbFault>;
    fn values_by(
        &self,
        which: &Largest<'_>,
        metric: &str,
    ) -> Result<Vec<OfGroup<ValueCount>>, DbFault>;
    /// The visitors by their hashes, after this one.
    fn visitors(
        &self,
        test: &Id<FlagTest>,
        after: &str,
        most: u32,
    ) -> Result<Vec<VisitorRow>, DbFault>;
    /// Deletes the marks of the visitors of all tests that ended before this.
    fn forget_units(&self, ended_before: Timestamp) -> Result<(), DbFault>;
}
