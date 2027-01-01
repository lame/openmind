//! Reading time cards: one's own, and those of everyone.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use openmind_contract::board::TaskInfo;
use openmind_contract::problem::ProblemCode;
use openmind_contract::time_card::{
    ClassGiven, GetTimeCard, ListTimeCards, TaskToChoose, TimeCard, TimeCardSum, TimeCards,
    TimeLineInfo, TimeSuggestion,
};
use openmind_core::access::{Actor, ApiScope, Need, Scope};
use openmind_core::board::{TaskState, shown_since};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::time_card::{DAY, Week, WeekState, left};
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::time_cards::{LineRow, WeekKey};

use super::{
    check_card, class_minutes, classes, sees_all, some_card, taught, unwritten, week, week_info,
    works_there,
};
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::board::zone;

fn name(person: &Id<Person>, repos: &dyn Repos) -> Result<String, DbFault> {
    let name = repos.change_sets().name_of(person.as_str())?;
    Ok(name.unwrap_or_default().trim().to_owned())
}

fn line(row: LineRow, repos: &dyn Repos) -> Result<TimeLineInfo, DbFault> {
    let by_other = row.written_by != row.person;
    let written_by = by_other.then(|| name(&row.written_by, repos)).transpose()?;
    Ok(TimeLineInfo {
        time_line_id: row.id,
        plan: row.plan,
        task: row.task,
        written_by,
    })
}

fn classes_of(
    person: &Id<Person>,
    studio: &Id<Studio>,
    week: Week,
    repos: &dyn Repos,
) -> Result<Vec<ClassGiven>, DbFault> {
    let mut rows = classes(studio, week, repos)?;
    rows.retain(|row| row.staging.instructor.as_ref() == Some(person));
    let class = |row: &SessionRow| {
        let name = repos.change_sets().name_of(row.service.as_str())?;
        Ok(ClassGiven {
            name: name.unwrap_or_default(),
            day: row.slot.day,
            time: row.slot.time.strftime("%H:%M").to_string(),
            minutes: class_minutes(row),
        })
    };
    rows.iter().map(class).collect()
}

fn is_own(task: &TaskInfo, person: &Id<Person>) -> bool {
    task.plan.person_id.as_ref() == Some(person)
}

/// The person's own come first.
fn to_choose(tasks: &[TaskInfo], person: &Id<Person>) -> Vec<TaskToChoose> {
    let fits = tasks
        .iter()
        .filter(|task| task.state != TaskState::Cancelled);
    let mut found: Vec<_> = fits
        .map(|task| TaskToChoose {
            task_id: task.task_id.clone(),
            title: task.plan.title.as_typed().to_owned(),
            is_own: is_own(task, person),
        })
        .collect();
    found.sort_by_key(|task| !task.is_own);
    found
}

fn suggestions(
    tasks: &[TaskInfo],
    person: &Id<Person>,
    week: Week,
    zone: &Zone,
) -> Vec<TimeSuggestion> {
    let done = tasks.iter().filter(|task| {
        task.state == TaskState::Done && task.spent_minutes == 0 && is_own(task, person)
    });
    done.filter_map(|task| {
        let day = zone.day(task.closed_at?);
        week.has(day).then(|| TimeSuggestion {
            task_id: task.task_id.clone(),
            title: task.plan.title.as_typed().to_owned(),
            day,
            minutes: task.planned_minutes.map(|minutes| minutes.min(DAY)),
        })
    })
    .collect()
}

/// What is left to do of the person's own by a day.
fn left_until(day: Date, tasks: &[TaskInfo], person: &Id<Person>) -> u32 {
    let due = tasks.iter().filter(|task| {
        task.state.is_open()
            && is_own(task, person)
            && task.plan.due_on.is_some_and(|due| due <= day)
    });
    due.map(|task| left(task.planned_minutes, task.spent_minutes))
        .fold(0, u32::saturating_add)
}

/// The hours of others are about pay, so an agent needs to be allowed to read that.
pub(crate) fn check_reads_others(person: &Id<Person>, ask: &Ask<'_>) -> Result<(), Stop> {
    let may = match ask.actor {
        Actor::Agent {
            person: own,
            scopes,
            ..
        } => own == person || scopes.contains(&ApiScope::ReadMoney),
        Actor::OnSite { person: own, .. } => own == person,
        Actor::Visitor | Actor::Job(_) | Actor::Person { .. } => true,
    };
    Ok(may.then_some(()).ok_or(ProblemCode::NotAllowed)?)
}

