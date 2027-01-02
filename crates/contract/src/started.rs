//! Long forms that someone began and has not finished.

use jiff::Timestamp;
use openmind_core::started::{Answers, Procedure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Within};

/// Keeps what was typed so far. It is no record of the studio yet, and only who typed it sees it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeepStarted {
    pub procedure: Procedure,
    /// What the form is about, where there can be one for each, such as the id of a studio. Else empty.
    pub about: Line<0, 80>,
    /// The step to go on with, counted from 1.
    pub step: Within<u32, 1, 20>,
    /// What stands in the fields, by their names. Never a password or a key.
    pub answers: Answers,
    /// The version that was read, or 0 for a new one.
    pub version: u32,
}

/// What people type into a form never prints.
impl std::fmt::Debug for KeepStarted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("KeepStarted").field(&self.procedure).finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StartedKept {
    /// What the next change needs.
    pub version: u32,
}

/// Forgets a form that was finished, or that nobody wants any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DropStarted {
    pub procedure: Procedure,
    pub about: Line<0, 80>,
    /// The version that was read. One that went on since stays.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StartedForms {
    /// The one that was worked on last comes first.
    pub items: Vec<StartedForm>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StartedForm {
    pub procedure: Procedure,
    pub about: String,
    pub step: u32,
    pub answers: Answers,
    pub version: u32,
    /// When it was kept last.
    #[schemars(with = "String")]
    pub kept_at: Timestamp,
}

impl std::fmt::Debug for StartedForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("StartedForm").field(&self.procedure).finish()
    }
}
