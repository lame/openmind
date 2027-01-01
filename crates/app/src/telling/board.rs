//! Emails about tasks and hours, written from what is true when they are sent. `None` where there is
//! nothing to say any more.

use jiff::Timestamp;
use jiff::civil::{Date, Weekday};
use openmind_contract::board::{TaskInfo, TaskLogKind, WeekPlan};
use openmind_core::board::TaskState;
use openmind_core::id::{Id, Person, Studio, Task};
use openmind_core::time_card::{Week, WeekState};
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Effect;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::board::LogRow;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::time_cards::WeekKey;

use super::dates::day as day_text;
use super::letters::Header;
use super::sending::{Recipient, recipient};
use crate::board::emails::{leaders, week_before};
use crate::board::week::{plan, planned_of};
use crate::board::works_with_tasks;
use crate::jobs::fault;
use crate::time_cards::week_facts;
use crate::words::Letter;

/// More of them are only counted.
const LISTED: usize = 15;

/// What an email says: its subject, and its parts.
type Words = (String, Vec<String>);

/// Everything that each of the emails needs.
struct Here<'a> {
    repos: &'a dyn Repos,
    studio: StudioRow,
    to: Recipient,
    now: Timestamp,
}

impl<'a> Here<'a> {
    fn read(
        repos: &'a dyn Repos,
        studio: &Id<Studio>,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<Option<Self>, DbFault> {
        let mut studios = repos.places().studios()?.into_iter();
        let studio = studios.find(|one| one.id == *studio);
        let to = recipient(person, repos)?.filter(|to| to.person == *person);
        Ok(studio.zip(to).map(|(studio, to)| Self {
            repos,
            studio,
            to,
            now,
        }))
    }

    fn header(&self) -> Header<'_> {
        self.to.header(self.now)
    }

    fn say(&self, english: &str, spanish: &str) -> String {
        self.header().say(english, spanish)
    }

    fn day(&self, day: Date) -> String {
        day_text(day, &self.to.locale)
    }

    fn zone(&self) -> &Zone {
        &self.studio.time_zone
    }

    fn tasks(&self) -> Result<Vec<TaskInfo>, DbFault> {
        let week = Week::of(self.zone().day(self.now)).monday();
        let since = self.zone().start_of(week_before(week));
        let since = since.unwrap_or(self.now);
        self.repos.board().tasks(&self.studio.id, since)
    }

    fn name(&self, person: &Id<Person>) -> Result<String, DbFault> {
        let name = self.repos.change_sets().name_of(person.as_str())?;
        Ok(name.unwrap_or_default().trim().to_owned())
    }

    /// Where more than one studio could be meant, its name helps.
    fn message(self, words: Option<Words>) -> Option<OutgoingMessage> {
        let (subject, mut parts) = words?;
        parts.push(self.say(
            "You choose which of these emails you get in Openmind, on the board under This week.",
            "En Openmind eliges cuáles de estos correos recibes: en el tablero, en Esta semana.",
        ));
        let subject = format!("{}: {subject}", self.studio.name);
        let letter: Letter = self.header().letter(subject, &parts);
        Some(self.to.message(letter, None))
    }
}

