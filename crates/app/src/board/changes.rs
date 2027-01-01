//! What the log of a task says about a change.

use openmind_contract::board::{TaskLogKind, TaskPlan};
use openmind_contract::problem::ProblemCode;
use openmind_contract::typed::Within;
use openmind_core::access::Actor;
use openmind_core::id::{Id, Task};
use openmind_ports::repos::Repos;
use openmind_ports::repos::board::{Changer, LogRow};
use serde::Serialize;

use crate::action::{Ask, Stop};

/// What changed: which part, from what, to what.
pub type Changed = (TaskLogKind, Option<String>, Option<String>);

/// A part of a task, and what it says.
type Part = (TaskLogKind, Option<String>);

/// A word as it goes over the wire.
pub fn word<T: Serialize>(value: T) -> Result<Option<String>, ProblemCode> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(word)) => Ok(Some(word)),
        Ok(_) | Err(_) => Err(ProblemCode::Unavailable),
    }
}

fn text<T: ToString>(value: Option<&T>) -> Option<String> {
    value.map(ToString::to_string)
}

fn parts(plan: &TaskPlan) -> Result<[Part; 10], ProblemCode> {
    Ok([
        (TaskLogKind::Title, Some(plan.title.as_typed().to_owned())),
        (TaskLogKind::Lane, text(plan.task_lane_id.as_ref())),
        (TaskLogKind::Kind, text(plan.task_kind_id.as_ref())),
        (TaskLogKind::Project, text(plan.project_id.as_ref())),
        (TaskLogKind::Person, text(plan.person_id.as_ref())),
        (TaskLogKind::Priority, word(plan.priority)?),
        (TaskLogKind::Review, word(plan.review)?),
        (TaskLogKind::StartsOn, text(plan.starts_on.as_ref())),
        (TaskLogKind::DueOn, text(plan.due_on.as_ref())),
        (
            TaskLogKind::Minutes,
            text(plan.minutes.map(Within::get).as_ref()),
        ),
    ])
}

/// Every part that is not as it was. The text of the notes is not repeated, because it can be long.
pub fn between(before: &TaskPlan, after: &TaskPlan) -> Result<Vec<Changed>, ProblemCode> {
    let mut changed: Vec<Changed> = parts(before)?
        .into_iter()
        .zip(parts(after)?)
        .filter(|((_, was), (_, is_now))| was != is_now)
        .map(|((what, was), (_, is_now))| (what, was, is_now))
        .collect();
    if before.notes != after.notes {
        changed.push((TaskLogKind::Notes, None, None));
    }
    Ok(changed)
}

pub fn changer(ask: &Ask<'_>) -> Result<Changer, Stop> {
    Ok(Changer {
        person: ask.person()?.clone(),
        by_program: matches!(ask.actor, Actor::Agent { .. }),
    })
}

pub fn keep(
    task: &Id<Task>,
    changes: Vec<Changed>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let by = changer(ask)?;
    for (what, was, is_now) in changes {
        let line = LogRow {
            at: ask.now,
            by: by.person.clone(),
            by_program: by.by_program,
            what,
            was,
            is_now,
        };
        repos.board().add_log(task, &line)?;
    }
    Ok(())
}
