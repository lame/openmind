//! Bringing tasks from column to column, and what happens to those that do not fit their week.

use jiff::civil::Date;
use openmind_contract::board::{MoveTask, PostponeTask, TaskDays, TaskInfo, TaskLogKind, TaskPlan};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::board::{
    PostponeTo, TaskState, check_move, is_for_later, may_be_postponed, may_have_days, needs_reason,
    postponed,
};
use openmind_core::id::{Id, Task, TaskLane};
use openmind_core::time_card::Week;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::board::{BoardLists, TaskMove, TaskRow};

use super::changes::{self, Changed};
use super::emails;
use super::tasks::{LONGEST_COMMENT, closed_at, fits_lane, note};
use super::{reviewer, task, works, zone};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::places::kept;

/// The lane a task has after a move. One that was put away while the task was closed is not taken along
/// when it is opened again.
fn lane_after(asked: &MoveTask, lists: &BoardLists) -> Option<Id<TaskLane>> {
    let is_in_use = |lane: &Id<TaskLane>| lists.lanes.iter().any(|one| one.task_lane_id == *lane);
    let lane = asked.task_lane_id.as_ref();
    lane.filter(|lane| !asked.state.is_open() || is_in_use(lane))
        .cloned()
}

fn days_of(plan: &TaskPlan) -> TaskDays {
    TaskDays {
        starts_on: plan.starts_on,
        due_on: plan.due_on,
    }
}

const NO_DAYS: TaskDays = TaskDays {
    starts_on: None,
    due_on: None,
};

fn is_in_order(days: TaskDays) -> bool {
    let both = days.starts_on.zip(days.due_on);
    both.is_none_or(|(start, due)| start <= due)
}

/// Whether a task is still one that was left from another week. Whoever plans it, gives it a day or
/// sorts it by its priority has decided about it.
fn carried_after(asked: &MoveTask, before: &TaskInfo) -> Option<Date> {
    let was_waiting = before.state == TaskState::Backlog;
    let waits = asked.state == TaskState::Backlog;
    let is_kept = was_waiting == waits
        && asked.state.is_open()
        && asked.days.is_none()
        && asked.priority.is_none();
    before.carried_from.filter(|_| is_kept)
}

/// What the task says after the move, and what was said with it.
fn read_move(
    asked: &MoveTask,
    before: &TaskInfo,
    lists: &BoardLists,
) -> Result<(TaskPlan, String), Stop> {
    let plan = TaskPlan {
        task_lane_id: asked.task_lane_id.clone(),
        priority: asked.priority.unwrap_or(before.plan.priority),
        ..before.plan.clone()
    };
    let mut form = Form::default();
    let comment = form.lines("comment", &asked.comment, LONGEST_COMMENT);
    if needs_reason(before.state, asked.state) {
        form.must_be_there("comment", &comment);
    }
    form.check("task_lane_id", fits_lane(&plan, Some(&before.plan), lists));
    let given = asked.days.unwrap_or(NO_DAYS);
    form.check("days", may_have_days(asked.state) || given == NO_DAYS);
    form.check("days", is_in_order(given));
    form.finish()?;
    let days = if may_have_days(asked.state) {
        asked.days.unwrap_or_else(|| days_of(&before.plan))
    } else {
        NO_DAYS
    };
    let plan = TaskPlan {
        task_lane_id: lane_after(asked, lists),
        starts_on: days.starts_on,
        due_on: days.due_on,
        ..plan
    };
    Ok((plan, comment))
}

/// What the log says of a move: each part that changed, the state, and the comment.
fn said(
    before: &TaskInfo,
    after: &TaskPlan,
    state: TaskState,
    comment: String,
) -> Result<Vec<Changed>, ProblemCode> {
    let mut changed = changes::between(&before.plan, after)?;
    if before.state != state {
        let states = (changes::word(before.state)?, changes::word(state)?);
        changed.push((TaskLogKind::State, states.0, states.1));
    }
    if !comment.is_empty() {
        changed.push((TaskLogKind::Comment, None, Some(comment)));
    }
    Ok(changed)
}