/// "1 h 30 min".
fn length(minutes: u32) -> String {
    match (
        minutes.checked_div(60).unwrap_or(0),
        minutes.checked_rem(60).unwrap_or(0),
    ) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// A heading and a line for each, or nothing.
fn list(heading: &str, lines: Vec<String>, here: &Here<'_>) -> Option<String> {
    let more = lines.len().saturating_sub(LISTED);
    let mut all = vec![format!("{heading}:")];
    let has_any = !lines.is_empty();
    all.extend(lines.into_iter().take(LISTED).map(|one| format!("- {one}")));
    if more > 0 {
        all.push(here.say(&format!("and {more} more"), &format!("y {more} más")));
    }
    has_any.then(|| all.join("\n"))
}

pub(crate) fn letter(
    repos: &dyn Repos,
    effect: &Effect,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    if let Effect::SendTaskDay {
        studio,
        person,
        day,
    } = effect
    {
        return own_day(repos, (studio, person), *day, now);
    }
    if let Effect::SendTeamWeek {
        studio,
        person,
        monday,
    } = effect
    {
        return team_week(repos, (studio, person), *monday, now);
    }
    if let Effect::TellOfPutOff { task, person, at } = effect {
        return put_off(repos, (task, *at), person, now);
    }
    let Effect::TellOfLongWeek {
        studio,
        worker,
        monday,
        person,
    } = effect
    else {
        return Ok(None);
    };
    let week = WeekKey {
        studio: studio.clone(),
        person: worker.clone(),
        monday: *monday,
    };
    long_week(repos, &week, person, now)
}

fn own_day(
    repos: &dyn Repos,
    (studio, person): (&Id<Studio>, &Id<Person>),
    day: Date,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let works_there = works_with_tasks(studio, person, repos)?;
    let Some(here) = Here::read(repos, studio, person, now)?
        .filter(|here| works_there && here.zone().day(now) == day)
    else {
        return Ok(None);
    };
    if !repos.board_emails().of(person)?.own {
        return Ok(None);
    }
    let tasks = here.tasks()?;
    let own: Vec<_> = planned_of(person, &tasks).collect();
    let words = if day.weekday() == Weekday::Monday {
        own_week(&here, (person, &tasks), &own, day)?
    } else {
        due_today(&here, person, &own, day)?
    };
    Ok(here.message(words))
}

fn titles<'a>(tasks: impl Iterator<Item = &'a &'a TaskInfo>) -> Vec<String> {
    tasks
        .map(|task| task.plan.title.as_typed().to_owned())
        .collect()
}

fn due_today(
    here: &Here<'_>,
    person: &Id<Person>,
    own: &[&TaskInfo],
    day: Date,
) -> Result<Option<Words>, DbFault> {
    let due = titles(own.iter().filter(|task| task.plan.due_on == Some(day)));
    let count = due.len();
    let mut parts: Vec<_> = list(&here.say("Due today", "Para hoy"), due, here)
        .into_iter()
        .collect();
    let mut subject = here.say(
        &format!("due today ({count})"),
        &format!("para hoy ({count})"),
    );
    if day.weekday() == Weekday::Friday && still_to_send(here, person, Week::of(day).monday())? {
        parts.push(here.say(
            "Please write down your hours of this week and send them, in Openmind under Hours.",
            "Anota tus horas de esta semana y envíalas, en Openmind en Horas.",
        ));
        if count == 0 {
            subject = here.say("your hours of this week", "tus horas de esta semana");
        }
    }
    Ok((!parts.is_empty()).then_some((subject, parts)))
}

/// Whether hours are expected of this week: some are written down, or a manager said how much the person
/// works.
fn still_to_send(here: &Here<'_>, person: &Id<Person>, monday: Date) -> Result<bool, DbFault> {
    let cards = here.repos.time_cards();
    let key = WeekKey {
        studio: here.studio.id.clone(),
        person: person.clone(),
        monday,
    };
    let row = cards.week(&key)?;
    if row.is_some_and(|row| row.state != WeekState::Open) {
        return Ok(false);
    }
    let limits = cards.limits(&key.studio, person)?;
    let is_expected = limits.usual_minutes.is_some() || limits.most_minutes.is_some();
    Ok(is_expected || !cards.lines(&key)?.is_empty())
}

/// How the week of someone fits, in one line.
fn fits(here: &Here<'_>, plan: &WeekPlan) -> Option<String> {
    let week = plan.weeks.first()?;
    let limit = week.limit_minutes?;
    let all = week
        .task_minutes
        .saturating_add(week.class_minutes)
        .saturating_add(week.written_minutes);
    let (all_text, limit_text) = (length(all), length(limit));
    Some(if all > limit {
        let over = length(all.saturating_sub(limit));
        here.say(
            &format!("{all_text} of {limit_text}, {over} too much"),
            &format!("{all_text} de {limit_text}, {over} de más"),
        )
    } else {
        here.say(
            &format!("{all_text} of {limit_text}"),
            &format!("{all_text} de {limit_text}"),
        )
    })
}

