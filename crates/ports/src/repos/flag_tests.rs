//! Metrics, tests on a flag, and what their visitors did.

use jiff::Timestamp;
use openmind_contract::flag_tests::{
    FlagTestFound, FlagTestPlan, FlagTestState, MetricInfo, WhyEnded,
};
use openmind_core::flag::{Environment, Share};
use openmind_core::id::{FlagTest, Id};
use openmind_core::measure::Tally;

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
    pub value: i64,
    pub visitors: u32,
}

/// What one visitor did for one metric.
#[derive(Clone, Copy, Debug)]
pub struct Did<'a> {
    pub unit: &'a TestUnit,
    pub metric: &'a str,
    pub tally: Tally,
    /// The one number that the tally makes.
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
    /// `false` if this event was there before.
    fn note_event(&self, test: &Id<FlagTest>, hash: &str) -> Result<bool, DbFault>;
    /// How many saw each variation.
    fn seen(&self, test: &Id<FlagTest>) -> Result<Vec<(String, u32)>, DbFault>;
    fn values(&self, test: &Id<FlagTest>, metric: &str) -> Result<Vec<ValueCount>, DbFault>;
    /// Deletes the marks of the visitors of all tests that ended before this.
    fn forget_units(&self, ended_before: Timestamp) -> Result<(), DbFault>;
}
