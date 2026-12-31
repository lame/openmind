//! Tasks, projects, and the lanes and kinds they are sorted by.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::board::{
    KindInfo, LaneInfo, ProjectInfo, ProjectPlan, TaskDays, TaskInfo, TaskLogKind, TaskPlan,
};
use openmind_core::board::{Priority, TaskState};
use openmind_core::id::{Id, Person, Project, Studio, Task, TaskLane};

use super::Saved;
use crate::database::DbFault;

/// The lanes and kinds that are in use, in their order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardLists {
    pub lanes: Vec<LaneInfo>,
    pub kinds: Vec<KindInfo>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRow {
    pub studio: Id<Studio>,
    pub info: TaskInfo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRow {
    pub studio: Id<Studio>,
    pub info: ProjectInfo,
}

/// Where a task goes, and what else a move changes. All of it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskMove<'a> {
    pub task: &'a Id<Task>,
    pub state: TaskState,
    pub lane: Option<&'a Id<TaskLane>>,
    pub priority: Priority,
    pub days: TaskDays,
    pub carried_from: Option<Date>,
    pub closed_at: Option<Timestamp>,
    pub version: u32,
}

/// Who changes something, by themselves or through a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changer {
    pub person: Id<Person>,
    pub by_program: bool,
}

/// One line of what happened to a task. `was` and `is_now` hold ids, never names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogRow {
    pub at: Timestamp,
    pub by: Id<Person>,
    /// A program did it for them.
    pub by_program: bool,
    pub what: TaskLogKind,
    pub was: Option<String>,
    pub is_now: Option<String>,
}

/// Each `change_*` and `move_task` writes only if the version is still the one given, and adds one to
/// it.
pub trait BoardRepo {
    fn lists(&self) -> Result<BoardLists, DbFault>;
    /// Writes them as they are given. What is no longer among them is put away, and `by` is in the log
    /// of each open task that this changes.
    fn set_lists(&self, lists: &BoardLists, by: &Changer, at: Timestamp) -> Result<Saved, DbFault>;

    /// Those that are open, and those that were closed since then.
    fn tasks(&self, studio: &Id<Studio>, since: Timestamp) -> Result<Vec<TaskInfo>, DbFault>;
    /// The newest first, `at_most` of them, after this one.
    fn closed_tasks(
        &self,
        studio: &Id<Studio>,
        after: Option<&Id<Task>>,
        at_most: u16,
    ) -> Result<Vec<TaskInfo>, DbFault>;
    fn task(&self, task: &Id<Task>) -> Result<Option<TaskRow>, DbFault>;
    /// At the end of its column.
    fn add_task(&self, task: &TaskRow, at: Timestamp) -> Result<(), DbFault>;
    fn change_task(&self, task: &Id<Task>, plan: &TaskPlan, version: u32)
    -> Result<Saved, DbFault>;
    fn move_task(&self, to: &TaskMove<'_>) -> Result<Saved, DbFault>;
    /// Puts a task right before another one of its column, or at the end. It counts as no change of the
    /// others. Answers whether the other one is in that column.
    fn put(&self, task: &Id<Task>, before: Option<&Id<Task>>) -> Result<bool, DbFault>;
    fn log(&self, task: &Id<Task>) -> Result<Vec<LogRow>, DbFault>;
    fn add_log(&self, task: &Id<Task>, line: &LogRow) -> Result<(), DbFault>;

    /// The open ones by their last day, then the others.
    fn projects(&self, studio: &Id<Studio>) -> Result<Vec<ProjectInfo>, DbFault>;
    fn project(&self, project: &Id<Project>) -> Result<Option<ProjectRow>, DbFault>;
    fn add_project(&self, project: &ProjectRow, at: Timestamp) -> Result<(), DbFault>;
    fn change_project(
        &self,
        project: &Id<Project>,
        plan: &ProjectPlan,
        version: u32,
    ) -> Result<Saved, DbFault>;
}
