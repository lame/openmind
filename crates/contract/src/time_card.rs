//! Time cards: the hours someone works outside of classes and the front desk.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Id, Person, Studio, Task, TimeLine};
use openmind_core::time_card::{HourLimits, PayPeriod, WeekState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The week of a person in a studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetTimeCard {
    pub studio_id: Id<Studio>,
    /// Nothing means the caller. Someone else's card is for those who look after the team.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// Any day of the week. Nothing means today.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub day: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TimeCard {
    pub person_id: Id<Person>,
    pub person: String,
    #[schemars(with = "String")]
    pub monday: Date,
    /// The day it is in the studio.
    #[schemars(with = "String")]
    pub today: Date,
    pub week: WeekInfo,
    /// By day, in the order they were written.
    pub lines: Vec<TimeLineInfo>,
    /// The classes this person gives that week. They count for the limit, and are paid by themselves.
    pub classes: Vec<ClassGiven>,
    /// What time can be written for: the open tasks of the studio, and those that were finished in the
    /// last two weeks.
    pub tasks: Vec<TaskToChoose>,
    /// What this person finished that week, with no time on it yet.
    pub suggestions: Vec<TimeSuggestion>,
    /// What is left of the person's open tasks that are due by the end of that week.
    pub left_minutes: u32,
    pub limits: HourLimits,
    /// The person's weeks before the current one, whichever week was asked for, the newest first.
    pub earlier: Vec<EarlierWeek>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EarlierWeek {
    #[schemars(with = "String")]
    pub monday: Date,
    pub state: WeekState,
    /// All that was written down.
    pub minutes: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WeekInfo {
    pub state: WeekState,
    /// Why it is longer than the longest week should be.
    pub reason: Option<String>,
    /// Why a manager gave it back.
    pub returned_because: Option<String>,
    /// Who approved it, or gave it back.
    pub decided_by: Option<String>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TimeLineInfo {
    pub time_line_id: Id<TimeLine>,
    pub plan: TimeLinePlan,
    /// The title of the task.
    pub task: Option<String>,
    /// Who wrote it, where that was someone else.
    pub written_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TimeLinePlan {
    /// Not one that is still to come.
    #[schemars(with = "String")]
    pub day: Date,
    /// Nothing means something else, which the note then has to say.
    #[serde(default)]
    pub task_id: Option<Id<Task>>,
    #[schemars(range(min = 1, max = 1440))]
    pub minutes: u16,
    #[serde(default)]
    #[schemars(length(max = 500))]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClassGiven {
    /// In the company's own language.
    pub name: String,
    #[schemars(with = "String")]
    pub day: Date,
    /// On the clock of the studio, such as "09:30".
    pub time: String,
    pub minutes: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaskToChoose {
    pub task_id: Id<Task>,
    pub title: String,
    /// It is one of the person's own.
    pub is_own: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TimeSuggestion {
    pub task_id: Id<Task>,
    pub title: String,
    /// The day it was finished.
    #[schemars(with = "String")]
    pub day: Date,
    /// What was planned, and at most a day.
    pub minutes: Option<u16>,
}

/// Adds a line, or replaces one. A week that was sent has to be sent again after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveTimeLine {
    pub studio_id: Id<Studio>,
    /// Whose card it is. Always named, because someone else may apply it when it was proposed.
    pub person_id: Id<Person>,
    /// Which one it replaces. Nothing means a new one.
    #[serde(default)]
    pub time_line_id: Option<Id<TimeLine>>,
    pub plan: TimeLinePlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TimeLineSaved {
    pub time_line_id: Id<TimeLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveTimeLine {
    pub time_line_id: Id<TimeLine>,
}

/// Says that a week is complete.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SendWeek {
    pub studio_id: Id<Studio>,
    /// Someone else, such as one who has left, only by those who look after the team.
    pub person_id: Id<Person>,
    #[schemars(with = "String")]
    pub monday: Date,
    /// Needed when the week is longer than the longest one should be.
    #[serde(default)]
    #[schemars(length(max = 500))]
    pub reason: String,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveWeek {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    #[schemars(with = "String")]
    pub monday: Date,
    /// So that nobody approves what they did not see.
    pub version: u32,
}

/// Opens a week again that was sent or approved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GiveBackWeek {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    #[schemars(with = "String")]
    pub monday: Date,
    #[schemars(length(min = 1, max = 500))]
    pub because: String,
    pub version: u32,
}

/// The weeks of everyone who works in the studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTimeCards {
    pub studio_id: Id<Studio>,
    /// Any day of the week. Nothing means today.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub day: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TimeCards {
    #[schemars(with = "String")]
    pub monday: Date,
    #[schemars(with = "String")]
    pub today: Date,
    pub items: Vec<TimeCardSum>,
    /// Those of any week that wait for a yes.
    pub waiting: Vec<WaitingWeek>,
    /// How often the studio pays, if someone said it.
    pub pay_period: Option<PayPeriod>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TimeCardSum {
    pub person_id: Id<Person>,
    pub person: String,
    pub week: WeekInfo,
    pub written_minutes: u32,
    pub class_minutes: u32,
    pub limits: HourLimits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WaitingWeek {
    pub person_id: Id<Person>,
    pub person: String,
    #[schemars(with = "String")]
    pub monday: Date,
    #[schemars(with = "String")]
    pub sent_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetHourLimits {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    pub limits: HourLimits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPayPeriod {
    pub studio_id: Id<Studio>,
    pub period: PayPeriod,
}

/// All hours that were written in a pay period, for whoever runs the payroll.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPayHours {
    pub studio_id: Id<Studio>,
    /// Any day of the period.
    #[schemars(with = "String")]
    pub day: Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayHours {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    /// By person, then by day.
    pub lines: Vec<PayLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayLine {
    pub person_id: Id<Person>,
    pub person: String,
    #[schemars(with = "String")]
    pub day: Date,
    pub task: Option<String>,
    pub note: String,
    pub minutes: u16,
    /// Only what is approved should be paid.
    pub state: WeekState,
}
