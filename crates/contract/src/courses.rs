//! Courses and workshops that people join as a whole.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::course::RunState;
use openmind_core::id::{CourseRun, Id, Order, Pass, Person, Service, Session, Studio};
use openmind_core::looks::As;
use openmind_core::schedule::SessionState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::schedule::{Plan, When};
use crate::typed::{Line, Typed, Within};

/// Plans a course with all of its days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateCourseRun {
    pub studio_id: Id<Studio>,
    /// A course or a workshop.
    pub service_id: Id<Service>,
    /// Such as `2027-01-05`, each once, at most 60.
    #[schemars(length(min = 1, max = 60))]
    pub days: Vec<Typed<Date>>,
    /// How each of them is held. A single one can be changed later.
    pub plan: Plan,
    /// How many people can join. Never more than have a place in each session.
    pub places: Within<u32, 1, { u32::MAX }>,
    /// From then on nobody joins any more. Without it, until the first session begins. Whoever
    /// joins later has the sessions that are left.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub join_until: Option<Timestamp>,
    /// Whether a single session can be booked as well.
    #[serde(default)]
    pub single_visits: bool,
    /// Only staff see it until it is opened.
    #[serde(default)]
    pub draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CourseRunCreated {
    /// To be named in the terms of the product that sells it.
    pub course_run_id: Id<CourseRun>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeCourseRun {
    pub studio_id: Id<Studio>,
    pub course_run_id: Id<CourseRun>,
    /// Never fewer than have joined.
    pub places: Within<u32, 1, { u32::MAX }>,
    #[schemars(with = "As<Timestamp>")]
    pub join_until: Timestamp,
    pub single_visits: bool,
    /// The one that was read.
    pub version: u32,
}

/// One more session of a course, for example instead of one that was cancelled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddCourseSession {
    pub studio_id: Id<Studio>,
    pub course_run_id: Id<CourseRun>,
    /// Such as `2027-01-05`.
    pub day: Typed<Date>,
    pub plan: Plan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CourseSessionAdded {
    pub session_id: Id<Session>,
    /// How many of those who joined the course have a place in it.
    pub booked: u32,
    /// Those who have something else at that time, or whose pass is over.
    pub not_booked: Vec<Id<Person>>,
}

/// Shows a draft to everyone, with all of its sessions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenCourseRun {
    pub studio_id: Id<Studio>,
    pub course_run_id: Id<CourseRun>,
}

/// Cancels all that is still to come of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelCourseRun {
    pub studio_id: Id<Studio>,
    pub course_run_id: Id<CourseRun>,
    /// Shown to those who joined.
    #[serde(default)]
    pub reason: Line<0, 300>,
}

/// Takes one person out of a course.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaveCourse {
    pub studio_id: Id<Studio>,
    pub course_run_id: Id<CourseRun>,
    pub person_id: Id<Person>,
}

/// The courses of a studio for its staff, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListCourseRuns {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CourseRuns {
    /// At most 200.
    pub items: Vec<CourseRunInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CourseRunInfo {
    pub course_run_id: Id<CourseRun>,
    pub service_id: Id<Service>,
    pub state: RunState,
    pub places: u32,
    /// How many have joined.
    pub joined: u32,
    #[schemars(with = "String")]
    pub join_until: Timestamp,
    pub single_visits: bool,
    pub sessions: Vec<CourseSession>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CourseSession {
    pub session_id: Id<Session>,
    pub when: When,
    pub state: SessionState,
}

/// Who joined a course.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListCoursePeople {
    pub studio_id: Id<Studio>,
    pub course_run_id: Id<CourseRun>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CoursePeople {
    /// By family name. Also those who left, or whose course was cancelled.
    pub items: Vec<CoursePerson>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CoursePerson {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// They left, or the course was cancelled.
    pub left: bool,
    /// What they joined with, for a refund.
    pub order_id: Option<Id<Order>>,
    pub pass_id: Option<Id<Pass>>,
}

/// The courses of a studio that are still to come or go on, as everyone sees them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListCourses {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Courses {
    /// The studio's clock, which `day` and `time` are of.
    pub time_zone: String,
    pub items: Vec<PublicCourse>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicCourse {
    pub course_run_id: Id<CourseRun>,
    pub service_id: Id<Service>,
    /// How many can still join. Zero once it is too late.
    pub places_left: u32,
    #[schemars(with = "String")]
    pub join_until: Timestamp,
    /// Whether a single session can be booked as well.
    pub single_visits: bool,
    pub sessions: Vec<PublicCourseSession>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicCourseSession {
    pub session_id: Id<Session>,
    pub when: When,
    pub cancelled: bool,
}
