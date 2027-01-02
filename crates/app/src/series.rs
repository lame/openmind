//! Plans what repeats. The sessions of a series are made some months ahead, and more follow as time
//! goes on.

use jiff::ToSpan;
use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::schedule::{
    ChangeSeries, CreateSeries, EndSeries, GetSeriesReach, Plan, Repeats, SeriesCreated,
    SeriesReach,
};
use openmind_contract::typed::Typed;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Series, Service, Studio};
use openmind_core::schedule::{Changed, Day, Days, Rule, SessionState};
use openmind_core::zone::Zone;
use openmind_ports::repos::schedule::{InSeries, SeriesRow, SessionRow, Staging};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::appointments::times::{DAYS_TO_MEET, StandingNeeds};
use crate::booking::waitlist;
use crate::form::Form;
use crate::places::kept;
use crate::plan::{
    Setting, check_free_for_class, check_standing, edits, example_plan, read_plan, setting, slot_on,
};
use crate::sessions::take_out;
use crate::substitutes::follow;
use crate::telling::of_session;

/// How far ahead the sessions are made.
const DAYS_AHEAD: i32 = 120;
/// Over a year, so both clock changes of a year are in it.
const DAYS_CHECKED: i32 = 400;

pub fn horizon(today: Date) -> Date {
    today.saturating_add(DAYS_AHEAD.days())
}

/// The series as it is, and how far its days move.
struct Changing<'a> {
    series: &'a SeriesRow,
    shift_days: i32,
}

/// What a person says about a series.
struct Said<'a> {
    from: &'a Typed<Date>,
    /// The first day it can start.
    earliest: Date,
    repeats: &'a Repeats,
    plan: &'a Plan,
    service: &'a Id<Service>,
    /// Set when a series changes and its days may move.
    changing: Option<Changing<'a>>,
}

/// The series as it was described, and the day that the request named.
struct SeriesRead {
    series: SeriesRow,
    from: Date,
}

/// Where the new rule of a series that moves begins, and up to when it is made.
struct Moved {
    from_on: Date,
    made_until: Date,
}

fn first_held(rule: &Rule, from: Date) -> Option<Date> {
    let last = from.saturating_add(DAYS_CHECKED.days());
    let last = rule.until_on.map_or(last, |until| until.min(last));
    rule.days_between(from, last).into_iter().next()
}

/// Checks that every old day finds its moved day, and gives where the new rule begins.
fn read_shift(
    form: &mut Form,
    said: &Said<'_>,
    (from, days, until): (Date, Option<Days>, Option<Date>),
) -> Result<Option<Moved>, ProblemCode> {
    let Some(changing) = &said.changing else {
        return Ok(None);
    };
    let by = changing.shift_days;
    let fits = (-6..=6).contains(&by);
    form.check("shift_days", fits);
    if !fits || by == 0 {
        return Ok(None);
    }
    let old = &changing.series;
    let expected = old.rule.days.shifted(by);
    if let Some(days) = days {
        form.check("repeats.days", days == expected);
    }
    let Some(first) = first_held(&old.rule, from) else {
        return Err(ProblemCode::NotOpen);
    };
    let from_on = first.saturating_add(by.days());
    form.check("from", from < said.earliest || from_on >= said.earliest);
    let moved_rule = Rule {
        days: expected,
        every_weeks: said.repeats.every_weeks.get(),
        time: old.rule.time,
        from_on,
        until_on: until,
    };
    let lost = old.rule.first_lost(&moved_rule, (from, old.made_until), by);
    if let Some(day) = lost {
        let field = if until.is_some_and(|until| day > until) {
            "repeats.until"
        } else {
            "shift_days"
        };
        form.check(field, false);
    }
    let made_until = old.made_until.saturating_add(by.days());
    Ok(Some(Moved {
        from_on,
        made_until,
    }))
}