fn own_week(
    here: &Here<'_>,
    (person, tasks): (&Id<Person>, &[TaskInfo]),
    own: &[&TaskInfo],
    monday: Date,
) -> Result<Option<Words>, DbFault> {
    let week = Week::of(monday);
    let plan = plan((&here.studio.id, person), monday, tasks, here.repos).map_err(fault)?;
    let late = titles(
        own.iter()
            .filter(|task| task.plan.due_on.is_some_and(|due| due < monday)),
    );
    let mut due: Vec<_> = own
        .iter()
        .filter_map(|task| Some((task.plan.due_on.filter(|due| week.has(*due))?, task)))
        .collect();
    due.sort_by_key(|(day, _)| *day);
    let due: Vec<_> = due
        .into_iter()
        .map(|(day, task)| format!("{}: {}", here.day(day), task.plan.title))
        .collect();
    let mut parts = Vec::new();
    if let Some(fits) = fits(here, &plan) {
        parts.push(format!(
            "{}: {fits}",
            here.say(
                "Tasks and classes this week",
                "Tareas y clases de esta semana"
            )
        ));
    }
    let has_tasks = !late.is_empty() || !due.is_empty();
    parts.extend(list(
        &here.say("Left from before", "Quedó de antes"),
        late,
        here,
    ));
    parts.extend(list(
        &here.say("Due this week", "Para esta semana"),
        due,
        here,
    ));
    parts.extend(suggested(here, plan.suggestions.len()));
    let owes = still_to_send(here, person, week_before(monday))?;
    if owes {
        let day = here.day(week_before(monday));
        parts.push(here.say(
            &format!("Your hours of the week of {day} are not sent yet. You do that in Openmind, under Hours."),
            &format!("Todavía no enviaste tus horas de la semana del {day}. Se hace en Openmind, en Horas."),
        ));
    }
    let subject = here.say("your week", "tu semana");
    Ok((has_tasks || owes).then_some((subject, parts)))
}

fn suggested(here: &Here<'_>, count: usize) -> Option<String> {
    (count > 0).then(|| {
        here.say(
            &format!("Not everything fits. Openmind suggests another day for some tasks ({count}). You see them on the board, under This week, and nothing moves until you say so."),
            &format!("No cabe todo. Openmind sugiere otro día para algunas tareas ({count}). Las ves en el tablero, en Esta semana, y nada se mueve hasta que tú lo decidas."),
        )
    })
}

fn is_still_theirs(
    repos: &dyn Repos,
    studio: &Id<Studio>,
    person: &Id<Person>,
) -> Result<bool, DbFault> {
    Ok(leaders(studio, repos)?.contains(person) && repos.board_emails().of(person)?.team)
}

fn team_week(
    repos: &dyn Repos,
    (studio, person): (&Id<Studio>, &Id<Person>),
    monday: Date,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let here = Here::read(repos, studio, person, now)?;
    let Some(here) = here.filter(|here| here.zone().day(now) == monday) else {
        return Ok(None);
    };
    if !is_still_theirs(repos, studio, person)? {
        return Ok(None);
    }
    let tasks = here.tasks()?;
    let mut people = Vec::new();
    let mut moves = 0_usize;
    for one in repos.schedule().staff_of(studio)? {
        let plan = plan((studio, &one.person), monday, &tasks, repos).map_err(fault)?;
        moves = moves.saturating_add(plan.suggestions.len());
        if let Some(line) = person_line(&here, &plan) {
            people.push(format!("{}: {line}", here.name(&one.person)?));
        }
    }
    let mut parts: Vec<_> = list(
        &here.say(
            "Tasks and classes this week",
            "Tareas y clases de esta semana",
        ),
        people,
        &here,
    )
    .into_iter()
    .collect();
    parts.extend(suggested(&here, moves));
    parts.extend(waiting(&here, &tasks)?);
    parts.extend(last_week(&here, &tasks, monday));
    let subject = here.say("the week of everyone", "la semana de todos");
    let words = (!parts.is_empty()).then_some((subject, parts));
    Ok(here.message(words))
}

