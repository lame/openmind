//! Times in which a person works on their tasks, in a calendar that we make in their own account.
//!
//! They go around what the person has in their main calendar, of which we learn only when it is, and
//! around their classes. What the person moves stays where they put it, and what they remove does not
//! come back.

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use openmind_contract::board::TaskInfo;
use openmind_core::board::Priority;
use openmind_core::day_blocks::{Block, Days, Span, Wish, WorkHours, plan};
use openmind_core::id::{Connection, Id, Person, Task};
use openmind_core::schedule::SessionState;
use openmind_core::sign_in::after;
use openmind_core::time_card::{Week, after as days_after};
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::linked::{CalendarEvent, EventThere, OurCalendar, Put};
use openmind_ports::repos::linked::{BlockState, LinkRow, OwnLook, TaskBlock};
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{ServiceFault, Written};

use super::{ConnectedApp, Reached, Standing, Turn, digest};
use crate::board::week::planned_of;
use crate::board::works_with_tasks;
use crate::words::{Language, language};

/// What a person has there can change without us, so it is looked at again after this.
const LOOKS_EVERY: SignedDuration = SignedDuration::from_mins(15);
/// In one turn, so other work never waits long.
const WRITES_AT_ONCE: usize = 10;
/// So long, what was planned counts as done for its task.
const KNOWN_FOR: SignedDuration = SignedDuration::from_hours(24 * 60);
/// The weeks that are planned end sooner than that.
const LOOKS_AHEAD: SignedDuration = SignedDuration::from_hours(24 * 14);
/// A person may have moved something back to before now.
const LOOKS_BACK: SignedDuration = SignedDuration::from_hours(24 * 7);
/// Around what else they do, and around their classes, in minutes.
const AROUND: i64 = 15;
const AROUND_CLASS: i64 = 30;
/// For a task that says nothing of the time it takes.
const UNSAID: i64 = 30;
/// Enough never to clash. An event of the person has another form of id.
const ID_LETTERS: usize = 40;

/// Version 1.
pub struct First;

/// All that we know here of the work of the person.
struct Work {
    zone: Zone,
    hours: WorkHours,
    /// The more urgent first.
    tasks: Vec<TaskInfo>,
    classes: Vec<Span>,
    /// The last day that is planned.
    last: Date,
    /// Of all of it, to see that something changed.
    hash: String,
}

fn person(link: &LinkRow) -> Result<&Id<Person>, DbFault> {
    let column = "person_id";
    link.person.as_ref().ok_or(DbFault::Corrupt { column })
}

const fn rank(priority: Priority) -> u8 {
    match priority {
        Priority::High => 0,
        Priority::Medium => 1,
        Priority::Low => 2,
    }
}

fn hash(
    (hours, tasks, classes, today): (&WorkHours, &[TaskInfo], &[Span], Date),
) -> Result<String, DbFault> {
    let tasks = tasks.iter().map(|task| {
        let plan = &task.plan;
        let time = (task.planned_minutes, task.spent_minutes);
        let days = (plan.starts_on, plan.due_on);
        (&task.task_id, &plan.title, time, days)
    });
    let tasks: Vec<_> = tasks.collect();
    let classes = classes.iter().map(|span| (span.starts_at, span.ends_at));
    let classes: Vec<_> = classes.collect();
    let all = (hours, tasks, classes, today);
    let all = serde_json::to_vec(&all).map_err(|_| DbFault::TooLarge)?;
    Ok(digest(&all))
}

