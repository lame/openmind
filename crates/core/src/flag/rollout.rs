//! From one variation to another, step by step. The share follows from the time alone, so no job
//! has to move it, and one that comes late changes nothing.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::By;
use crate::split::Bps;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Gradual {
    #[serde(default)]
    pub by: By,
    pub from: String,
    pub to: String,
    /// Before it, everyone gets `from`.
    #[schemars(with = "String")]
    pub starts_at: Timestamp,
    /// One after the other. After the last one, everyone gets `to`.
    pub steps: Vec<Step>,
    /// It stands still from then on, with the share it had.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub held_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The part that gets `to` during this step, in hundredths of a percent.
    #[serde(rename = "share_bps")]
    #[schemars(with = "u16")]
    pub share: Bps,
    pub minutes: u32,
}

impl Gradual {
    /// The part that gets the new variation at this moment.
    pub fn share_at(&self, now: Timestamp) -> Bps {
        let now = self.reached(now);
        if now < self.starts_at {
            return Bps::default();
        }
        let mut left = now.duration_since(self.starts_at);
        for step in &self.steps {
            let takes = SignedDuration::from_mins(step.minutes.into());
            if left < takes {
                return step.share;
            }
            left = left.saturating_sub(takes);
        }
        Bps::WHOLE
    }

    /// Whether everyone has the new variation.
    pub fn is_over(&self, now: Timestamp) -> bool {
        self.reached(now) >= self.ends_at()
    }

    fn reached(&self, now: Timestamp) -> Timestamp {
        self.held_at.map_or(now, |held| held.min(now))
    }

    fn ends_at(&self) -> Timestamp {
        let minutes = self.steps.iter().map(|step| i64::from(step.minutes));
        let takes = SignedDuration::from_mins(minutes.fold(0, i64::saturating_add));
        self.starts_at.checked_add(takes).unwrap_or(Timestamp::MAX)
    }
}