fn person_line(here: &Here<'_>, plan: &WeekPlan) -> Option<String> {
    let week = plan.weeks.first()?;
    if let Some(fits) = fits(here, plan) {
        return Some(fits);
    }
    let all = week.task_minutes.saturating_add(week.class_minutes);
    (all > 0).then(|| length(all))
}

/// What waits for someone who leads.
fn waiting(here: &Here<'_>, tasks: &[TaskInfo]) -> Result<Vec<String>, DbFault> {
    let looks = tasks
        .iter()
        .filter(|task| task.state == TaskState::InReview)
        .map(|task| task.plan.title.as_typed().to_owned())
        .collect();
    let mut hours = Vec::new();
    for week in here.repos.time_cards().waiting(&here.studio.id)? {
        let day = here.day(week.monday);
        hours.push(here.say(
            &format!("{}, week of {day}", week.person),
            &format!("{}, semana del {day}", week.person),
        ));
    }
    let looks = list(
        &here.say("Waiting for a look", "Esperan una revisión"),
        looks,
        here,
    );
    let hours = list(
        &here.say("Hours to approve", "Horas por aprobar"),
        hours,
        here,
    );
    Ok(looks.into_iter().chain(hours).collect())
}

/// What was finished in the week before, and what was left of it.
fn last_week(here: &Here<'_>, tasks: &[TaskInfo], monday: Date) -> Vec<String> {
    let before = Week::of(week_before(monday));
    let is_done = |task: &&TaskInfo| {
        let closed = task.closed_at.map(|at| here.zone().day(at));
        task.state == TaskState::Done && closed.is_some_and(|day| before.has(day))
    };
    let done = tasks.iter().filter(is_done).count();
    let left = tasks
        .iter()
        .filter(|task| matches!(task.state, TaskState::Todo | TaskState::InProgress))
        .filter(|task| task.plan.due_on.is_some_and(|due| due < monday));
    let left = left.map(|task| match &task.person {
        Some(person) => format!("{} ({person})", task.plan.title),
        None => task.plan.title.as_typed().to_owned(),
    });
    let mut parts: Vec<_> = list(
        &here.say("Left from before", "Quedó de antes"),
        left.collect(),
        here,
    )
    .into_iter()
    .collect();
    if done > 0 {
        parts.push(here.say(
            &format!("Finished last week: {done}"),
            &format!("Terminadas la semana pasada: {done}"),
        ));
    }
    parts
}

/// What a line of the log of a task became with the change at this time.
fn became(log: &[LogRow], what: TaskLogKind, at: Timestamp) -> Option<&LogRow> {
    log.iter()
        .find(|line| line.what == what && line.at.as_millisecond() == at.as_millisecond())
}

/// Whether someone moved the task or gave it a day after that.
fn has_moved_since(log: &[LogRow], at: Timestamp) -> bool {
    log.iter().any(|line| {
        line.at.as_millisecond() > at.as_millisecond()
            && matches!(line.what, TaskLogKind::State | TaskLogKind::DueOn)
    })
}

