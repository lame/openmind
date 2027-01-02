//! What a new studio sets up before it opens, and what is left.

use openmind_core::first_steps::{Part, Standing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstSteps {
    /// In the order that makes sense. Parts that this studio has no use for are missing.
    pub items: Vec<FirstStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstStep {
    pub part: Part,
    pub standing: Standing,
    /// The part to fill in before this one, as long as it is missing.
    pub waits_for: Option<Part>,
}

/// Leaves a part out, or takes it up again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaveOutFirstStep {
    pub part: Part,
    pub left_out: bool,
}
