//! Whether the tasks of someone fit their next weeks.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_contract::board::{GetWeekPlan, PlannedWeek, SuggestedDay, TaskInfo, WeekPlan};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Scope};
use openmind_core::board::TaskState;
use openmind_core::id::{Id, Person, Project, Studio};
use openmind_core::time_card::{Week, after, left};
use openmind_core::week_plan::{WEEKS, WEEKS_KNOWN, Work, loads, suggest};
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;

use super::zone;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::time_cards::show::check_reads_others;
use crate::time_cards::{check_card, sees_all, some_card, week_facts, works_there};

/// What is planned: neither in the backlog, nor waiting for someone else to look at it.
fn is_planned(task: &TaskInfo) -> bool {
    matches!(task.state, TaskState::Todo | TaskState::InProgress)
}

/// The planned tasks of a person.
pub(crate) fn planned_of<'a>(
    person: &'a Id<Person>,
    tasks: &'a [TaskInfo],
) -> impl Iterator<Item = &'a TaskInfo> {
    let own = move |task: &&TaskInfo| task.plan.person_id.as_ref() == Some(person);
    tasks.iter().filter(own).filter(|task| is_planned(task))
}

fn work(task: &TaskInfo, ends: &BTreeMap<Id<Project>, Date>) -> Option<Work> {
    let project = task.plan.project_id.as_ref();
    Some(Work {
        task: task.task_id.clone(),
        due_on: task.plan.due_on?,
        minutes: left(task.planned_minutes, task.spent_minutes),
        priority: task.plan.priority,
        is_free: task.state == TaskState::Todo && task.spent_minutes == 0,
        not_after: project.and_then(|project| ends.get(project)).copied(),
    })
}

fn without_time(week: Week, today: Date, tasks: &[&TaskInfo]) -> u32 {
    let is_first = week.has(today);
    let is_due = |due: Date| week.has(due) || (is_first && due < today);
    let found = tasks
        .iter()
        .filter(|task| task.planned_minutes.is_none() && task.plan.due_on.is_some_and(is_due));
    u32::try_from(found.count()).unwrap_or(u32::MAX)
}

/// The plan of a person who works in the studio.
pub(crate) fn plan(
    (studio, person): (&Id<Studio>, &Id<Person>),
    today: Date,
    tasks: &[TaskInfo],
    repos: &dyn Repos,
) -> Result<WeekPlan, Stop> {
    let projects = repos.board().projects(studio)?.into_iter();
    let ends: BTreeMap<_, _> = projects
        .filter_map(|one| Some((one.project_id, one.plan.due_on?)))
        .collect();
    let own: Vec<_> = planned_of(person, tasks).collect();
    let works: Vec<_> = own.iter().filter_map(|task| work(task, &ends)).collect();
    let limits = repos.time_cards().limits(studio, person)?;
    let limit = limits.usual_minutes.or(limits.most_minutes).map(u32::from);
    let mut rooms = [0; WEEKS_KNOWN];
    let mut weeks = Vec::new();
    let known = rooms.iter_mut().zip(loads(today, &works)).zip(0..);
    for ((room, task_minutes), number) in known {
        let monday = after(Week::of(today).monday(), 7_i32.saturating_mul(number));
        let week = Week::of(monday);
        let (written_minutes, class_minutes) = week_facts(studio, person, week, repos)?;
        *room = limit
            .unwrap_or(u32::MAX)
            .saturating_sub(class_minutes)
            .saturating_sub(written_minutes);
        weeks.push(PlannedWeek {
            monday,
            limit_minutes: limit,
            class_minutes,
            written_minutes,
            task_minutes,
            without_time: without_time(week, today, &own),
        });
    }
    weeks.truncate(WEEKS);
    let titles: BTreeMap<_, _> = own
        .iter()
        .map(|task| (&task.task_id, &task.plan.title))
        .collect();
    let suggestions = suggest(today, &rooms, &works).into_iter();
    let suggestions = suggestions.map(|one| SuggestedDay {
        title: titles
            .get(&one.task)
            .map(|title| (*title).clone())
            .unwrap_or_default()
            .as_typed()
            .to_owned(),
        task_id: one.task,
        due_on: one.from,
        to: one.to,
    });
    Ok(WeekPlan {
        person_id: person.clone(),
        weeks,
        suggestions: suggestions.collect(),
    })
}

impl Query for GetWeekPlan {
    type Answer = WeekPlan;
    const FACTS: Facts = Facts {
        name: "get_week_plan",
        path: "/api/v1/board/week-plan",
        title: "Whether the tasks of someone fit their weeks",
        description: "How much of the next four weeks of someone is taken by classes and tasks, and which tasks could go to another day so that it fits what they work. It moves nothing: to follow a suggestion, move the task to that day, or postpone it to the backlog where there is none.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: None,
        }
    }

    fn needs(&self) -> Need {
        some_card(&self.studio_id, sees_all(&self.studio_id))
    }

    fn about(&self, _repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(About {
            owner: self.person_id.as_ref().or(ask.person().ok()).cloned(),
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<WeekPlan, Stop> {
        let studio = &self.studio_id;
        let today = zone(studio, repos)?.day(ask.now);
        let person = match &self.person_id {
            Some(person) => person,
            None => ask.person()?,
        };
        check_card(studio, person, &sees_all(studio), ask)?;
        check_reads_others(person, ask)?;
        if !works_there(studio, person, repos)? {
            return Err(ProblemCode::NotFound.into());
        }
        let tasks = repos.board().tasks(studio, ask.now)?;
        plan((studio, person), today, &tasks, repos)
    }
}