fn put_off(
    repos: &dyn Repos,
    (task, at): (&Id<Task>, Timestamp),
    person: &Id<Person>,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Some(row) = repos.board().task(task)? else {
        return Ok(None);
    };
    let log = repos.board().log(task)?;
    let by = log
        .iter()
        .find(|line| line.at.as_millisecond() == at.as_millisecond())
        .map(|line| &line.by);
    let here = Here::read(repos, &row.studio, person, now)?;
    let (Some(here), Some(by)) = (here, by) else {
        return Ok(None);
    };
    if has_moved_since(&log, at) || !is_still_theirs(repos, &row.studio, person)? {
        return Ok(None);
    }
    let title = &row.info.plan.title;
    let who = here.name(by)?;
    let mut parts = vec![here.say(
        &format!("{who} can't fit this task this week: {title}"),
        &format!("{who} no puede hacer esta tarea esta semana: {title}"),
    )];
    parts.push(where_now(
        &here,
        &row.info,
        became(&log, TaskLogKind::DueOn, at),
    ));
    if let Some(why) = became(&log, TaskLogKind::Comment, at).and_then(|line| line.is_now.as_ref())
    {
        parts.push(format!("{}: {why}", here.say("Why", "Motivo")));
    }
    parts.extend(past_project(&here, &row.info)?);
    let subject = here.say(
        &format!("\"{title}\" does not fit this week"),
        &format!("«{title}» no cabe esta semana"),
    );
    Ok(here.message(Some((subject, parts))))
}

/// From which day to which it went.
fn where_now(here: &Here<'_>, task: &TaskInfo, line: Option<&LogRow>) -> String {
    let was = line.and_then(|line| line.was.as_ref()?.parse().ok());
    let was = was.map(|day: Date| here.day(day));
    let is_now = task.plan.due_on.map_or_else(
        || {
            here.say(
                "It waits in the backlog now, without a day.",
                "Ahora espera en las ideas pendientes, sin fecha.",
            )
        },
        |day| {
            let day = here.day(day);
            here.say(
                &format!("It is due on {day} now."),
                &format!("Ahora es para el {day}."),
            )
        },
    );
    match was {
        Some(was) => here.say(
            &format!("It was due on {was}. {is_now}"),
            &format!("Era para el {was}. {is_now}"),
        ),
        None => is_now,
    }
}

/// A warning if the project of the task ends before it.
fn past_project(here: &Here<'_>, task: &TaskInfo) -> Result<Option<String>, DbFault> {
    let Some(project) = &task.plan.project_id else {
        return Ok(None);
    };
    let project = here.repos.board().project(project)?;
    let Some((name, ends)) =
        project.and_then(|row| Some((row.info.plan.name, row.info.plan.due_on?)))
    else {
        return Ok(None);
    };
    let is_in_time = task.plan.due_on.is_some_and(|due| due <= ends);
    let day = here.day(ends);
    Ok((!is_in_time).then(|| {
        here.say(
            &format!("Its project, {name}, ends on {day}."),
            &format!("Su proyecto, {name}, termina el {day}."),
        )
    }))
}

fn long_week(
    repos: &dyn Repos,
    week: &WeekKey,
    person: &Id<Person>,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let (studio, worker) = (&week.studio, &week.person);
    let Some(here) = Here::read(repos, studio, person, now)? else {
        return Ok(None);
    };
    let (written, classes) = week_facts(studio, worker, Week::of(week.monday), repos)?;
    let all = written.saturating_add(classes);
    let limits = repos.time_cards().limits(studio, worker)?;
    let Some(most) = limits.most_minutes.filter(|_| limits.is_over(all)) else {
        return Ok(None);
    };
    if !is_still_theirs(repos, studio, person)? {
        return Ok(None);
    }
    let who = here.name(worker)?;
    let (all, most) = (length(all), length(u32::from(most)));
    let day = here.day(week.monday);
    let text = here.say(
        &format!("{who} has {all} in the week of {day}, with classes. The most should be {most}."),
        &format!("{who} lleva {all} en la semana del {day}, con sus clases. Lo máximo debería ser {most}."),
    );
    let subject = here.say(
        &format!("a long week for {who}"),
        &format!("una semana larga para {who}"),
    );
    Ok(here.message(Some((subject, vec![text]))))
}