/// The series as it was described, not kept yet.
fn read(
    said: &Said<'_>,
    setting: &Setting,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SeriesRead, Stop> {
    let (studio, repeats) = (&setting.studio, said.repeats);
    let mut form = Form::default();
    let from: Date = form.take("from", said.from).unwrap_or(said.earliest);
    form.check("from", from >= said.earliest);
    let days = Days::of(&repeats.days).ok();
    form.check("repeats.days", days.is_some());
    let until = form.take("repeats.until", &repeats.until).ok().flatten();
    let planned = read_plan(&mut form, said.plan, said.service, &studio.id, repos)?;
    let moved = read_shift(&mut form, said, (from, days, until));
    form.finish()?;
    let moved = moved?;
    let (from_on, made_until) = match &moved {
        Some(moved) => (moved.from_on, horizon(setting.today).max(moved.made_until)),
        None => (from, horizon(setting.today)),
    };
    let row = SeriesRow {
        id: ask.new_id()?,
        service: said.service.clone(),
        studio: studio.id.clone(),
        rule: Rule {
            days: days.ok_or(ProblemCode::WrongFields)?,
            every_weeks: repeats.every_weeks.get(),
            time: planned.time,
            from_on,
            until_on: until,
        },
        minutes: planned.minutes,
        staging: planned.staging,
        made_until,
        version: 1,
    };
    check_days(&row, &studio.time_zone)?;
    Ok(SeriesRead { series: row, from })
}

/// It is held at least once, and never at a time that the clocks skip or show twice.
fn check_days(row: &SeriesRow, zone: &Zone) -> Result<(), Refusal> {
    let from = row.rule.from_on;
    let last = from.saturating_add(DAYS_CHECKED.days());
    let days = row.rule.days_between(from, last);
    let mut form = Form::default();
    form.check("repeats.until", !days.is_empty());
    form.finish()?;
    for day in days {
        slot_on(zone, day, row.rule.time, row.minutes)?;
    }
    Ok(())
}

/// The session of a series on one of its days.
pub fn on_day(
    series: &SeriesRow,
    day: Date,
    zone: &Zone,
    ask: &Ask<'_>,
) -> Result<SessionRow, Stop> {
    Ok(SessionRow {
        id: ask.new_id()?,
        service: series.service.clone(),
        studio: series.studio.clone(),
        course: None,
        in_series: Some(InSeries {
            series: series.id.clone(),
            day,
        }),
        slot: slot_on(zone, day, series.rule.time, series.minutes)?,
        staging: series.staging.clone(),
        private: None,
        state: SessionState::Open,
        changed: Changed::default(),
        cancelled_reason: None,
        version: 1,
    })
}

/// The days up to the horizon that the series still needs.
fn days_to_make(series: &SeriesRow) -> Vec<Date> {
    let rule = &series.rule;
    rule.days_between(rule.from_on, series.made_until)
}

fn made(
    series: &SeriesRow,
    zone: &Zone,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SeriesCreated, Stop> {
    repos.schedule().add_series(series)?;
    let mut sessions = 0_u32;
    for day in days_to_make(series) {
        let session = on_day(series, day, zone, ask)?;
        if session.slot.ends_at > ask.now {
            check_free_for_class(&session, None, repos, ask.now)?;
            repos.schedule().add_session(&session)?;
            sessions = sessions.saturating_add(1);
        }
    }
    check_later(series, None, zone, repos, ask)?;
    Ok(SeriesCreated {
        series_id: series.id.clone(),
        sessions,
    })
}

fn note(event: &DomainEvent, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    Ok(repos.events().add(event, ask.actor, ask.now)?)
}

fn example_repeats() -> Repeats {
    Repeats {
        days: vec![Day::Tuesday, Day::Thursday],
        every_weeks: 1.into(),
        until: None,
    }
}

impl Command for CreateSeries {
    type Done = SeriesCreated;
    const FACTS: Facts = Facts {
        name: "create_series",
        path: "/api/v1/series/create",
        title: "Plan what repeats",
        description: "Plans something for certain days of the week. It is refused if its room or instructor is taken on any day of the next four months, or if it would ever meet a client's standing time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            service_id: Id::example(1),
            from: "2027-01-05".into(),
            repeats: example_repeats(),
            plan: example_plan(),
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SeriesCreated, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let said = Said {
            from: &self.from,
            earliest: setting.today,
            repeats: &self.repeats,
            plan: &self.plan,
            service: &self.service_id,
            changing: None,
        };
        let read = read(&said, &setting, repos, ask)?;
        let row = read.series;
        let done = made(&row, &setting.studio.time_zone, repos, ask)?;
        note(&DomainEvent::SeriesStarted { series: row.id }, repos, ask)?;
        Ok(done)
    }
}

/// One of this studio that still goes on after a day.
fn going_on(
    id: &Id<Series>,
    (studio, day): (&Id<Studio>, Date),
    repos: &dyn Repos,
) -> Result<SeriesRow, Stop> {
    let row = repos.schedule().series(id)?;
    let row = row
        .filter(|row| row.studio == *studio)
        .ok_or(ProblemCode::NotFound)?;
    let ended = row.rule.until_on.is_some_and(|until| until <= day);
    if ended {
        return Err(ProblemCode::NotOpen.into());
    }
    Ok(row)
}

fn is_coming(row: &SessionRow) -> bool {
    matches!(row.state, SessionState::Draft | SessionState::Open)
}

/// The session `old` as the series now has it, but for what a person changed.
fn renewed(old: SessionRow, new: SessionRow) -> SessionRow {
    if !is_coming(&old) {
        // It only moves over, so that the day is not planned again.
        return SessionRow {
            in_series: new.in_series,
            ..old
        };
    }
    let is_own = |what| old.changed.has(what);
    let places = if is_own(Changed::PLACES) {
        &old.staging
    } else {
        &new.staging
    };
    let staging = Staging {
        capacity: places.capacity,
        online_capacity: places.online_capacity,
        room: if is_own(Changed::ROOM) {
            old.staging.room.clone()
        } else {
            new.staging.room
        },
        instructor: if is_own(Changed::INSTRUCTOR) {
            old.staging.instructor.clone()
        } else {
            new.staging.instructor
        },
    };
    SessionRow {
        slot: if is_own(Changed::TIME) {
            old.slot
        } else {
            new.slot
        },
        in_series: new.in_series,
        staging,
        ..old
    }
}

/// The new day of a session that was planned, when its series moves by this many days.
fn moved_day(row: &SessionRow, by: i32) -> Option<Date> {
    let place = row.in_series.as_ref()?;
    Some(place.day.saturating_add(by.days()))
}

/// Splits what is planned into what stays on a day of the new series, and what does not.
fn sorted(rows: Vec<SessionRow>, days: &[Date], by: i32) -> (Vec<SessionRow>, Vec<SessionRow>) {
    let has_day = |row: &SessionRow| moved_day(row, by).is_some_and(|day| days.contains(&day));
    rows.into_iter().partition(has_day)
}

/// Gives the days of `new` to the sessions that were planned, and plans the others.
fn replan(
    planned: Vec<SessionRow>,
    (new, was, by): (&SeriesRow, &SeriesRow, i32),
    zone: &Zone,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let days = days_to_make(new);
    let (mut staying, leaving) = sorted(planned, &days, by);
    for row in leaving.iter().filter(|row| is_coming(row)) {
        take_out(row, repos, ask)?;
    }
    // First all let go, so that none is in the way of another that moves.
    for row in staying.iter().filter(|row| is_coming(row)) {
        repos.schedule().release(&row.id)?;
    }
    for day in days {
        let session = on_day(new, day, zone, ask)?;
        let own = |row: &SessionRow| moved_day(row, by) == Some(day);
        let old = staying
            .iter()
            .position(own)
            .map(|at| staying.swap_remove(at));
        if let Some(old) = old {
            put(&old, session, repos, ask)?;
        } else {
            let before = before(was, day, zone, ask)?;
            check_free_for_class(&session, before.as_ref(), repos, ask.now)?;
            repos.schedule().add_session(&session)?;
        }
    }
    check_later(new, Some(was), zone, repos, ask)
}

/// What the series had on a day before it changed, also if that was not made yet.
fn before(
    was: &SeriesRow,
    day: Date,
    zone: &Zone,
    ask: &Ask<'_>,
) -> Result<Option<SessionRow>, Stop> {
    if was.rule.days_between(day, day).is_empty() {
        return Ok(None);
    }
    on_day(was, day, zone, ask).map(Some)
}

/// On the days that are made later it must not meet a standing time either, because the series is made
/// further ahead and would always win. What it `was` going to have, it keeps.
fn check_later(
    series: &SeriesRow,
    was: Option<&SeriesRow>,
    zone: &Zone,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let first = series.made_until.saturating_add(1.day());
    let first = first.max(series.rule.from_on);
    let last = first.saturating_add(DAYS_TO_MEET.days());
    let needs = StandingNeeds::of_staging(&series.staging, last, repos)?;
    if needs.is_empty() {
        return Ok(());
    }
    for day in series.rule.days_between(first, last) {
        let session = on_day(series, day, zone, ask)?;
        let before = was.map(|was| before(was, day, zone, ask)).transpose()?;
        check_standing(&session, before.flatten().as_ref(), &needs)?;
    }
    Ok(())
}

fn put(old: &SessionRow, new: SessionRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let row = renewed(old.clone(), new);
    if is_coming(&row) {
        check_free_for_class(&row, Some(old), repos, ask.now)?;
    }
    kept(repos.schedule().change_session(&row)?)?;
    waitlist::after_change(&row, repos, ask)?;
    of_session(old, &row, repos, ask)?;
    follow(&old.slot, &row, repos, ask)
}

impl Command for ChangeSeries {
    type Done = SeriesCreated;
    const FACTS: Facts = Facts {
        name: "change_series",
        path: "/api/v1/series/change",
        title: "Change what repeats",
        description: "Changes a series from a day on. It goes on as a new series. A booked time that has no day in it is cancelled, and the visit is given back. What was changed on a single time by hand stays. With `shift_days`, booked times move along.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            series_id: Id::example(1),
            from: "2027-02-02".into(),
            repeats: example_repeats(),
            plan: example_plan(),
            shift_days: 0,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SeriesCreated, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let tomorrow = setting.today.saturating_add(1.day());
        let old = going_on(&self.series_id, (&self.studio_id, setting.today), repos)?;
        let said = Said {
            from: &self.from,
            earliest: tomorrow,
            repeats: &self.repeats,
            plan: &self.plan,
            service: &old.service,
            changing: Some(Changing {
                series: &old,
                shift_days: self.shift_days,
            }),
        };
        let read = read(&said, &setting, repos, ask)?;
        let from = read.from;
        let new = read.series;
        let by = self.shift_days;
        if old.rule.until_on.is_some_and(|until| until < from) {
            return Err(ProblemCode::NotOpen.into());
        }
        let planned = repos.schedule().sessions_of(&old.id, from)?;
        let old = SeriesRow {
            version: self.version,
            ..old
        };
        let last_day = from.saturating_sub(1.day());
        let last_day = old
            .rule
            .until_on
            .map_or(last_day, |until| until.min(last_day));
        kept(repos.schedule().end_series(&old, last_day)?)?;
        repos.schedule().add_series(&new)?;
        replan(
            planned,
            (&new, &old, by),
            &setting.studio.time_zone,
            repos,
            ask,
        )?;
        note(&DomainEvent::SeriesEnded { series: old.id }, repos, ask)?;
        let series = new.id.clone();
        note(&DomainEvent::SeriesStarted { series }, repos, ask)?;
        Ok(SeriesCreated {
            sessions: u32::try_from(days_to_make(&new).len()).unwrap_or(u32::MAX),
            series_id: new.id,
        })
    }
}

impl Query for GetSeriesReach {
    type Answer = SeriesReach;
    const FACTS: Facts = Facts {
        name: "get_series_reach",
        path: "/api/v1/series/reach",
        title: "What a change reaches",
        description: "How many times that are planned and not cancelled, places taken in them and people who wait, a change of a series from a day on reaches.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            series_id: Id::example(1),
            from: "2027-02-02".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::ScheduleView,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SeriesReach, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let row = going_on(&self.series_id, (&self.studio_id, setting.today), repos)?;
        let mut form = Form::default();
        let from: Date = form.take("from", &self.from).unwrap_or(setting.today);
        form.check("from", from > setting.today);
        form.finish()?;
        Ok(repos.bookings().series_reach(&row.id, from, ask.now)?)
    }
}

impl Command for EndSeries {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_series",
        path: "/api/v1/series/end",
        title: "End what repeats",
        description: "Takes every time after a last day out of the schedule. One that somebody booked is cancelled, and they get the visit back.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            series_id: Id::example(1),
            last_day: "2027-02-25".into(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let row = going_on(&self.series_id, (&self.studio_id, setting.today), repos)?;
        let mut form = Form::default();
        let last_day: Result<Date, _> = form.take("last_day", &self.last_day);
        let fits = |day: &Date| {
            *day >= setting.today && row.rule.until_on.is_none_or(|until| *day <= until)
        };
        form.check("last_day", last_day.as_ref().map_or(true, fits));
        form.finish()?;
        let last_day = last_day?;
        let row = SeriesRow {
            version: self.version,
            ..row
        };
        kept(repos.schedule().end_series(&row, last_day)?)?;
        let after = last_day.saturating_add(1.day());
        let rows = repos.schedule().sessions_of(&row.id, after)?;
        for session in rows.iter().filter(|session| is_coming(session)) {
            take_out(session, repos, ask)?;
        }
        note(&DomainEvent::SeriesEnded { series: row.id }, repos, ask)?;
        Ok(Done {})
    }
}
