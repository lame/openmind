//! Changes to flags that wait, and addresses that turn one on or off.

use jiff::Timestamp;
use openmind_contract::flags::{FlagPlanInfo, FlagPlanState, FlagTriggerInfo};
use openmind_core::flag::{Environment, FlagStep, Variation};
use openmind_core::id::{FlagPlan, FlagTrigger, Id, Person};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq)]
pub struct PlanRow {
    pub id: Id<FlagPlan>,
    pub flag: String,
    pub environment: Environment,
    pub steps: Vec<FlagStep>,
    /// As they were when it was planned.
    pub variations: Vec<Variation>,
    pub note: String,
    /// `None`: as soon as it is approved.
    pub due_at: Option<Timestamp>,
    pub state: FlagPlanState,
    pub made_by: Id<Person>,
    pub made_at: Timestamp,
    pub decided_by: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerRow {
    pub id: Id<FlagTrigger>,
    pub flag: String,
    pub environment: Environment,
    pub turns_on: bool,
}

pub trait FlagPlanRepo {
    fn add(&self, plan: &PlanRow) -> Result<(), DbFault>;
    fn plan(&self, id: &Id<FlagPlan>) -> Result<Option<PlanRow>, DbFault>;
    /// Those that are asked for or planned.
    fn waiting(&self) -> Result<u32, DbFault>;
    /// Those that wait, and this many others. The newest first.
    fn plans(&self, flag: Option<&str>, others: u32) -> Result<Vec<FlagPlanInfo>, DbFault>;
    /// Those planned for now or before, the oldest first.
    fn due(&self, now: Timestamp) -> Result<Vec<PlanRow>, DbFault>;
    fn next_due(&self) -> Result<Option<Timestamp>, DbFault>;
    /// Someone approved it for later.
    fn approve(&self, id: &Id<FlagPlan>, by: &Id<Person>) -> Result<(), DbFault>;
    /// Without a person, whoever decided before stays.
    fn end(
        &self,
        id: &Id<FlagPlan>,
        state: FlagPlanState,
        by: Option<&Id<Person>>,
        at: Timestamp,
    ) -> Result<(), DbFault>;

    fn add_trigger(
        &self,
        trigger: &TriggerRow,
        token_hash: &str,
        by: &Id<Person>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// One that was not ended.
    fn trigger(&self, token_hash: &str) -> Result<Option<TriggerRow>, DbFault>;
    /// By flag, the oldest first.
    fn triggers(&self) -> Result<Vec<FlagTriggerInfo>, DbFault>;
    fn trigger_used(&self, id: &Id<FlagTrigger>, at: Timestamp) -> Result<(), DbFault>;
    /// The row stays, because the history of the flag names it.
    fn end_trigger(&self, id: &Id<FlagTrigger>, at: Timestamp) -> Result<(), DbFault>;
}
