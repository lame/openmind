//! A/B tests and short links.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::experiments::{ExperimentGoal, VersionContent};
use openmind_core::discount::DiscountCode;
use openmind_core::experiment::ExperimentState;
use openmind_core::id::{Discount, Experiment, ExperimentVersion, Id, MarketingPlan};
use openmind_core::slug::Slug;
use openmind_core::split::Bps;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRow {
    pub id: Id<ExperimentVersion>,
    pub name: String,
    pub is_present: bool,
    pub share: Bps,
    pub content: VersionContent,
    pub seen: u32,
    pub goals: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExperimentRow {
    pub id: Id<Experiment>,
    pub name: String,
    pub slot: Slug,
    pub goal: ExperimentGoal,
    pub goal_days: u8,
    pub state: ExperimentState,
    /// Whether the shares move to the better version each day.
    pub moves: bool,
    pub winner: Option<Id<ExperimentVersion>>,
    pub started_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    pub version: u32,
    pub versions: Vec<VersionRow>,
}

/// One visitor in one test, known only by a keyed hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitRow {
    pub version: Id<ExperimentVersion>,
    pub seen_at: Timestamp,
    pub goal_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug)]
pub struct Unit<'a> {
    pub experiment: &'a Id<Experiment>,
    pub hash: &'a str,
}

/// The day, on the company's clock, under which something is counted.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub at: Timestamp,
    pub day: Date,
}

pub trait ExperimentRepo {
    /// The newest first.
    fn list(&self) -> Result<Vec<ExperimentRow>, DbFault>;
    fn get(&self, experiment: &Id<Experiment>) -> Result<Option<ExperimentRow>, DbFault>;
    /// The test that runs or pauses there, or else the one that was decided last.
    fn at_slot(&self, slot: &Slug) -> Result<Option<ExperimentRow>, DbFault>;
    /// Those that run or pause.
    fn going_on(&self, goal: ExperimentGoal) -> Result<Vec<ExperimentRow>, DbFault>;
    fn add(&self, experiment: &ExperimentRow) -> Result<(), DbFault>;
    /// Everything but its versions. Writes only if the version is still that of the row, and adds
    /// one to it.
    fn change(&self, experiment: &ExperimentRow) -> Result<Saved, DbFault>;
    /// Puts these in place of the ones it had. Only before the first start.
    fn set_versions(
        &self,
        experiment: &Id<Experiment>,
        versions: &[VersionRow],
    ) -> Result<(), DbFault>;

    /// While it runs. No change of its own, so nobody who has the test open is told to look again.
    fn set_share(&self, version: &Id<ExperimentVersion>, share: Bps) -> Result<(), DbFault>;

    fn unit(&self, unit: Unit<'_>) -> Result<Option<UnitRow>, DbFault>;
    fn note_seen(
        &self,
        unit: Unit<'_>,
        version: &Id<ExperimentVersion>,
        when: Moment,
    ) -> Result<(), DbFault>;
    fn note_goal(
        &self,
        unit: Unit<'_>,
        version: &Id<ExperimentVersion>,
        when: Moment,
    ) -> Result<(), DbFault>;
    /// The days on which anyone saw it. A pause has none.
    fn days_seen(&self, experiment: &Id<Experiment>) -> Result<u32, DbFault>;
    /// The daily counts stay.
    fn forget_units(&self, experiment: &Id<Experiment>) -> Result<(), DbFault>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRow {
    pub code: String,
    pub target: String,
    pub plan: Option<Id<MarketingPlan>>,
    pub source: Slug,
    pub medium: Slug,
    /// The discount that it brings along, and its code of today.
    pub discount: Option<(Id<Discount>, DiscountCode)>,
    pub clicks: u32,
}

pub trait LinkRepo {
    /// The newest first.
    fn list(&self) -> Result<Vec<LinkRow>, DbFault>;
    fn get(&self, code: &str) -> Result<Option<LinkRow>, DbFault>;
    fn add(&self, link: &LinkRow, at: Timestamp) -> Result<(), DbFault>;
    fn lead_to(&self, code: &str, target: &str) -> Result<(), DbFault>;
    fn count_click(&self, code: &str) -> Result<(), DbFault>;
}
