//! The board of a studio: its tasks, the projects they belong to, and what was said about them.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::board::{PostponeTo, Priority, ProjectState, Review, TaskState};
use openmind_core::id::{Id, Person, Project, Studio, Task, TaskKind, TaskLane};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Everything that is still to do in a studio, also what is in the backlog, and what was finished or
/// given up in the last two weeks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBoard {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Board {
    /// The day it is in the studio.
    #[schemars(with = "String")]
    pub today: Date,
    /// In their order.
    pub lanes: Vec<LaneInfo>,
    /// In their order.
    pub kinds: Vec<KindInfo>,
    /// The open ones by their last day, then the others.
    pub projects: Vec<ProjectInfo>,
    /// Those who can have a task here.
    pub people: Vec<TaskPerson>,
    /// In the order of their column. Closed ones begin with the newest.
    pub tasks: Vec<TaskInfo>,
    /// Of the lanes and kinds. To send with their next change.
    pub version: u32,
}

/// A row of the board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LaneInfo {
    pub task_lane_id: Id<TaskLane>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KindInfo {
    pub task_kind_id: Id<TaskKind>,
    pub name: String,
    /// What one usually takes.
    pub minutes: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaskPerson {
    pub person_id: Id<Person>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProjectInfo {
    pub project_id: Id<Project>,
    pub plan: ProjectPlan,
    /// The name of who leads it, also of someone who has left.
    pub leader: Option<String>,
    /// Its tasks, without those that were given up.
    pub tasks: u32,
    pub tasks_done: u32,
    /// To send with the next change.
    pub version: u32,
}

/// Something larger, which takes several tasks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectPlan {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// Who leads it.
    #[serde(default)]
    pub led_by: Option<Id<Person>>,
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub starts_on: Option<Date>,
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub due_on: Option<Date>,
    pub state: ProjectState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaskInfo {
    pub task_id: Id<Task>,
    pub plan: TaskPlan,
    /// The name of who does it, also of someone who has left.
    pub person: Option<String>,
    pub state: TaskState,
    /// What it is planned to take: its own minutes, or what its kind usually takes.
    pub planned_minutes: Option<u16>,
    /// What it took so far, as people wrote it on their time cards.
    pub spent_minutes: u32,
    pub comments: u32,
    /// When it was finished or given up.
    #[schemars(with = "Option<String>")]
    pub closed_at: Option<Timestamp>,
    /// Since when it waits for a look, while it does.
    #[schemars(with = "Option<String>")]
    pub review_since: Option<Timestamp>,
    /// The Monday of the week that it did not fit into, until someone plans it anew.
    #[schemars(with = "Option<String>")]
    pub carried_from: Option<Date>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskPlan {
    #[schemars(length(min = 1, max = 200))]
    pub title: String,
    #[serde(default)]
    #[schemars(length(max = 5000))]
    pub notes: String,
    /// In which row of the board. A task may be in none.
    #[serde(default)]
    pub task_lane_id: Option<Id<TaskLane>>,
    #[serde(default)]
    pub task_kind_id: Option<Id<TaskKind>>,
    #[serde(default)]
    pub project_id: Option<Id<Project>>,
    /// Who does it. Nothing means nobody yet.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    pub priority: Priority,
    /// Where it is needed, only someone who may look over the work of others can finish the task.
    pub review: Review,
    /// A task in the backlog has no days.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub starts_on: Option<Date>,
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub due_on: Option<Date>,
    /// What it is planned to take. Nothing means what its kind usually takes.
    #[serde(default)]
    #[schemars(range(min = 1, max = 12000))]
    pub minutes: Option<u16>,
}

/// One task, with all that was said and changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetTask {
    pub task_id: Id<Task>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaskDetail {
    pub studio_id: Id<Studio>,
    pub task: TaskInfo,
    /// The oldest first.
    pub log: Vec<TaskLogLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaskLogLine {
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// Who did it.
    pub person: String,
    /// A program did it for them.
    pub by_program: bool,
    pub what: TaskLogKind,
    /// What it was before. Of a lane, a kind, a project or a person, this is the name.
    pub was: Option<String>,
    /// What it became, or the words of a comment.
    pub is_now: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskLogKind {
    Comment,
    Made,
    State,
    Title,
    /// Its text is not repeated.
    Notes,
    Lane,
    Kind,
    Project,
    Person,
    Priority,
    Review,
    StartsOn,
    DueOn,
    Minutes,
}

/// What was finished or given up, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClosedTasks {
    pub studio_id: Id<Studio>,
    /// The last task of the page before.
    #[serde(default)]
    pub after: Option<Id<Task>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClosedTasks {
    pub items: Vec<TaskInfo>,
    /// To ask for the next page with. Missing on the last one.
    pub next: Option<Id<Task>>,
}

/// It comes last in its column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTask {
    pub studio_id: Id<Studio>,
    pub state: TaskState,
    pub plan: TaskPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaskCreated {
    pub task_id: Id<Task>,
}

/// Replaces everything about a task but where it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeTask {
    pub task_id: Id<Task>,
    pub plan: TaskPlan,
    pub version: u32,
}

/// Brings a task to a column, a row and a place there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveTask {
    pub task_id: Id<Task>,
    pub state: TaskState,
    /// Nothing means in no row.
    #[serde(default)]
    pub task_lane_id: Option<Id<TaskLane>>,
    /// The task that comes right after it. Nothing means the end of the column.
    #[serde(default)]
    pub before: Option<Id<Task>>,
    /// Missing keeps the days it has. In the backlog it loses them.
    #[serde(default)]
    pub days: Option<TaskDays>,
    /// Missing keeps the one it has. The backlog is sorted by it.
    #[serde(default)]
    pub priority: Option<Priority>,
    /// Said about the task with the move. Needed when one that waits for a look goes back.
    #[serde(default)]
    #[schemars(length(max = 2000))]
    pub comment: String,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskDays {
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub starts_on: Option<Date>,
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub due_on: Option<Date>,
}

/// For a task that does not fit its week.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PostponeTask {
    pub task_id: Id<Task>,
    pub to: PostponeTo,
    /// Why. It is kept as a comment.
    #[serde(default)]
    #[schemars(length(max = 2000))]
    pub reason: String,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommentOnTask {
    pub task_id: Id<Task>,
    #[schemars(length(min = 1, max = 2000))]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateProject {
    pub studio_id: Id<Studio>,
    pub plan: ProjectPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProjectCreated {
    pub project_id: Id<Project>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeProject {
    pub project_id: Id<Project>,
    pub plan: ProjectPlan,
    pub version: u32,
}

/// Replaces the rows of the board and the kinds of task, for all studios. One that is left out is put
/// away: open tasks in that row go into none, and open tasks of that kind keep its minutes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetUpBoard {
    #[schemars(length(max = 20))]
    pub lanes: Vec<LanePlan>,
    #[schemars(length(max = 50))]
    pub kinds: Vec<KindPlan>,
    /// That of the board.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LanePlan {
    /// Missing for a new one.
    #[serde(default)]
    pub task_lane_id: Option<Id<TaskLane>>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KindPlan {
    /// Missing for a new one.
    #[serde(default)]
    pub task_kind_id: Option<Id<TaskKind>>,
    pub name: String,
    /// What one usually takes.
    #[schemars(range(min = 1, max = 12000))]
    pub minutes: u16,
}

/// Whether the tasks of someone fit their next weeks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetWeekPlan {
    pub studio_id: Id<Studio>,
    /// Missing for the caller's own.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WeekPlan {
    pub person_id: Id<Person>,
    /// This one and those after it.
    pub weeks: Vec<PlannedWeek>,
    /// What could go to another day, so that each week fits. Nothing where nobody said how much the
    /// person works. Nothing moves until someone moves it.
    pub suggestions: Vec<SuggestedDay>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlannedWeek {
    #[schemars(with = "String")]
    pub monday: Date,
    /// What the person works in a week, with classes. Missing where nobody said it.
    pub limit_minutes: Option<u32>,
    pub class_minutes: u32,
    /// What is on the time card already.
    pub written_minutes: u32,
    /// What is left of the tasks that are due. In this week, also of those that are late.
    pub task_minutes: u32,
    /// How many of those tasks say nothing of the time they take.
    pub without_time: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SuggestedDay {
    pub task_id: Id<Task>,
    pub title: String,
    #[schemars(with = "String")]
    pub due_on: Date,
    /// Missing where no week has room, so that it can wait in the backlog.
    #[schemars(with = "Option<String>")]
    pub to: Option<Date>,
}

/// Which emails about the board the caller gets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyBoardEmails {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BoardEmailChoice {
    /// What of their tasks is due, on Mondays and on the day itself, and their hours.
    pub own: bool,
    /// How the week of everyone looks, and at once when something does not fit. Missing for who leads
    /// no studio.
    pub team: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyBoardEmails {
    pub own: bool,
    /// It does nothing for who leads no studio.
    pub team: bool,
}
