//! What a studio is.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How a studio works most of the time. It decides what the first screens show, never what can be
/// done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StudioStyle {
    /// Classes on a timetable.
    Classes,
    /// Private sessions only, with no timetable.
    Private,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StudioState {
    /// Being filled in. Only staff can see it.
    Setup,
    Open,
    /// Only its past is left.
    Closed,
}
