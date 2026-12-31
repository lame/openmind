//! Everything a website can show before it asks anything, in one answer for when it is built.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_core::id::{Id, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::courses::PublicCourse;
use crate::schedule::PublicSession;
use crate::site_facts::SiteFacts;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSnapshot {
    /// Of the names and texts in `schema_org`, such as `es`. Without it, the company's own. Where
    /// something was not translated, it is in the company's own too.
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Snapshot {
    pub facts: SiteFacts,
    pub schedules: Vec<StudioSchedule>,
    /// Ready data for search engines (schema.org), under the `studio_id`, `session_id` or
    /// `course_run_id` of what it tells of. A page puts in, as `application/ld+json`, only what it
    /// shows.
    pub schema_org: BTreeMap<String, Value>,
}

/// Of one studio. Places left change all the time, so a page asks for them again when it is opened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StudioSchedule {
    pub studio_id: Id<Studio>,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub to: Date,
    pub sessions: Vec<PublicSession>,
    pub courses: Vec<PublicCourse>,
}
