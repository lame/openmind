//! Reading the board, one task, and what was finished.

use openmind_contract::board::{
    Board, ClosedTasks, GetBoard, GetTask, ListClosedTasks, TaskDetail, TaskLogKind, TaskLogLine,
    TaskPerson,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::board::shown_since;
use openmind_core::id::Id;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::board::LogRow;
use openmind_ports::repos::schedule::StaffName;

use super::{task, works, works_in, zone};
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};

/// How many finished tasks come at once.
const PAGE: u16 = 50;

fn person(one: StaffName) -> TaskPerson {
    TaskPerson {
        person_id: one.person,
        name: format!("{} {}", one.name.given, one.name.family)
            .trim()
            .to_owned(),
    }
}

impl Query for GetBoard {
    type Answer = Board;
    const FACTS: Facts = Facts {
        name: "get_board",
        path: "/api/v1/board",
        title: "The board of a studio",
        description: "All that is still to do in a studio, with its lanes, projects and people, and what was finished in the last two weeks.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works_in(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Board, Stop> {
        let zone = zone(&self.studio_id, repos)?;
        let today = zone.day(ask.now);
        let since = zone.start_of(shown_since(today)).unwrap_or(ask.now);
        let lists = repos.board().lists()?;
        let staff = repos.schedule().staff_of(&self.studio_id)?;
        Ok(Board {
            today,
            lanes: lists.lanes,
            kinds: lists.kinds,
            version: lists.version,
            projects: repos.board().projects(&self.studio_id)?,
            people: staff.into_iter().map(person).collect(),
            tasks: repos.board().tasks(&self.studio_id, since)?,
        })
    }
}

/// The name of what the line speaks of, where it holds an id.
fn said(
    what: TaskLogKind,
    value: Option<String>,
    repos: &dyn Repos,
) -> Result<Option<String>, DbFault> {
    let names_a_thing = matches!(
        what,
        TaskLogKind::Lane | TaskLogKind::Kind | TaskLogKind::Project | TaskLogKind::Person
    );
    match value {
        Some(id) if names_a_thing => repos.change_sets().name_of(&id),
        value => Ok(value),
    }
}

fn line(row: LogRow, repos: &dyn Repos) -> Result<TaskLogLine, DbFault> {
    let person = repos.change_sets().name_of(row.by.as_str())?;
    Ok(TaskLogLine {
        at: row.at,
        person: person.unwrap_or_default(),
        by_program: row.by_program,
        what: row.what,
        was: said(row.what, row.was, repos)?,
        is_now: said(row.what, row.is_now, repos)?,
    })
}

impl Query for GetTask {
    type Answer = TaskDetail;
    const FACTS: Facts = Facts {
        name: "get_task",
        path: "/api/v1/tasks/one",
        title: "One task",
        description: "A task with everything that was said about it and changed, the oldest first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            task_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.board().task(&self.task_id)?;
        Ok(about::in_studio(row.map(|row| row.studio)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TaskDetail, Stop> {
        let row = task(&self.task_id, repos, ask)?;
        let log = repos.board().log(&self.task_id)?.into_iter();
        let log: Result<_, _> = log.map(|one| line(one, repos)).collect();
        Ok(TaskDetail {
            studio_id: row.studio,
            task: row.info,
            log: log?,
        })
    }
}

impl Query for ListClosedTasks {
    type Answer = ClosedTasks;
    const FACTS: Facts = Facts {
        name: "list_closed_tasks",
        path: "/api/v1/tasks/closed",
        title: "Finished tasks",
        description: "The tasks of a studio that were finished or given up, the newest first, 50 at a time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            after: None,
        }
    }

    fn needs(&self) -> Need {
        works_in(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<ClosedTasks, Stop> {
        zone(&self.studio_id, repos)?;
        let after = self.after.as_ref();
        let last = after.map(|after| repos.board().task(after)).transpose()?;
        let last = match last {
            None => None,
            Some(Some(row)) if row.studio == self.studio_id => Some(row.info),
            Some(_) => return Err(ProblemCode::NotFound.into()),
        };
        // If it was opened again meanwhile, its place is gone, and the list begins anew.
        let after = after.filter(|_| last.is_some_and(|task| task.closed_at.is_some()));
        let one_more = PAGE.saturating_add(1);
        let found = repos
            .board()
            .closed_tasks(&self.studio_id, after, one_more)?;
        let has_more = found.len() > usize::from(PAGE);
        let items: Vec<_> = found.into_iter().take(usize::from(PAGE)).collect();
        let last = items.last().filter(|_| has_more);
        Ok(ClosedTasks {
            next: last.map(|one| one.task_id.clone()),
            items,
        })
    }
}
