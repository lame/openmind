//! What a marketing plan brought in.

use openmind_core::id::{Id, MarketingPlan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The tags of the address a person came in with, told after they signed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteArrival {
    /// `utm_campaign`: the tag of a plan. Any other is left out.
    pub campaign: String,
    /// `utm_source`, such as `instagram`. It counts as `other` when no link of the plan has it.
    pub source: String,
    /// `utm_medium`, such as `social`.
    pub medium: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPlanResult {
    pub plan_id: Id<MarketingPlan>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ResultCounts {
    /// How often its short links were opened, by people and by programs that look ahead.
    pub visits: u32,
    /// New accounts of people who came from it.
    pub sign_ups: u32,
    /// Places that clients booked themselves within 30 days after they came from it, and have not
    /// cancelled.
    pub bookings: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SourceResult {
    pub source: String,
    pub medium: String,
    pub counts: ResultCounts,
}

/// It says what happened after people saw the plan, not because of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlanResult {
    pub all: ResultCounts,
    /// The same, for each place where its links stand.
    pub by_source: Vec<SourceResult>,
}
