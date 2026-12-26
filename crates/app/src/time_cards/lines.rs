//! Writing time down.

use jiff::civil::Date;
use openmind_contract::board::TaskLogKind;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::time_card::{
    RemoveTimeLine, SaveTimeLine, SendWeek, TimeLinePlan, TimeLineSaved,
};
use openmind_core::access::{ApiScope, Need};
use openmind_core::board::{TaskState, shown_since};
use openmind_core::id::{Id, Person, Studio, Task};
use openmind_core::time_card::{DAY, Week, WeekStep, is_length};
use openmind_core::zone::Zone;
use openmind_ports::repos::board::{TaskMove, TaskRow};
use openmind_ports::repos::time_cards::{LineRow, WeekKey, WeekRow};
use openmind_ports::repos::{DomainEvent, Repos};

use super::{LONGEST_NOTE, classes, key, leads, step, taught, week, whose_card, works_there};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::board::{changes, works, works_in, zone};
use crate::form::Form;
use crate::places::kept;

/// Opens the week for a change: whoever changes a week that was sent has to send it again.
fn write(key: WeekKey, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let row = WeekRow {
        sent_at: None,
        reason: None,
        ..week(key, repos)?
    };
    step(row, WeekStep::Write, repos, ask)
}

/// A line that is still there, of someone whose card the caller may write.
fn line(row: Option<LineRow>, ask: &Ask<'_>) -> Result<LineRow, Stop> {
    let row = row.ok_or(ProblemCode::NotFound)?;
    let need = whose_card(&row.studio, Some(&row.person), leads(&row.studio));
    ask.actor
        .meets(&need)
        .map_err(|_| ProblemCode::NotAllowed)?;
    if row.is_removed {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    Ok(row)
}

/// Whether time can be written for this task: one that is open or was finished not long ago, or the
/// one it was written for before.
fn fits_task(
    task: &TaskRow,
    before: Option<&LineRow>,
    studio: &Id<Studio>,
    zone: &Zone,
    ask: &Ask<'_>,
) -> bool {
    let id = &task.info.task_id;
    let was_it = before.is_some_and(|line| line.plan.task_id.as_ref() == Some(id));
    let since = shown_since(zone.day(ask.now));
    let is_recent = task
        .info
        .closed_at
        .is_none_or(|closed| zone.day(closed) >= since);
    let is_there = task.info.state != TaskState::Cancelled && is_recent;
    task.studio == *studio && (is_there || was_it)
}

/// Who writes for whom, and what was there before.
struct Writing<'a> {
    studio: &'a Id<Studio>,
    person: &'a Id<Person>,
    before: Option<&'a LineRow>,
}

impl Writing<'_> {
    /// Whether the day can still hold these minutes, with what was written in every studio.
    fn fits_day(&self, plan: &TimeLinePlan, repos: &dyn Repos) -> Result<bool, Stop> {
        let written = repos.time_cards().minutes_on(self.person, plan.day)?;
        let gone = self.before.filter(|line| line.plan.day == plan.day);
        let gone = gone.map_or(0, |line| u32::from(line.plan.minutes));
        let then = written
            .saturating_sub(gone)
            .saturating_add(u32::from(plan.minutes));
        Ok(then <= u32::from(DAY))
    }

    /// The plan as it is kept, and its task.
    fn read(
        &self,
        plan: &TimeLinePlan,
        repos: &dyn Repos,
        ask: &Ask<'_>,
    ) -> Result<(TimeLinePlan, Option<TaskRow>), Stop> {
        let zone = zone(self.studio, repos)?;
        let task = plan.task_id.as_ref();
        let task = task.map(|task| repos.board().task(task)).transpose()?;
        let mut form = Form::default();
        let note = form.lines("note", &plan.note, LONGEST_NOTE);
        if plan.task_id.is_none() {
            form.must_be_there("note", &note);
        }
        let stays = |line: &LineRow| Week::of(line.plan.day).has(plan.day);
        let is_over = plan.day <= zone.day(ask.now);
        form.check("day", is_over && self.before.is_none_or(stays));
        let fits = is_length(plan.minutes) && self.fits_day(plan, repos)?;
        form.check("minutes", fits);
        let task = task.flatten();
        let is_there = |task: &TaskRow| fits_task(task, self.before, self.studio, &zone, ask);
        let fits = task.as_ref().map_or(plan.task_id.is_none(), is_there);
        form.check("task_id", fits);
        form.finish()?;
        let plan = TimeLinePlan {
            note,
            ..plan.clone()
        };
        Ok((plan, task))
    }
}

/// Whoever works on a task that waits to be begun has begun it. The board shows new hours at once.
fn begin(task: TaskRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let info = task.info;
    let begins = info.state == TaskState::Todo;
    if begins {
        let to = TaskMove {
            task: &info.task_id,
            state: TaskState::InProgress,
            lane: info.plan.task_lane_id.as_ref(),
            closed_at: None,
            version: info.version,
        };
        kept(repos.board().move_task(&to)?)?;
        repos.board().put(&info.task_id, None)?;
        let states = (
            changes::word(info.state)?,
            changes::word(TaskState::InProgress)?,
        );
        let moved = (TaskLogKind::State, states.0, states.1);
        changes::keep(&info.task_id, vec![moved], repos, ask)?;
    }
    let state = if begins {
        TaskState::InProgress
    } else {
        info.state
    };
    tell(info.task_id, state, repos, ask)
}