impl Command for MoveTask {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "move_task",
        path: "/api/v1/tasks/move",
        title: "Move a task",
        description: "Brings a task to another column, lane or place, and can give it days or a priority with that. Give it the lane it has now to keep it. `done` finishes it, `cancelled` gives it up, and both can be taken back. In the backlog it loses its days. A task that needs a review is finished only by someone who may look over the work of others, and goes back from it only with a comment.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            task_id: Id::example(1),
            state: TaskState::InProgress,
            task_lane_id: None,
            before: None,
            days: None,
            priority: None,
            comment: String::new(),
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
        let before = &row.info;
        let (plan, comment) = read_move(self, before, &repos.board().lists()?)?;
        if before.state != self.state {
            check_move(self.state, before.plan.review, reviewer(&row.studio, ask))
                .map_err(|_| ProblemCode::NeedsReview)?;
        }
        // One that only moves within its column was closed when it was.
        let closed = if before.state == self.state {
            before.closed_at
        } else {
            closed_at(self.state, ask)
        };
        let to = TaskMove {
            task: &self.task_id,
            state: self.state,
            lane: plan.task_lane_id.as_ref(),
            priority: plan.priority,
            days: days_of(&plan),
            carried_from: carried_after(self, before),
            closed_at: closed,
            version: self.version,
        };
        kept(repos.board().move_task(&to)?)?;
        if self.state.is_open() {
            put(&self.task_id, self.before.as_ref(), repos)?;
        }
        let changed = said(before, &plan, self.state, comment)?;
        changes::keep(&self.task_id, changed, repos, ask)?;
        note(self.task_id.clone(), self.state, repos, ask)
    }
}

fn put(task: &Id<Task>, before: Option<&Id<Task>>, repos: &dyn Repos) -> Result<(), Stop> {
    let is_there = repos.board().put(task, before)?;
    // The other one was moved away meanwhile.
    Ok(is_there
        .then_some(())
        .ok_or(ProblemCode::ChangedMeanwhile)?)
}

/// The first of the backlog, which a postponed task comes before.
fn first_waiting(
    row: &TaskRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<Task>>, Stop> {
    let tasks = repos.board().tasks(&row.studio, ask.now)?;
    let first = tasks
        .into_iter()
        .find(|one| one.state == TaskState::Backlog);
    Ok(first.map(|one| one.task_id))
}

impl Command for PostponeTask {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "postpone_task",
        path: "/api/v1/tasks/postpone",
        title: "Postpone a task",
        description: "For a task that does not fit its week. One that was left goes to the same day of this week, and one of this week or before to the same day of the next, or without a day to the top of the backlog. It stays marked as carried over until someone plans it anew. To take it back, move it with the days it had.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            task_id: Id::example(1),
            to: PostponeTo::NextWeek,
            reason: "Two photo days this week.".to_owned(),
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
        let before = &row.info;
        if !may_be_postponed(before.state) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let mut form = Form::default();
        let reason = form.lines("reason", &self.reason, LONGEST_COMMENT);
        form.finish()?;
        let today = zone(&row.studio, repos)?.day(ask.now);
        let was_due = before.plan.due_on;
        let is_later = is_for_later(before.plan.starts_on, was_due, today);
        if is_later && self.to != PostponeTo::Backlog {
            return Err(ProblemCode::WrongMoment.into());
        }
        let due_on = postponed(was_due, today, self.to);
        let plan = TaskPlan {
            starts_on: before
                .plan
                .starts_on
                .min(due_on)
                .filter(|_| due_on.is_some()),
            due_on,
            ..before.plan.clone()
        };
        let waits = self.to == PostponeTo::Backlog;
        let state = if waits {
            TaskState::Backlog
        } else {
            before.state
        };
        let first = first_waiting(&row, repos, ask)?;
        let to = TaskMove {
            task: &self.task_id,
            state,
            lane: plan.task_lane_id.as_ref(),
            priority: plan.priority,
            days: days_of(&plan),
            carried_from: Some(Week::of(was_due.unwrap_or(today).min(today)).monday()),
            closed_at: None,
            version: self.version,
        };
        kept(repos.board().move_task(&to)?)?;
        if waits {
            put(&self.task_id, first.as_ref(), repos)?;
        }
        changes::keep(
            &self.task_id,
            said(before, &plan, state, reason)?,
            repos,
            ask,
        )?;
        emails::tell_put_off(self, &row.studio, repos, ask)?;
        note(self.task_id.clone(), state, repos, ask)
    }
}
