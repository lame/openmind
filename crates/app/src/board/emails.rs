//! Emails about the board: what of their own is due, and for who leads, how the week of everyone looks.

use std::collections::BTreeSet;

use jiff::civil::{Date, Weekday};
use jiff::{SignedDuration, Timestamp};
use openmind_contract::board::{
    BoardEmailChoice, GetMyBoardEmails, PostponeTask, SetMyBoardEmails,
};
use openmind_contract::me::Done;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::board_emails::BoardEmails;
use openmind_ports::repos::time_cards::WeekKey;

use super::week::planned_of;
use super::{works, works_with_tasks};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::sign_in::may_sign_in;

/// By the clock of the studio. After noon, the emails of a morning help nobody any more.
const MORNING: std::ops::Range<i8> = 7..12;
const LOOKS_EVERY: SignedDuration = SignedDuration::from_hours(1);
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(6);
/// Long enough to take it back.
const PAUSE: SignedDuration = SignedDuration::from_mins(3);
const NEWS_FOR: SignedDuration = SignedDuration::from_hours(3 * 24);

/// Who leads a studio: they may finish any task, and see the hours of everyone. Nobody who is kept
/// out.
pub(crate) fn leaders(
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<BTreeSet<Id<Person>>, DbFault> {
    let at = Scope::Studio(studio.clone());
    let grants = repos.team().grants()?;
    let with = |permission| {
        let may = grants
            .iter()
            .filter(|grant| grant.held.gives(permission, &at));
        may.map(|grant| grant.person.clone())
            .collect::<BTreeSet<_>>()
    };
    let approve = with(Permission::TasksApprove);
    let mut found = BTreeSet::new();
    for person in approve.intersection(&with(Permission::TeamView)) {
        if may_sign_in(person, repos)? {
            found.insert(person.clone());
        }
    }
    Ok(found)
}

/// An effect that is planned once, whatever happens to be asked again.
struct Planned {
    effect: Effect,
    /// The next one waits for the one before.
    lane: String,
    once_key: String,
    run_after: Timestamp,
    helps_for: SignedDuration,
}

fn add(planned: Planned, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let effect = NewEffect {
        id: ask.new_id()?,
        lane: planned.lane,
        once_key: planned.once_key,
        effect: planned.effect,
        merchant: None,
        run_after: planned.run_after,
        give_up_at: after(planned.run_after, planned.helps_for),
    };
    repos.effects().add(&effect, ask.now)
}

/// Who may have something to read about their own work this morning. On Mondays and Fridays that can be
/// anyone, because of their hours. On other days it is who has a task that is due.
fn with_a_day(
    studio: &Id<Studio>,
    day: Date,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<Id<Person>>, DbFault> {
    let staff = repos.schedule().staff_of(studio)?.into_iter();
    let staff = staff.map(|one| one.person);
    let mut with_tasks = Vec::new();
    for person in staff {
        if works_with_tasks(studio, &person, repos)? {
            with_tasks.push(person);
        }
    }
    let mut staff = with_tasks;
    if !matches!(day.weekday(), Weekday::Monday | Weekday::Friday) {
        let mut tasks = repos.board().tasks(studio, now)?;
        tasks.retain(|task| task.plan.due_on == Some(day));
        staff.retain(|person| planned_of(person, &tasks).next().is_some());
    }
    Ok(staff)
}

/// Plans the emails of this morning in each studio. What there is to say is read when they are sent, so
/// some of them come to nothing. Answers when to look again.
pub fn plan(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    for studio in repos.places().studios()? {
        if !MORNING.contains(&studio.time_zone.time(ask.now).hour()) {
            continue;
        }
        let day = studio.time_zone.day(ask.now);
        let morning = |effect, once_key: String| Planned {
            effect,
            lane: String::clone(&once_key),
            once_key,
            run_after: ask.now,
            helps_for: HELPS_FOR,
        };
        for person in with_a_day(&studio.id, day, repos, ask.now)? {
            if repos.board_emails().of(&person)?.own {
                let key = format!("task-day:{}:{person}:{day}", studio.id);
                let effect = Effect::SendTaskDay {
                    studio: studio.id.clone(),
                    person,
                    day,
                };
                add(morning(effect, key), repos, ask)?;
            }
        }
        if day.weekday() == Weekday::Monday {
            for person in hearing(&studio.id, repos)? {
                let key = format!("team-week:{}:{person}:{day}", studio.id);
                let effect = Effect::SendTeamWeek {
                    studio: studio.id.clone(),
                    person,
                    monday: day,
                };
                add(morning(effect, key), repos, ask)?;
            }
        }
    }
    Ok(after(ask.now, LOOKS_EVERY))
}

/// Those who lead and want to hear of it.
fn hearing(studio: &Id<Studio>, repos: &dyn Repos) -> Result<BTreeSet<Id<Person>>, DbFault> {
    let mut found = BTreeSet::new();
    for person in leaders(studio, repos)? {
        if repos.board_emails().of(&person)?.team {
            found.insert(person);
        }
    }
    Ok(found)
}

/// Tells who leads that a task did not fit its week. Someone who leads decides that by themselves.
pub(super) fn tell_put_off(
    asked: &PostponeTask,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let by = ask.person()?;
    if leaders(studio, repos)?.contains(by) {
        return Ok(());
    }
    for person in hearing(studio, repos)? {
        let task = &asked.task_id;
        let once_key = format!("put-off:{task}:{}:{person}", asked.version);
        let planned = Planned {
            lane: once_key.clone(),
            once_key,
            effect: Effect::TellOfPutOff {
                task: task.clone(),
                person,
                at: ask.now,
            },
            run_after: after(ask.now, PAUSE),
            helps_for: NEWS_FOR,
        };
        add(planned, repos, ask)?;
    }
    Ok(())
}

/// Tells who leads that a week is longer than the longest one should be, each time that it gets there.
pub(crate) fn tell_long_week(week: &WeekKey, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let by = ask.person()?;
    for person in hearing(&week.studio, repos)? {
        if person == *by || person == week.person {
            continue;
        }
        let of = (&week.studio, &week.person, week.monday);
        let lane = format!("long-week:{}:{}:{}:{person}", of.0, of.1, of.2);
        // The one that waits reads the hours when it is sent.
        if repos.effects().is_busy(&lane)? {
            continue;
        }
        let planned = Planned {
            once_key: format!("{lane}:{}", ask.now),
            lane,
            effect: Effect::TellOfLongWeek {
                studio: week.studio.clone(),
                worker: week.person.clone(),
                monday: week.monday,
                person,
            },
            run_after: after(ask.now, PAUSE),
            helps_for: NEWS_FOR,
        };
        add(planned, repos, ask)?;
    }
    Ok(())
}

/// The Monday before.
pub(crate) fn week_before(monday: Date) -> Date {
    openmind_core::time_card::after(monday, -7)
}

fn leads_somewhere() -> Need {
    Need::CanSomewhere(Permission::TasksApprove)
}

impl Query for GetMyBoardEmails {
    type Answer = BoardEmailChoice;
    const FACTS: Facts = Facts {
        name: "get_my_board_emails",
        path: "/api/v1/me/board-emails",
        title: "Which emails about tasks I get",
        description: "Whether the person who asks gets emails about their own tasks and hours, and about the week of everyone if they lead a studio.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        works()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoardEmailChoice, Stop> {
        let wants = repos.board_emails().of(ask.person()?)?;
        let leads = ask.actor.meets(&leads_somewhere()).is_ok();
        Ok(BoardEmailChoice {
            own: wants.own,
            team: leads.then_some(wants.team),
        })
    }
}

impl Command for SetMyBoardEmails {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_board_emails",
        path: "/api/v1/me/board-emails/set",
        title: "Choose the emails about tasks",
        description: "Turns the emails about the person's own tasks and hours on or off, and those about the week of everyone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            own: true,
            team: false,
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let wants = BoardEmails {
            own: self.own,
            team: self.team,
        };
        repos.board_emails().set(ask.person()?, wants)?;
        Ok(Done {})
    }
}