fn read(link: &LinkRow, repos: &dyn Repos, now: Timestamp) -> Result<Work, DbFault> {
    let person = person(link)?;
    let zone = repos.company().time_zone()?;
    let hours = repos.own_calendars().work_hours(person)?;
    let hours = hours.unwrap_or_default();
    let today = zone.day(now);
    // To the end of the next week.
    let last = days_after(Week::of(today).sunday(), 7);
    let mut tasks = Vec::new();
    let mut classes = Vec::new();
    for studio in repos.places().studios()? {
        if !works_with_tasks(&studio.id, person, repos)? {
            continue;
        }
        let all = repos.board().tasks(&studio.id, now)?;
        tasks.extend(planned_of(person, &all).cloned());
        let sessions = repos.schedule().sessions(&studio.id, today, last)?;
        let own = sessions.iter().filter(|session| {
            let is_theirs = session.staging.instructor.as_ref() == Some(person);
            is_theirs && session.state == SessionState::Open
        });
        classes.extend(own.map(|session| Span {
            starts_at: session.slot.starts_at,
            ends_at: session.slot.ends_at,
        }));
    }
    // Those that are as urgent stay in the order that the board has.
    tasks.sort_by_key(|task| {
        let due = task.plan.due_on.unwrap_or(Date::MAX);
        (due, rank(task.plan.priority))
    });
    Ok(Work {
        hash: hash((&hours, &tasks, &classes, today))?,
        zone,
        hours,
        tasks,
        classes,
        last,
    })
}

/// The same for the same time each time, so sending it twice makes one event. One that is known already
/// was moved or removed, and sending it again would undo that, so this takes another.
fn event_id(
    link: &Id<Connection>,
    (task, span): (&Id<Task>, Span),
    known: &BTreeSet<String>,
) -> String {
    let of = |number: usize| {
        let mut id = digest(format!("{link}/{task}/{}/{number}", span.starts_at).as_bytes());
        id.truncate(ID_LETTERS);
        id
    };
    let mut ids = (0..=known.len()).map(of);
    ids.find(|id| !known.contains(id)).unwrap_or_else(|| of(0))
}

/// Whether we gave it this id. A person's own have shorter ones.
fn is_from_us(id: &str) -> bool {
    id.len() == ID_LETTERS && id.chars().all(|letter| letter.is_ascii_hexdigit())
}

/// What we know of a block, brought up to what the calendar has.
fn as_there(block: &TaskBlock, there: &BTreeMap<&str, Span>) -> TaskBlock {
    let mut now = block.clone();
    if block.state == BlockState::Leaving {
        return now;
    }
    match there.get(block.event.as_str()) {
        None => now.state = BlockState::Gone,
        Some(span) if *span != block.span => {
            now.span = *span;
            now.state = BlockState::Theirs;
        }
        // Back again, where it was.
        Some(_) if block.state == BlockState::Gone => now.state = BlockState::Theirs,
        Some(_) => {}
    }
    now
}

/// How much of a task needs no time any more: what the person removed, until the week of that is over,
/// and what was worked. A time that is over counts as worked, until more is written on the time card.
fn settled(task: &TaskInfo, blocks: &[TaskBlock], (zone, now): (&Zone, Timestamp)) -> i64 {
    let monday = Week::of(zone.day(now)).monday();
    let own = blocks.iter().filter(|block| block.task == task.task_id);
    let (mut removed, mut over) = (0_i64, 0_i64);
    for block in own {
        let minutes = block.span.minutes();
        match block.state {
            BlockState::Gone if zone.day(block.span.starts_at) >= monday => {
                removed = removed.saturating_add(minutes);
            }
            BlockState::Ours | BlockState::Theirs if block.span.ends_at <= now => {
                over = over.saturating_add(minutes);
            }
            BlockState::Ours | BlockState::Theirs | BlockState::Gone | BlockState::Leaving => {}
        }
    }
    removed.saturating_add(over.max(task.spent_minutes.into()))
}

fn wish(task: &TaskInfo, work: &Work, blocks: &[TaskBlock], now: Timestamp) -> Wish {
    let start_of = |day: Date| work.zone.start_of(day);
    let planned = task.planned_minutes.map_or(UNSAID, i64::from);
    let done = settled(task, blocks, (&work.zone, now));
    let due = task.plan.due_on.map(|due| due.max(work.zone.day(now)));
    Wish {
        task: task.task_id.clone(),
        minutes: planned.saturating_sub(done).max(0),
        from: task.plan.starts_on.and_then(start_of).unwrap_or(now),
        until: due
            .and_then(|due| start_of(days_after(due, 1)))
            .unwrap_or(Timestamp::MAX),
    }
}

