//! Courses and workshops that people join as a whole: planning them, and what becomes of them.

pub mod joining;
pub mod lists;

use std::collections::BTreeSet;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::courses::{
    AddCourseSession, CancelCourseRun, ChangeCourseRun, CourseRunCreated, CourseSessionAdded,
    CreateCourseRun, OpenCourseRun,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::course::RunState;
use openmind_core::id::{CourseRun, Id, Service, Studio};
use openmind_core::schedule::{Changed, SessionState, Slot};
use openmind_core::service::ServiceKind;
use openmind_ports::database::DbFault;
use openmind_ports::repos::courses::RunRow;
use openmind_ports::repos::schedule::{SessionRow, Staging};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::form::Form;
use crate::places::kept;
use crate::plan::{
    Planned, Setting, check_free_for_class, edits, example_plan, read_plan, setting, slot_on,
};
use crate::sessions::{call_off, take_out};

const MOST_DAYS: usize = 60;

pub fn run_in(id: &Id<CourseRun>, studio: &Id<Studio>, repos: &dyn Repos) -> Result<RunRow, Stop> {
    let run = repos.courses().run(id)?;
    let run = run.filter(|run| run.studio == *studio);
    run.ok_or_else(|| ProblemCode::NotFound.into())
}

/// The same, of one that can still be changed.
fn going_on(id: &Id<CourseRun>, studio: &Id<Studio>, repos: &dyn Repos) -> Result<RunRow, Stop> {
    let run = run_in(id, studio, repos)?;
    if run.state.goes_on() {
        Ok(run)
    } else {
        Err(ProblemCode::NotOpen.into())
    }
}

/// One that ended goes on, because its last session may have been cancelled.
fn reopened(run: RunRow, repos: &dyn Repos) -> Result<RunRow, Stop> {
    if run.state != RunState::Finished {
        return Ok(run);
    }
    let run = RunRow {
        state: RunState::Open,
        ..run
    };
    kept(repos.courses().change_run(&run)?)?;
    Ok(run)
}

/// Its sessions that have yet to begin.
pub fn coming(
    run: &Id<CourseRun>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<SessionRow>, DbFault> {
    let mut rows = repos.schedule().sessions_of_course(run)?;
    rows.retain(|row| {
        matches!(row.state, SessionState::Draft | SessionState::Open) && row.slot.starts_at > now
    });
    Ok(rows)
}

/// How many can take part in the way that those who join do.
pub fn places_of(staging: &Staging) -> u32 {
    if staging.capacity > 0 {
        staging.capacity
    } else {
        staging.online_capacity
    }
}

/// A session of a course has another time. If people could join until it began, they still can,
/// and what they paid for is good for as long after it as before.
pub fn session_moved(
    was: &SessionRow,
    row: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(id) = row.course.as_ref().filter(|_| was.slot != row.slot) else {
        return Ok(());
    };
    let run = repos.courses().run(id)?.ok_or(ProblemCode::NotFound)?;
    joining::lengthen_all(&run.id, row.slot.day, repos, ask)?;
    let (before, after) = (was.slot.starts_at, row.slot.starts_at);
    if run.join_until != before || before == after {
        return Ok(());
    }
    // Also those that have begun: a course that goes on does not open again.
    let rows = repos.schedule().sessions_of_course(&run.id)?.into_iter();
    let others = rows.filter(|one| one.id != row.id && one.state != SessionState::Cancelled);
    let first = others.map(|one| one.slot.starts_at).min();
    let join_until = match first {
        // It was the first one, so the first one still decides.
        Some(first) if before <= first => first.min(after),
        Some(_) | None => after,
    };
    let run = RunRow { join_until, ..run };
    kept(repos.courses().change_run(&run)?)?;
    note(run.id, repos, ask)?;
    Ok(())
}

fn note(run: Id<CourseRun>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::CourseChanged { course: run };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn is_joined_as_a_whole(service: &Id<Service>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let mut services = repos.services().all()?.into_iter();
    Ok(services.any(|one| {
        one.id == *service && matches!(one.kind, ServiceKind::Course | ServiceKind::Workshop)
    }))
}

/// Puts one session of it on the schedule.
fn add(
    run: &RunRow,
    (slot, staging): (Slot, Staging),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SessionRow, Stop> {
    let row = SessionRow {
        id: ask.new_id()?,
        service: run.service.clone(),
        studio: run.studio.clone(),
        in_series: None,
        course: Some(run.id.clone()),
        slot,
        staging,
        private: None,
        state: match run.state {
            RunState::Draft => SessionState::Draft,
            RunState::Open | RunState::Cancelled | RunState::Finished => SessionState::Open,
        },
        changed: Changed::default(),
        cancelled_reason: None,
        version: 1,
    };
    check_free_for_class(&row, None, repos, ask.now)?;
    repos.schedule().add_session(&row)?;
    let session = row.id.clone();
    let event = DomainEvent::SessionPlanned { session };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(row)
}

/// Each of the days, once and by time, with the plan for all of them.
fn read_days(
    wanted: &CreateCourseRun,
    setting: &Setting,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(Vec<Slot>, Staging), Stop> {
    let mut form = Form::default();
    let mut days = BTreeSet::new();
    for day in wanted.days.iter().take(MOST_DAYS) {
        let day: Result<Date, _> = form.take("days", day);
        form.check("days", day.is_ok_and(|day| days.insert(day)));
    }
    form.check("days", (1..=MOST_DAYS).contains(&wanted.days.len()));
    let (service, studio) = (&wanted.service_id, &setting.studio);
    form.check("service_id", is_joined_as_a_whole(service, repos)?);
    let planned = read_plan(&mut form, &wanted.plan, service, &studio.id, repos)?;
    let places = places_of(&planned.staging);
    form.check("places", (1..=places).contains(&wanted.places.get()));
    form.finish()?;
    let Planned {
        time,
        minutes,
        staging,
    } = planned;
    let slots = days.into_iter();
    let slots = slots.map(|day| slot_on(&studio.time_zone, day, time, minutes));
    let slots = slots.collect::<Result<Vec<_>, _>>()?;
    let mut form = Form::default();
    form.check("days", slots.iter().all(|slot| slot.starts_at > ask.now));
    form.finish()?;
    Ok((slots, staging))
}

/// Nobody joins once the last session has begun.
fn check_until(
    until: Timestamp,
    last: Option<Timestamp>,
    after: Timestamp,
) -> Result<Timestamp, Stop> {
    let mut form = Form::default();
    let fits = after < until && last.is_some_and(|last| until <= last);
    form.check("join_until", fits);
    form.finish()?;
    Ok(until)
}

impl Command for CreateCourseRun {
    type Done = CourseRunCreated;
    const FACTS: Facts = Facts {
        name: "create_course_run",
        path: "/api/v1/courses/create",
        title: "Plan a course",
        description: "Plans a course or a workshop with all of its days. People join it as a whole, with a product of the kind `course` that names it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            service_id: Id::example(1),
            days: vec!["2027-01-05".into(), "2027-01-12".into()],
            plan: example_plan(),
            places: 8.into(),
            join_until: None,
            single_visits: false,
            draft: false,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CourseRunCreated, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let (slots, staging) = read_days(self, &setting, repos, ask)?;
        let first = slots.first().map(|slot| slot.starts_at);
        let last = slots.last().map(|slot| slot.starts_at);
        let until = self.join_until.or(first).ok_or(ProblemCode::WrongFields)?;
        let run = RunRow {
            id: ask.new_id()?,
            service: self.service_id.clone(),
            studio: setting.studio.id,
            capacity: self.places.get(),
            join_until: check_until(until, last, ask.now)?,
            drop_in: self.single_visits,
            state: if self.draft {
                RunState::Draft
            } else {
                RunState::Open
            },
            version: 1,
        };
        repos.courses().add_run(&run)?;
        for slot in slots {
            add(&run, (slot, staging.clone()), repos, ask)?;
        }
        let course_run_id = run.id.clone();
        note(run.id, repos, ask)?;
        Ok(CourseRunCreated { course_run_id })
    }
}

impl Command for ChangeCourseRun {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_course_run",
        path: "/api/v1/courses/change",
        title: "Change a course",
        description: "Replaces how many can join, until when, and whether a single session can be booked. Its sessions are changed one by one, with `change_session`.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            course_run_id: Id::example(1),
            places: 8.into(),
            join_until: Timestamp::UNIX_EPOCH,
            single_visits: false,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let run = going_on(&self.course_run_id, &self.studio_id, repos)?;
        let coming = coming(&run.id, repos, ask.now)?;
        let mut form = Form::default();
        let most = coming.iter().map(|row| places_of(&row.staging)).min();
        let joined = repos.courses().enrolled(&run.id)?;
        let least = joined.max(1);
        let fits = self.places.get() >= least && most.is_none_or(|most| self.places.get() <= most);
        form.check("places", fits || self.places.get() == run.capacity);
        form.finish()?;
        let join_until = if self.join_until == run.join_until {
            run.join_until
        } else {
            // Any moment that is over stops it now.
            let last_start = coming.last().map(|row| row.slot.starts_at);
            check_until(self.join_until, last_start, Timestamp::MIN)?
        };
        let row = RunRow {
            capacity: self.places.get(),
            join_until,
            drop_in: self.single_visits,
            version: self.version,
            ..run
        };
        kept(repos.courses().change_run(&row)?)?;
        note(row.id, repos, ask)
    }
}

impl Command for AddCourseSession {
    type Done = CourseSessionAdded;
    const FACTS: Facts = Facts {
        name: "add_course_session",
        path: "/api/v1/courses/sessions/create",
        title: "Add a session to a course",
        description: "Plans one more session of a course, also after its last one, and books everyone who joined it, for nothing. It takes a visit they have left of the course, or gives them one more.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            course_run_id: Id::example(1),
            day: "2027-01-19".into(),
            plan: example_plan(),
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CourseSessionAdded, Stop> {
        let run = run_in(&self.course_run_id, &self.studio_id, repos)?;
        if run.state == RunState::Cancelled {
            return Err(ProblemCode::NotOpen.into());
        }
        let run = reopened(run, repos)?;
        let setting = setting(&self.studio_id, repos, ask)?;
        let mut form = Form::default();
        let day: Result<Date, _> = form.take("day", &self.day);
        let planned = read_plan(&mut form, &self.plan, &run.service, &run.studio, repos)?;
        let places = places_of(&planned.staging);
        form.check("plan.capacity", places >= run.capacity);
        form.finish()?;
        let zone = &setting.studio.time_zone;
        let slot = slot_on(zone, day?, planned.time, planned.minutes)?;
        let mut form = Form::default();
        form.check("day", slot.starts_at > ask.now);
        form.finish()?;
        let row = add(&run, (slot, planned.staging), repos, ask)?;
        let session_id = row.id.clone();
        let (booked, not_booked) = joining::seat_all(&run, &row, repos, ask)?;
        note(run.id, repos, ask)?;
        Ok(CourseSessionAdded {
            session_id,
            booked,
            not_booked,
        })
    }
}

impl Command for OpenCourseRun {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "open_course_run",
        path: "/api/v1/courses/open",
        title: "Show a course",
        description: "Shows a course that was a draft to everyone, with all of its sessions. From then on people can join.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            course_run_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let run = going_on(&self.course_run_id, &self.studio_id, repos)?;
        if run.state == RunState::Open {
            return Ok(Done {});
        }
        for row in repos.schedule().sessions_of_course(&run.id)? {
            if row.state != SessionState::Draft {
                continue;
            }
            let row = SessionRow {
                state: SessionState::Open,
                ..row
            };
            kept(repos.schedule().change_session(&row)?)?;
            let event = DomainEvent::SessionOpened { session: row.id };
            repos.events().add(&event, ask.actor, ask.now)?;
        }
        let run = RunRow {
            state: RunState::Open,
            ..run
        };
        kept(repos.courses().change_run(&run)?)?;
        note(run.id, repos, ask)
    }
}

impl Command for CancelCourseRun {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "cancel_course_run",
        path: "/api/v1/courses/cancel",
        title: "Cancel a course",
        description: "Cancels every session of a course that has yet to begin, and takes everyone out of it. What they paid for those sessions is not paid back by itself: `list_course_people` names the order of each, for a refund.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            course_run_id: Id::example(1),
            reason: String::new().into(),
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let reason = form.words("reason", &self.reason);
        form.finish()?;
        let reason = Some(reason).filter(|reason| !reason.is_empty());
        let run = going_on(&self.course_run_id, &self.studio_id, repos)?;
        for row in coming(&run.id, repos, ask.now)? {
            if row.state == SessionState::Draft {
                take_out(&row, repos, ask)?;
                continue;
            }
            let cancelled_reason = reason.clone();
            let row = SessionRow {
                cancelled_reason,
                ..row
            };
            call_off(row, repos, ask)?;
        }
        for one in repos.courses().joined(&run.id)? {
            joining::end(&run.id, &one.person, repos, ask)?;
        }
        let run = RunRow {
            state: RunState::Cancelled,
            ..run
        };
        kept(repos.courses().change_run(&run)?)?;
        note(run.id, repos, ask)
    }
}