fn tell(task: Id<Task>, state: TaskState, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::TaskChanged { task, state };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

/// Takes the line away. What its task took is less after it.
fn take_away(line: &LineRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let by = ask.person()?;
    let was_there = repos.time_cards().remove_line(&line.id, by, ask.now)?;
    was_there
        .then_some(())
        .ok_or(ProblemCode::ChangedMeanwhile)?;
    let Some(task) = &line.plan.task_id else {
        return Ok(());
    };
    let row = repos.board().task(task)?.ok_or(ProblemCode::NotFound)?;
    tell(task.clone(), row.info.state, repos, ask)
}

fn week_of(line: &LineRow) -> WeekKey {
    WeekKey {
        studio: line.studio.clone(),
        person: line.person.clone(),
        monday: Week::of(line.plan.day).monday(),
    }
}

/// The line that is to be replaced, if one is named.
fn replaced(
    asked: &SaveTimeLine,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<LineRow>, Stop> {
    let Some(id) = &asked.time_line_id else {
        return Ok(None);
    };
    let before = line(repos.time_cards().line(id)?, ask)?;
    let person = asked.person_id.as_ref();
    let is_theirs = person.is_none_or(|person| *person == before.person);
    if before.studio != asked.studio_id || !is_theirs {
        return Err(ProblemCode::NotFound.into());
    }
    Ok(Some(before))
}

impl Command for SaveTimeLine {
    type Done = TimeLineSaved;
    const FACTS: Facts = Facts {
        name: "save_time_line",
        path: "/api/v1/time-cards/lines/save",
        title: "Write time down",
        description: "Adds time to a card, for a task or for something else, or replaces what a line says. Not for classes, which count by themselves, and not for the front desk. Time for a task that waits to be begun begins it. A week that was sent has to be sent again after a change.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: None,
            time_line_id: None,
            plan: TimeLinePlan {
                day: Date::constant(2027, 1, 4),
                task_id: None,
                minutes: 45,
                note: "Called the printer about the posters".to_owned(),
            },
        }
    }

    fn needs(&self) -> Need {
        let more = leads(&self.studio_id);
        whose_card(&self.studio_id, self.person_id.as_ref(), more)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TimeLineSaved, Stop> {
        let before = replaced(self, repos, ask)?;
        let named = before.as_ref().map(|line| &line.person);
        let person = match named.or(self.person_id.as_ref()) {
            Some(person) => person,
            None => ask.person()?,
        };
        if before.is_none() && !works_there(&self.studio_id, person, repos)? {
            return Err(ProblemCode::NotFound.into());
        }
        let writing = Writing {
            studio: &self.studio_id,
            person,
            before: before.as_ref(),
        };
        let (plan, task) = writing.read(&self.plan, repos, ask)?;
        let new = LineRow {
            id: ask.new_id()?,
            studio: self.studio_id.clone(),
            person: person.clone(),
            plan,
            // Read from the task when it is shown.
            task: None,
            written_by: ask.person()?.clone(),
            is_removed: false,
        };
        write(week_of(&new), repos, ask)?;
        if let Some(before) = &before {
            take_away(before, repos, ask)?;
        }
        let replaces = before.as_ref().map(|line| &line.id);
        repos.time_cards().add_line(&new, replaces, ask.now)?;
        if let Some(task) = task {
            begin(task, repos, ask)?;
        }
        Ok(TimeLineSaved {
            time_line_id: new.id,
        })
    }
}

impl Command for RemoveTimeLine {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_time_line",
        path: "/api/v1/time-cards/lines/remove",
        title: "Take time off a card",
        description: "Takes a line off a time card. A week that was sent has to be sent again after it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            time_line_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let line = line(repos.time_cards().line(&self.time_line_id)?, ask)?;
        write(week_of(&line), repos, ask)?;
        take_away(&line, repos, ask)?;
        Ok(Done {})
    }
}

/// How long the week is, with the classes.
fn length(key: &WeekKey, repos: &dyn Repos) -> Result<(usize, u32), Stop> {
    let lines = repos.time_cards().lines(key)?;
    let written = lines.iter().map(|line| u32::from(line.plan.minutes));
    let written = written.fold(0, u32::saturating_add);
    let given = classes(&key.studio, Week::of(key.monday), repos)?;
    let all = taught(&key.person, &given).saturating_add(written);
    Ok((lines.len(), all))
}

impl Command for SendWeek {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "send_week",
        path: "/api/v1/time-cards/send",
        title: "Send a week",
        description: "Says that the caller's own week is complete, so that a manager can approve it. A week that is longer than the longest one should be needs a reason, and is never refused for its length.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            monday: Date::constant(2027, 1, 4),
            reason: String::new(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        works_in(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let key = key(&self.studio_id, person, self.monday)?;
        let (lines, minutes) = length(&key, repos)?;
        if lines == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        let limits = repos.time_cards().limits(&self.studio_id, person)?;
        let mut form = Form::default();
        let reason = form.lines("reason", &self.reason, LONGEST_NOTE);
        if limits.is_over(minutes) {
            form.must_be_there("reason", &reason);
        }
        form.finish()?;
        let row = WeekRow {
            reason: Some(reason).filter(|reason| !reason.is_empty()),
            returned_because: None,
            sent_at: Some(ask.now),
            decided_by: None,
            decided_at: None,
            version: self.version,
            ..week(key, repos)?
        };
        step(row, WeekStep::Send, repos, ask)?;
        Ok(Done {})
    }
}