/// One thing to do there.
enum Step {
    Put(TaskBlock),
    TakeOut(String),
}

/// What the account says now.
struct There {
    busy: Vec<Span>,
    events: Vec<EventThere>,
}

/// What is in our calendar, sorted by whose it is.
struct Sorted {
    /// What we know, brought up to what is there.
    blocks: Vec<TaskBlock>,
    /// Ours, but we do not know it: its answer was lost, or the database was brought back.
    lost: Vec<String>,
    /// What the person added.
    own: Vec<Span>,
}

/// Before the first look that was finished, also after the database was brought back, what is missing
/// was not removed by the person. It goes from here too, and is planned anew.
fn forget_missing(known: &mut [TaskBlock], there: &There, now: Timestamp) {
    for block in known {
        let is_there = there.events.iter().any(|one| one.id == block.event);
        if !is_there && block.state != BlockState::Gone && block.span.ends_at > now {
            block.state = BlockState::Leaving;
        }
    }
}

fn sorted(known: &[TaskBlock], events: &[EventThere], now: Timestamp) -> Sorted {
    let spans = events.iter().map(|one| (one.id.as_str(), one.span));
    let spans: BTreeMap<&str, Span> = spans.collect();
    let was_read = |block: &TaskBlock| block.span.ends_at > after(now, -LOOKS_BACK);
    let blocks = known.iter().map(|block| {
        if was_read(block) {
            as_there(block, &spans)
        } else {
            block.clone()
        }
    });
    let ids: BTreeSet<&str> = known.iter().map(|block| block.event.as_str()).collect();
    let unknown = events.iter().filter(|one| !ids.contains(one.id.as_str()));
    let (lost, own): (Vec<_>, Vec<_>) = unknown.partition(|one| is_from_us(&one.id));
    Sorted {
        blocks: blocks.collect(),
        lost: lost.into_iter().map(|one| one.id.clone()).collect(),
        own: own.into_iter().map(|one| one.span).collect(),
    }
}

/// The blocks as they should be from now on.
fn wanted(work: &Work, found: &Sorted, busy: &[Span], now: Timestamp) -> Vec<Block> {
    let mut days = Days::new(&work.hours, &work.zone, now, work.last);
    let own = found.own.iter().chain(busy);
    let own = own.map(|span| span.wider(AROUND));
    let classes = work.classes.iter().map(|span| span.wider(AROUND_CLASS));
    days.taken = own.chain(classes).collect();
    let tasks = work.tasks.iter();
    let wishes: Vec<Wish> = tasks
        .map(|task| wish(task, work, &found.blocks, now))
        .collect();
    let is_wished = |task: &Id<Task>| wishes.iter().any(|wish| wish.task == *task);
    let stands = ahead(&found.blocks, now).filter(|block| is_wished(&block.task));
    let stands: Vec<Block> = stands
        .map(|block| Block {
            task: block.task.clone(),
            span: block.span,
            is_fixed: block.state == BlockState::Theirs,
        })
        .collect();
    plan(&days, &wishes, &stands)
}

/// Those that are there and not over yet.
fn ahead(blocks: &[TaskBlock], now: Timestamp) -> impl Iterator<Item = &TaskBlock> {
    let is_ahead = move |block: &&TaskBlock| {
        matches!(block.state, BlockState::Ours | BlockState::Theirs) && block.span.ends_at > now
    };
    blocks.iter().filter(is_ahead)
}

fn is_for(block: &TaskBlock, wanted: &Block) -> bool {
    block.task == wanted.task && block.span == wanted.span
}

