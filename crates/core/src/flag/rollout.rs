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

    /// Goes on after it was held, as if no time had passed. The share stays what it was.
    #[must_use]
    pub fn gone_on(&self, now: Timestamp) -> Self {
        let stood = self.held_at.map(|held| now.duration_since(held));
        let stood = stood.unwrap_or_default().max(SignedDuration::ZERO);
        Self {
            starts_at: self.starts_at.saturating_add(stood).unwrap_or(now),
            held_at: None,
            ..self.clone()
        }
    }

    /// Whether someone who is compared in this one gets the same from the other: it was only held,
    /// or went on.
    pub fn is_same(&self, other: &Self, now: Timestamp) -> bool {
        let held = |one: &Self| Self {
            held_at: None,
            ..one.clone()
        };
        held(self) == held(other) || self.gone_on(now) == *other
    }

    fn reached(&self, now: Timestamp) -> Timestamp {
        self.held_at.map_or(now, |held| held.min(now))
    }

    /// When everyone gets the new variation, if nobody holds it.
    pub fn ends_at(&self) -> Timestamp {
        let minutes = self.steps.iter().map(|step| i64::from(step.minutes));
        let takes = SignedDuration::from_mins(minutes.fold(0, i64::saturating_add));
        self.starts_at.checked_add(takes).unwrap_or(Timestamp::MAX)
    }
}
