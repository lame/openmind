//! The one shape of every failure. It holds no sentences: the app writes them in the reader's
//! language.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Problem {
    pub code: ProblemCode,
    /// The HTTP status of this answer.
    pub status: u16,
    /// Facts for the sentence, such as numbers, days and ids.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, Param>,
    /// For a form: which fields are wrong, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldProblem>,
    /// Names this failure in the logs.
    pub reference: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Param {
    Number(i64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldProblem {
    pub field: String,
    pub code: FieldCode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FieldCode {
    Missing,
    TooLong,
    WrongForm,
}

/// New codes may be added. An app that does not know one shows a general sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProblemCode {
    UnreadableRequest,
    TooLarge,
    WrongFields,
    NeedsIdempotencyKey,
    /// The key was used before, for another request.
    KeyUsedBefore,
    NeedsSignIn,
    NeedsStrongSignIn,
    NotAllowed,
    /// An agent asked for something only a person may do.
    NeedsPerson,
    NotFound,
    ChangedMeanwhile,
    /// The code is not the right one. It can be tried again.
    WrongCode,
    /// The code was used, is too old, or was tried too often. Ask for a new one.
    CodeOver,
    TooManyRequests,
    /// The set-up was done before, so it is closed for good.
    AlreadySetUp,
    /// The company has not finished its set-up.
    NotSetUp,
    Unavailable,
}

impl ProblemCode {
    pub fn status(self) -> u16 {
        match self {
            Self::UnreadableRequest | Self::NeedsIdempotencyKey => 400,
            Self::NeedsSignIn => 401,
            Self::NeedsStrongSignIn | Self::NotAllowed | Self::NeedsPerson => 403,
            Self::NotFound => 404,
            Self::TooLarge => 413,
            Self::KeyUsedBefore | Self::ChangedMeanwhile | Self::AlreadySetUp => 409,
            Self::WrongFields | Self::WrongCode | Self::CodeOver => 422,
            Self::TooManyRequests => 429,
            Self::NotSetUp | Self::Unavailable => 503,
        }
    }
}