/// What to keep here before anything is sent, and what to send.
fn compare(
    link: &Id<Connection>,
    work: &Work,
    known: &[TaskBlock],
    there: &There,
    now: Timestamp,
) -> (Vec<TaskBlock>, Vec<Step>) {
    let mut found = sorted(known, &there.events, now);
    let wanted = wanted(work, &found, &there.busy, now);
    // Written down before it goes. If the answer is lost, it must not seem that the person removed it.
    for block in &mut found.blocks {
        let is_ahead = ahead(std::slice::from_ref(block), now).next().is_some();
        if is_ahead && !wanted.iter().any(|one| is_for(block, one)) {
            block.state = BlockState::Leaving;
        }
    }
    let leaves = found.blocks.iter();
    let leaves = leaves.filter(|block| block.state == BlockState::Leaving);
    let leaves = leaves.map(|block| block.event.clone());
    let out = found.lost.iter().cloned().chain(leaves);
    let mut steps: Vec<Step> = out.map(Step::TakeOut).collect();
    let mut ids: BTreeSet<String> = known.iter().map(|block| block.event.clone()).collect();
    ids.extend(there.events.iter().map(|one| one.id.clone()));
    for one in &wanted {
        let task = work.tasks.iter().find(|task| task.task_id == one.task);
        let title = task.map(|task| task.plan.title.clone()).unwrap_or_default();
        let has = ahead(&found.blocks, now).find(|block| is_for(block, one));
        let block = has.cloned().unwrap_or_else(|| TaskBlock {
            event: event_id(link, (&one.task, one.span), &ids),
            task: one.task.clone(),
            title: String::new(),
            span: one.span,
            state: BlockState::Ours,
        });
        if block.title != title.as_typed() {
            steps.push(Step::Put(TaskBlock {
                title: title.into_typed(),
                ..block
            }));
        }
    }
    let changed = found.blocks.iter().zip(known);
    let changed = changed.filter(|(now, was)| now != was);
    (changed.map(|(now, _)| now.clone()).collect(), steps)
}

type Change<'a> = dyn Fn(&dyn Repos) -> Result<(), DbFault> + 'a;

