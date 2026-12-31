//! Making tasks, changing them, and what is said about them.

use jiff::Timestamp;
use openmind_contract::board::{
    ChangeTask, CommentOnTask, CreateTask, TaskCreated, TaskInfo, TaskLogKind, TaskPlan,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::board::{
    Priority, Review, TaskState, check_move, check_review, may_have_days, planned_minutes,
};
use openmind_core::id::{Id, Studio, Task};
use openmind_ports::decide::About;
use openmind_ports::repos::board::{BoardLists, TaskRow};
use openmind_ports::repos::{DomainEvent, Repos};

use super::{changes, fits_person, fits_project, reviewer, task, works, works_in, zone};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_DESCRIPTION};
use crate::places::kept;

const LONGEST_TITLE: usize = 200;
pub(super) const LONGEST_COMMENT: usize = 2000;
/// Two hundred hours. What takes longer is a project.
pub(super) const MOST_MINUTES: u16 = 12_000;

pub(super) fn note(
    task: Id<Task>,
    state: TaskState,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    let event = DomainEvent::TaskChanged { task, state };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// Whether the lane is one of those in use, or the one it is in already.
pub(super) fn fits_lane(plan: &TaskPlan, before: Option<&TaskPlan>, lists: &BoardLists) -> bool {
    let was = before.and_then(|plan| plan.task_lane_id.as_ref());
    let lane = plan.task_lane_id.as_ref();
    lane.filter(|lane| Some(*lane) != was)
        .is_none_or(|lane| lists.lanes.iter().any(|one| one.task_lane_id == *lane))
}

fn fits_kind(plan: &TaskPlan, before: Option<&TaskPlan>, lists: &BoardLists) -> bool {
    let was = before.and_then(|plan| plan.task_kind_id.as_ref());
    let kind = plan.task_kind_id.as_ref();
    kind.filter(|kind| Some(*kind) != was)
        .is_none_or(|kind| lists.kinds.iter().any(|one| one.task_kind_id == *kind))
}

/// The plan as it is kept. `before` is what the task says now, if there is one.
fn read_plan(
    plan: &TaskPlan,
    before: Option<&TaskPlan>,
    state: TaskState,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<TaskPlan, Stop> {
    let lists = repos.board().lists()?;
    let mut form = Form::default();
    let title = form.text("title", &plan.title, LONGEST_TITLE);
    let notes = form.lines("notes", &plan.notes, LONGEST_DESCRIPTION);
    form.check("task_lane_id", fits_lane(plan, before, &lists));
    form.check("task_kind_id", fits_kind(plan, before, &lists));
    let was = before.and_then(|plan| plan.project_id.as_ref());
    let fits = fits_project(plan.project_id.as_ref(), was, studio, repos)?;
    form.check("project_id", fits);
    let was = before.and_then(|plan| plan.person_id.as_ref());
    let works_here = fits_person(plan.person_id.as_ref(), was, studio, repos)?;
    form.check("person_id", works_here);
    let is_in_order = plan
        .starts_on
        .zip(plan.due_on)
        .is_none_or(|(start, due)| start <= due);
    form.check("due_on", is_in_order);
    if !may_have_days(state) {
        form.check("starts_on", plan.starts_on.is_none());
        form.check("due_on", plan.due_on.is_none());
    }
    let fits = |minutes| (1..=MOST_MINUTES).contains(&minutes);
    form.check("minutes", plan.minutes.is_none_or(fits));
    form.finish()?;
    Ok(TaskPlan {
        title,
        notes,
        ..plan.clone()
    })
}

pub(super) fn closed_at(state: TaskState, ask: &Ask<'_>) -> Option<Timestamp> {
    (!state.is_open()).then_some(ask.now)
}

fn plan_example() -> TaskPlan {
    TaskPlan {
        title: "Photos for the January newsletter".to_owned(),
        notes: String::new(),
        task_lane_id: None,
        task_kind_id: None,
        project_id: None,
        person_id: None,
        priority: Priority::Medium,
        review: Review::NotNeeded,
        starts_on: None,
        due_on: None,
        minutes: Some(90),
    }
}

impl Command for CreateTask {
    type Done = TaskCreated;
    const FACTS: Facts = Facts {
        name: "create_task",
        path: "/api/v1/tasks/create",
        title: "Add a task",
        description: "Adds a task to the board of a studio, at the end of a column. Use the backlog for what is worth doing but not planned yet, without any day. Without a person, nobody has it yet.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            state: TaskState::Todo,
            plan: plan_example(),
        }
    }

    fn needs(&self) -> Need {
        works_in(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TaskCreated, Stop> {
        zone(&self.studio_id, repos)?;
        let plan = read_plan(&self.plan, None, self.state, &self.studio_id, repos)?;
        check_move(self.state, plan.review, reviewer(&self.studio_id, ask))
            .map_err(|_| ProblemCode::NeedsReview)?;
        let row = TaskRow {
            studio: self.studio_id.clone(),
            info: TaskInfo {
                task_id: ask.new_id()?,
                planned_minutes: planned_minutes(plan.minutes, None),
                plan,
                // Read from the person when it is shown.
                person: None,
                state: self.state,
                spent_minutes: 0,
                comments: 0,
                closed_at: closed_at(self.state, ask),
                // Read from the log when it is shown.
                review_since: None,
                carried_from: None,
                version: 1,
            },
        };
        repos.board().add_task(&row, ask.now)?;
        let task = row.info.task_id;
        let made = (TaskLogKind::Made, None, changes::word(self.state)?);
        changes::keep(&task, vec![made], repos, ask)?;
        note(task.clone(), self.state, repos, ask)?;
        Ok(TaskCreated { task_id: task })
    }
}

impl Command for ChangeTask {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_task",
        path: "/api/v1/tasks/change",
        title: "Change a task",
        description: "Replaces everything about a task but its column. What was before stays in its log.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            task_id: Id::example(1),
            plan: plan_example(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.board().task(&self.task_id)?;
        Ok(about::in_studio(row.map(|row| row.studio)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = task(&self.task_id, repos, ask)?;
        let before = row.info.plan;
        let plan = read_plan(
            &self.plan,
            Some(&before),
            row.info.state,
            &row.studio,
            repos,
        )?;
        check_review(before.review, plan.review, reviewer(&row.studio, ask))
            .map_err(|_| ProblemCode::NeedsReview)?;
        let saved = repos
            .board()
            .change_task(&self.task_id, &plan, self.version)?;
        kept(saved)?;
        changes::keep(&self.task_id, changes::between(&before, &plan)?, repos, ask)?;
        note(self.task_id.clone(), row.info.state, repos, ask)
    }
}

impl Command for CommentOnTask {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "comment_on_task",
        path: "/api/v1/tasks/comment",
        title: "Say something about a task",
        description: "Adds a comment to a task, for everyone who works with the board.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            task_id: Id::example(1),
            text: "The first three photos are ready.".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.board().task(&self.task_id)?;
        Ok(about::in_studio(row.map(|row| row.studio)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = task(&self.task_id, repos, ask)?;
        let mut form = Form::default();
        let text = form.lines("text", &self.text, LONGEST_COMMENT);
        form.must_be_there("text", &text);
        form.finish()?;
        let said = (TaskLogKind::Comment, None, Some(text));
        changes::keep(&self.task_id, vec![said], repos, ask)?;
        note(self.task_id.clone(), row.info.state, repos, ask)
    }
}