impl Query for GetTimeCard {
    type Answer = TimeCard;
    const FACTS: Facts = Facts {
        name: "get_time_card",
        path: "/api/v1/time-cards/one",
        title: "A time card",
        description: "What someone did in one week outside of classes and the front desk, and what time can be written for. Without a person, it is the caller's own.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: None,
            day: None,
        }
    }

    fn needs(&self) -> Need {
        let more = sees_all(&self.studio_id);
        some_card(&self.studio_id, more)
    }

    fn about(&self, _repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(About {
            owner: self.person_id.as_ref().or(ask.person().ok()).cloned(),
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TimeCard, Stop> {
        let zone = zone(&self.studio_id, repos)?;
        let today = zone.day(ask.now);
        let asked = Week::of(self.day.unwrap_or(today));
        let person = match &self.person_id {
            Some(person) => person,
            None => ask.person()?,
        };
        check_card(&self.studio_id, person, &sees_all(&self.studio_id), ask)?;
        check_reads_others(person, ask)?;
        let key = WeekKey {
            studio: self.studio_id.clone(),
            person: person.clone(),
            monday: asked.monday(),
        };
        let this_week = WeekKey {
            monday: Week::of(today).monday(),
            ..key.clone()
        };
        let row = week(key.clone(), repos)?;
        // Whoever has left is still found in the weeks they wrote.
        if row.version == 0 && !works_there(&self.studio_id, person, repos)? {
            return Err(ProblemCode::NotFound.into());
        }
        let since = zone.start_of(shown_since(today)).unwrap_or(ask.now);
        let tasks = repos.board().tasks(&self.studio_id, since)?;
        let lines = repos.time_cards().lines(&key)?.into_iter();
        let lines: Result<_, _> = lines.map(|row| line(row, repos)).collect();
        // A week whose lines were all taken away again has nothing to send.
        let mut earlier = repos.time_cards().weeks_before(&this_week)?;
        earlier.retain(|week| week.minutes > 0 || week.state != WeekState::Open);
        Ok(TimeCard {
            person_id: person.clone(),
            person: name(person, repos)?,
            monday: asked.monday(),
            today,
            week: week_info(row, repos)?,
            lines: lines?,
            classes: classes_of(person, &self.studio_id, asked, repos)?,
            tasks: to_choose(&tasks, person),
            suggestions: suggestions(&tasks, person, asked, &zone),
            left_minutes: left_until(asked.sunday(), &tasks, person),
            limits: repos.time_cards().limits(&self.studio_id, person)?,
            earlier,
        })
    }
}

/// A name, and whose it is.
type Named = (String, Id<Person>);

/// Everyone who works in the studio, and whoever wrote something that week, by name.
fn people(
    studio: &Id<Studio>,
    others: impl Iterator<Item = Id<Person>>,
    repos: &dyn Repos,
) -> Result<Vec<Named>, DbFault> {
    let staff = repos.schedule().staff_of(studio)?.into_iter();
    let ids: BTreeSet<_> = staff.map(|one| one.person).chain(others).collect();
    let named = ids.into_iter().map(|id| Ok((name(&id, repos)?, id)));
    let mut named: Vec<_> = named.collect::<Result<_, DbFault>>()?;
    named.sort();
    Ok(named)
}

impl Query for ListTimeCards {
    type Answer = TimeCards;
    const FACTS: Facts = Facts {
        name: "list_time_cards",
        path: "/api/v1/time-cards",
        title: "The time cards of a studio",
        description: "How much everyone who works in a studio wrote down in one week, with the classes they give, and every week that waits to be approved.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            day: None,
        }
    }

    fn needs(&self) -> Need {
        sees_all(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TimeCards, Stop> {
        let (studio, cards) = (&self.studio_id, repos.time_cards());
        let today = zone(studio, repos)?.day(ask.now);
        let asked = Week::of(self.day.unwrap_or(today));
        let monday = asked.monday();
        let rows = cards.weeks(studio, monday)?.into_iter();
        let mut rows: BTreeMap<_, _> = rows.map(|row| (row.key.person.clone(), row)).collect();
        let written = cards.written(studio, monday, asked.sunday())?.into_iter();
        let written: BTreeMap<_, _> = written.map(|one| (one.person, one.minutes)).collect();
        let given = classes(studio, asked, repos)?;
        let mut items = Vec::new();
        for (person, id) in people(studio, rows.keys().cloned(), repos)? {
            let row = rows.remove(&id).unwrap_or_else(|| {
                unwritten(WeekKey {
                    studio: studio.clone(),
                    person: id.clone(),
                    monday,
                })
            });
            items.push(TimeCardSum {
                week: week_info(row, repos)?,
                written_minutes: written.get(&id).copied().unwrap_or(0),
                class_minutes: taught(&id, &given),
                limits: cards.limits(studio, &id)?,
                person,
                person_id: id,
            });
        }
        Ok(TimeCards {
            monday,
            today,
            items,
            waiting: cards.waiting(studio)?,
            pay_period: cards.pay_period(studio)?,
        })
    }
}