fn keep(turn: &Turn<'_>, change: &Change<'_>) -> Result<(), DbFault> {
    turn.store.change(&mut |repos| {
        change(repos)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// Whether the calendar is still there.
async fn take(
    step: Step,
    (calendar, zone): (OurCalendar<'_>, &Zone),
    turn: &Turn<'_>,
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let id = &turn.link.id;
    let door = turn.apps.own_calendar();
    let mut block = match step {
        Step::Put(block) => block,
        Step::TakeOut(event) => {
            return match door.remove(calendar, &event).await {
                Written::Done(()) => {
                    keep(turn, &|repos| {
                        repos.own_calendars().drop_task_block(id, &event)
                    })?;
                    Ok(Ok(Put::Done))
                }
                Written::Maybe(fault) | Written::Not(fault) => Ok(Err(fault)),
            };
        }
    };
    let event = CalendarEvent {
        id: block.event.clone(),
        title: block.title.clone(),
        place: String::new(),
        starts_at: block.span.starts_at,
        ends_at: block.span.ends_at,
        time_zone: zone.name().to_owned(),
    };
    match door.put(calendar, &event).await {
        Written::Done(Put::Done) => {}
        Written::Done(Put::PlaceGone) => return Ok(Ok(Put::PlaceGone)),
        // Something in this one task. It must not keep the others waiting, nor be sent forever.
        Written::Not(fault) if fault.status == Some(400) => block.state = BlockState::Gone,
        Written::Maybe(fault) | Written::Not(fault) => return Ok(Err(fault)),
    }
    keep(turn, &|repos| {
        repos.own_calendars().put_task_block(id, &block)
    })?;
    Ok(Ok(Put::Done))
}

/// Reads the account. `None` if our calendar is gone.
async fn look(
    turn: &Turn<'_>,
    calendar: OurCalendar<'_>,
    now: Timestamp,
) -> Result<Option<There>, ServiceFault> {
    let times = turn.apps.own_times();
    let ahead = Span {
        starts_at: now,
        ends_at: after(now, LOOKS_AHEAD),
    };
    let around = Span {
        starts_at: after(now, -LOOKS_BACK),
        ends_at: after(now, KNOWN_FOR),
    };
    let Some(events) = times.events(calendar, around).await? else {
        return Ok(None);
    };
    Ok(Some(There {
        busy: times.busy(turn.access, ahead).await?,
        events,
    }))
}

#[async_trait(?Send)]
impl ConnectedApp for First {
    fn standing(
        &self,
        link: &LinkRow,
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<Standing, DbFault> {
        let last = repos.own_calendars().own_look(&link.id)?;
        let is_new = |last: &OwnLook| after(last.at, LOOKS_EVERY) > now;
        let Some(last) = last.filter(|last| link.place.is_some() && is_new(last)) else {
            return Ok(Standing::Behind);
        };
        Ok(if read(link, repos, now)?.hash == last.seen_hash {
            Standing::Level
        } else {
            Standing::Behind
        })
    }

    /// There is no earlier version.
    fn take_over(&self, _: &LinkRow, _: &dyn Repos) -> Result<(), DbFault> {
        Ok(())
    }

    async fn make_place(&self, turn: &Turn<'_>) -> Result<Result<String, ServiceFault>, DbFault> {
        let mut named = None;
        turn.store.look(&mut |repos| {
            let company = repos.company().get()?;
            named = company.zip(Some(repos.company().time_zone()?));
            Ok(())
        })?;
        let (company, zone) = named.ok_or(DbFault::Corrupt { column: "company" })?;
        let name = match language(&company.default_locale) {
            Language::English => format!("Tasks, {}", company.name),
            Language::Spanish => format!("Tareas, {}", company.name),
        };
        let door = turn.apps.own_calendar();
        Ok(match door.make(turn.access, &name, zone.name()).await {
            Written::Done(id) => Ok(id),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        })
    }

    async fn catch_up(
        &self,
        turn: &Turn<'_>,
        place: &str,
    ) -> Result<Result<Reached, ServiceFault>, DbFault> {
        let now = turn.clock.now();
        let id = &turn.link.id;
        let calendar = OurCalendar {
            access: turn.access,
            id: place,
        };
        let there = match look(turn, calendar, now).await {
            Ok(Some(there)) => there,
            Ok(None) => return Ok(Ok(Reached::PlaceGone)),
            Err(fault) => return Ok(Err(fault)),
        };
        let mut found = None;
        turn.store.look(&mut |repos| {
            let work = read(turn.link, repos, now)?;
            let own = repos.own_calendars();
            let mut known = own.task_blocks(id)?;
            if own.own_look(id)?.is_none() {
                forget_missing(&mut known, &there, now);
            }
            found = Some((compare(id, &work, &known, &there, now), work));
            Ok(())
        })?;
        let ((changed, steps), work) = found.ok_or(DbFault::Unavailable)?;
        keep(turn, &|repos| {
            let mut changed = changed.iter();
            changed.try_for_each(|block| repos.own_calendars().put_task_block(id, block))
        })?;
        let is_all = steps.len() <= WRITES_AT_ONCE;
        for step in steps.into_iter().take(WRITES_AT_ONCE) {
            if turn.clock.now() > turn.until {
                return Ok(Ok(Reached::Some));
            }
            match take(step, (calendar, &work.zone), turn).await? {
                Ok(Put::Done) => {}
                Ok(Put::PlaceGone) => return Ok(Ok(Reached::PlaceGone)),
                Err(fault) => return Ok(Err(fault)),
            }
        }
        if !is_all {
            return Ok(Ok(Reached::Some));
        }
        let look = OwnLook {
            at: now,
            seen_hash: work.hash,
        };
        keep(turn, &|repos| {
            let own = repos.own_calendars();
            own.forget_task_blocks(id, after(now, -KNOWN_FOR))?;
            own.keep_own_look(id, &look)
        })?;
        Ok(Ok(Reached::All))
    }

    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault> {
        repos.own_calendars().forget_own_calendar(link)
    }
}
