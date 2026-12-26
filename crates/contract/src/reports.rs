//! How many came, who comes back, and who is behind each number.

use jiff::civil::Date;
use openmind_core::id::{Id, Person, Service, Studio};
use openmind_core::report::{AttendanceCounts, FirstVisitCounts, PeopleBehind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetAttendance {
    /// Nothing means every studio whose reports the caller may see.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// The first day, such as `2027-01-01`.
    #[schemars(with = "String")]
    pub from: Date,
    /// The last day. It counts too, and is at most a year after the first.
    #[schemars(with = "String")]
    pub until: Date,
}

/// Only sessions that are over count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceReport {
    #[schemars(with = "String")]
    pub from: Date,
    /// Not after today, on the clock of the studio.
    #[schemars(with = "String")]
    pub until: Date,
    pub total: AttendanceSum,
    pub before: AttendanceBefore,
    pub by_service: Vec<AttendanceOf>,
    /// Sessions without an instructor are in no line of it.
    pub by_instructor: Vec<AttendanceOf>,
    /// Classes only, from Monday on.
    pub by_time: Vec<AttendanceAt>,
    /// The first one first. Months without a session are left out.
    pub by_month: Vec<AttendanceInMonth>,
    /// From the system that the studio used before. In no other number here.
    pub brought: BroughtVisits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceSum {
    pub counts: AttendanceCounts,
    /// Of a hundred places in classes, how many were used. Nothing where there were no places.
    pub filled_percent: Option<u32>,
}

/// The days that this is held against: the same days as many months earlier, or, when it does not
/// begin on the first of a month, as many days right before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceBefore {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub sum: AttendanceSum,
}

/// The sessions of one service, or of one instructor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceOf {
    /// Of the service or the person.
    pub id: String,
    pub name: String,
    pub sum: AttendanceSum,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceAt {
    /// From Monday, 0, to Sunday, 6.
    pub weekday: u8,
    /// On the clock of the studio, such as "09:30".
    pub time: String,
    pub sum: AttendanceSum,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceInMonth {
    /// Such as "2027-01".
    pub month: String,
    pub sum: AttendanceSum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BroughtVisits {
    pub visits: u32,
    pub no_shows: u32,
    pub late_cancels: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetRetention {
    /// Nothing means every studio whose reports the caller may see.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// The first day, such as `2027-01-01`.
    #[schemars(with = "String")]
    pub from: Date,
    /// The last day. It counts too, and is at most a year after the first.
    #[schemars(with = "String")]
    pub until: Date,
}

/// Which clients stay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionReport {
    #[schemars(with = "String")]
    pub from: Date,
    /// Not after today, on the clock of the studio.
    #[schemars(with = "String")]
    pub until: Date,
    pub total: RetentionSum,
    /// Clients whose last pass was over in these days, with no pass or membership that lasted
    /// longer. The days before have no such number: it would always be lower, because those
    /// clients had longer to buy another.
    pub passes_ended: u32,
    pub before: RetentionBefore,
    /// New clients by the service of their first visit.
    pub by_service: Vec<FirstVisitsOf>,
    /// New clients by the instructor of their first visit.
    pub by_instructor: Vec<FirstVisitsOf>,
    /// New clients whose first visit is known from the system that the studio used before. They are in
    /// the total, and in no line by service or instructor.
    pub brought: FirstVisits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionSum {
    pub first_visits: FirstVisits,
    /// Clients who became a member and were none the day before.
    pub members_joined: u32,
    /// Clients whose membership ended, and who had no other the day after.
    pub members_left: u32,
    /// Members on the last of these days, those on a break too.
    pub members_at_end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstVisits {
    pub counts: FirstVisitCounts,
    /// Of a hundred new clients, how many came back. Without those who still have time to.
    pub came_back_percent: Option<u32>,
}

/// The days that this is held against, as for the attendance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionBefore {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub sum: RetentionSum,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstVisitsOf {
    /// Of the service or the person.
    pub id: String,
    pub name: String,
    pub sum: FirstVisits,
}

/// The clients behind one number of a report, the latest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListReportPeople {
    pub number: PeopleBehind,
    /// Nothing means every studio where the caller may see both reports and clients.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    /// Only for visits, no-shows, late cancels and new clients.
    #[serde(default)]
    pub service_id: Option<Id<Service>>,
    /// Only for visits, no-shows, late cancels and new clients.
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
    /// The day and the person of the last line of the page before. Both, or neither.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub after_day: Option<Date>,
    #[serde(default)]
    pub after_person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportPeople {
    pub items: Vec<ReportPerson>,
    /// Whether there are more after the last line.
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportPerson {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// How often in these days.
    pub times: u32,
    /// The day it happened, or the last one.
    #[schemars(with = "String")]
    pub on_day: Date,
}
