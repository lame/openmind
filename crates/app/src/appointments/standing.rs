//! The same private session every week. Its sessions are made four weeks ahead, each is booked for
//! the client, and each can be moved or cancelled without touching the others.

use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::{Date, Time};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::standing::{
    EndStandingTime, ListMyStandingTimes, ListStandingTimes, StandingTimeInfo, StandingTimeStarted,
    StandingTimes, StartStandingTime,
};
use openmind_core::access::{ApiScope, Need, Scope};
use openmind_core::booking::{AskedBy, PayWish};
use openmind_core::id::{AppointmentOption, Id};
use openmind_core::schedule::{Days, Rule, SessionState};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::bookings::BookingSource;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::homes::HomeRow;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::schedule::{InStanding, Private, SessionRow};
use openmind_ports::repos::standing::StandingRow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::book::{Taken, at_any_time, begin, session};
use super::option;
use super::times::{Search, StandingNeeds, room_for_standing, rooms_here};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::booking::{Guest, Place, sees_who_comes, works_the_desk};
use crate::family::on_behalf_of;
use crate::form::Form;
use crate::homes::home;
use crate::instructors::shown_instructors;
use crate::places::kept;
use crate::plan::{Setting, clock, setting, slot_on};
use crate::run::require;
use crate::sessions::take_out;

/// How far ahead the sessions are made.
const DAYS_AHEAD: i32 = 28;
/// How far ahead it is told what is in the way.
const DAYS_TOLD: i32 = 120;
const LONGEST_TURN: u8 = 8;
const AT_ONCE: u32 = 5;

fn horizon(today: Date) -> Date {
    today.saturating_add(DAYS_AHEAD.days())
}

fn note(event: &DomainEvent, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.events().add(event, ask.actor, ask.now)
}

/// Whether the client is here, and is nowhere else then.
fn check_client(
    row: &StandingRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let client = repos.directory().get(&row.person)?;
    if client.is_none_or(|person| person.presence != Presence::Active) {
        return Err(ProblemCode::NotFound.into());
    }
    let clash = repos
        .bookings()
        .clash(&row.person, &session.slot, &session.id, ask.now)?;
    let today = repos.company().time_zone()?.day(ask.now);
    let others = StandingNeeds::of_client(&row.person, &row.id, today, repos)?;
    if clash.is_some() || others.meet(&session.slot) {
        return Err(ProblemCode::BookedElsewhere.into());
    }
    Ok(())
}

/// The session of one day, in the usual room, or in another that is free.
fn on_day(
    row: &StandingRow,
    day: Date,
    (option, studio): (&OptionRow, &StudioRow),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SessionRow, Stop> {
    let slot = slot_on(&studio.time_zone, day, row.rule.time, option.minutes)?;
    let home = home(option, row.home.as_ref(), &row.person, (repos, ask))?;
    let planned = |option: &OptionRow| {
        let search = Search {
            option,
            studio,
            with: Some(&row.instructor),
            client: Some(&row.person),
            own: None,
            home: home.as_ref(),
        };
        let taken = Taken {
            slot,
            instructor: row.instructor.clone(),
            room: None,
        };
        let session = session(&search, taken, ask.new_id()?);
        check_client(row, &session, repos, ask)?;
        at_any_time(&search, session, repos, ask.now)
    };
    let usual = row.room.iter().filter(|room| option.rooms.contains(room));
    let usual = OptionRow {
        rooms: usual.cloned().collect(),
        ..option.clone()
    };
    if !usual.rooms.is_empty() {
        match planned(&usual) {
            Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => {}
            found => return found,
        }
    }
    planned(option)
}

/// Books the client in on one day. `None` if it cannot be then.
fn make(
    row: &StandingRow,
    day: Date,
    here: (&OptionRow, &StudioRow),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<()>, Stop> {
    let made = on_day(row, day, here, repos, ask).and_then(|session| {
        Place::of(session.clone(), repos)?.check_ours()?;
        let id = session.id.clone();
        let standing = Some(InStanding {
            id: row.id.clone(),
            day,
        });
        let private = session.private.clone();
        let session = SessionRow {
            private: private.map(|private| Private {
                standing,
                ..private
            }),
            ..session
        };
        let guest = Guest {
            person: &row.person,
            source: BookingSource::Staff,
            by: None,
        };
        let how = (AskedBy::Staff, PayWish::AtDesk);
        let booked = begin(session, &guest, how, repos, ask);
        if matches!(booked, Err(Stop::Refused(_) | Stop::RefusedAndNoted(_))) {
            // All that is known to be in the way was looked at before.
            repos.schedule().remove_session(&id)?;
        }
        booked
    });
    match made {
        Ok(_) => Ok(Some(())),
        Err(Stop::Db(fault)) => Err(fault.into()),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(None),
    }
}

/// Keeps every standing time booked up to the horizon.
/// Whether there is more to do.
pub fn keep(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    let studios = repos.places().studios()?;
    if studios.is_empty() {
        return Ok(false);
    }
    let today = repos.company().time_zone()?.day(ask.now);
    let until = horizon(today);
    let due = repos.standing().standing_to_make(until, AT_ONCE)?;
    for row in &due {
        // First, so that it is not in its own way.
        repos.standing().set_standing_made(&row.id, until)?;
        let option = repos.appointments().option(&row.option)?;
        let studio = studios.iter().find(|studio| studio.id == row.studio);
        let Some((option, studio)) = option.as_ref().zip(studio) else {
            continue;
        };
        // Nothing is made for days that are gone, should this ever have stood still for weeks.
        let after = row.made_until.max(today).saturating_add(1.day());
        for day in row.rule.days_between(after, until) {
            if make(row, day, (option, studio), repos, ask)?.is_none() {
                let standing = row.id.clone();
                note(&DomainEvent::StandingNotMade { standing, day }, repos, ask)?;
            }
        }
    }
    Ok(!due.is_empty())
}

/// The days it is held, once the form has passed.
fn rule(asked: &StartStandingTime, setting: &Setting) -> Result<Rule, Stop> {
    let mut form = Form::default();
    let from: Result<Date, _> = form.read("from", &asked.from);
    let last = setting.today.saturating_add(DAYS_TOLD.days());
    let fits = |day: &Date| *day >= setting.today && *day <= last;
    form.check("from", from.as_ref().map_or(true, fits));
    let time: Result<Time, _> = form.read("time", &asked.time);
    let is_minute = |time: &Time| time.second() == 0 && time.subsec_nanosecond() == 0;
    form.check("time", time.as_ref().map_or(true, is_minute));
    let turn = (1..=LONGEST_TURN).contains(&asked.every_weeks);
    form.check("every_weeks", turn);
    let until = asked.until.as_deref();
    let until: Option<Date> = until.and_then(|day| form.read("until", day).ok());
    let first = from.as_ref().copied().unwrap_or(setting.today);
    form.check("until", until.is_none_or(|until| until >= first));
    form.finish()?;
    let from_on = from?;
    let weekday = from_on.weekday().into();
    Ok(Rule {
        days: Days::of(&[weekday]).map_err(|_| ProblemCode::WrongFields)?,
        every_weeks: asked.every_weeks,
        time: time?,
        from_on,
        until_on: until,
    })
}

impl Command for StartStandingTime {
    type Done = StandingTimeStarted;
    const FACTS: Facts = Facts {
        name: "start_standing_time",
        path: "/api/v1/appointments/standing/start",
        title: "Give a client a standing time",
        description: "Books a client the same private session every week, or every few weeks, four weeks ahead at a time. The first day must be free. The answer names the days on which it cannot be. A visit is taken from a pass when a session can no longer be cancelled for free. Instructors can do it for their own sessions.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            appointment_option_id: Id::example(1),
            instructor_id: Id::example(1),
            person_id: Id::example(1),
            from: "2027-01-05".to_owned(),
            time: "10:00".to_owned(),
            every_weeks: 1,
            until: None,
            client_place_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::AnyOf(vec![
            works_the_desk(&self.studio_id),
            Need::Own(self.instructor_id.clone()),
        ])
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StandingTimeStarted, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let option = option(&self.appointment_option_id, repos)?;
        let rule = rule(self, &setting)?;
        let until = horizon(setting.today);
        let first = rule.from_on;
        let at = self.client_place_id.as_ref();
        let home = home(&option, at, &self.person_id, (repos, ask))?;
        let travel = home.map_or(0, |home| home.travel_minutes);
        let row = StandingRow {
            id: ask.new_id()?,
            option: option.id.clone(),
            person: self.person_id.clone(),
            instructor: self.instructor_id.clone(),
            studio: self.studio_id.clone(),
            room: None,
            home: self.client_place_id.clone(),
            weekday: first.weekday().into(),
            rule,
            minutes: option.minutes,
            around: option.around.with_travel(travel),
            made_until: until,
            version: 1,
        };
        let here = (&option, &setting.studio);
        let found = on_day(&row, first, here, repos, ask)?;
        Place::of(found.clone(), repos)?.check_ours()?;
        if found.slot.starts_at <= ask.now {
            return Err(Refusal::wrong("time").into());
        }
        let row = StandingRow {
            room: found.staging.room,
            ..row
        };
        // Looked up before it is stored, so that it is not in its own way.
        let told = setting.today.saturating_add(DAYS_TOLD.days());
        let after = first.max(until.saturating_add(1.day()));
        let mut later = Vec::new();
        for day in row.rule.days_between(after, told) {
            if !could_be(&row, day, here, repos, ask)? {
                later.push(day);
            }
        }
        repos.standing().add_standing(&row)?;
        let mut not_free = Vec::new();
        let mut sessions = 0_u32;
        for day in row.rule.days_between(first, until) {
            if make(&row, day, here, repos, ask)?.is_some() {
                sessions = sessions.saturating_add(1);
            } else {
                not_free.push(day);
            }
        }
        not_free.extend(later);
        let standing = row.id.clone();
        note(&DomainEvent::StandingStarted { standing }, repos, ask)?;
        Ok(StandingTimeStarted {
            standing_id: row.id,
            sessions,
            not_free,
        })
    }
}

/// Whether nothing is in the way on a day that is not made yet.
fn could_be(
    row: &StandingRow,
    day: Date,
    here: (&OptionRow, &StudioRow),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    match on_day(row, day, here, repos, ask) {
        Ok(_) => Ok(true),
        Err(Stop::Db(fault)) => Err(fault.into()),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(false),
    }
}

/// Days on which a standing time at this place cannot be, looked at again after its way changed.
pub fn not_free_at(home: &HomeRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<Date>, Stop> {
    let today = repos.company().time_zone()?.day(ask.now);
    let told = today.saturating_add(DAYS_TOLD.days());
    let studios = repos.places().studios()?;
    let mut not_free = BTreeSet::new();
    for (row, _) in repos.standing().standing_of(&home.person, today)? {
        let option = repos.appointments().option(&row.option)?;
        let studio = studios.iter().find(|studio| studio.id == row.studio);
        let is_there = row.home.as_ref() == Some(&home.id);
        let Some(here) = option.as_ref().zip(studio).filter(|_| is_there) else {
            continue;
        };
        // For a moment as if all were made, so that it is not in its own way.
        repos.standing().set_standing_made(&row.id, told)?;
        let after = row.made_until.saturating_add(1.day());
        for day in row.rule.days_between(after, told) {
            if !could_be(&row, day, here, repos, ask)? {
                not_free.insert(day);
            }
        }
        repos
            .standing()
            .set_standing_made(&row.id, row.made_until)?;
    }
    Ok(not_free.into_iter().collect())
}

/// One of this studio that still goes on, and that the caller may change.
fn going_on(asked: &EndStandingTime, today: Date, repos: &dyn Repos) -> Result<StandingRow, Stop> {
    let row = repos.standing().standing(&asked.standing_id)?;
    let row = row.filter(|row| row.studio == asked.studio_id);
    let row = row.ok_or(ProblemCode::NotFound)?;
    if row.rule.until_on.is_some_and(|until| until <= today) {
        return Err(ProblemCode::NotOpen.into());
    }
    Ok(row)
}

fn is_ones_own(row: &StandingRow, ask: &Ask<'_>) -> bool {
    ask.person().ok() == Some(&row.instructor)
        || require(ask.actor, &works_the_desk(&row.studio)).is_ok()
}

impl Command for EndStandingTime {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_standing_time",
        path: "/api/v1/appointments/standing/end",
        title: "End a standing time",
        description: "Ends a standing time after a last day. What is booked after it is cancelled at no cost to the client. Instructors can end their own.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            standing_id: Id::example(1),
            last_day: "2027-02-23".to_owned(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.standing().standing(&self.standing_id)?;
        let row = row.filter(|row| row.studio == self.studio_id);
        Ok(About {
            leads: row.map(|row| row.instructor).into_iter().collect(),
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let row = going_on(self, setting.today, repos)?;
        if !is_ones_own(&row, ask) {
            return Err(ProblemCode::NotFound.into());
        }
        let mut form = Form::default();
        let last_day: Result<Date, _> = form.read("last_day", &self.last_day);
        let fits = |day: &Date| {
            *day >= setting.today && row.rule.until_on.is_none_or(|until| *day <= until)
        };
        form.check("last_day", last_day.as_ref().map_or(true, fits));
        form.finish()?;
        let last_day = last_day?;
        let row = StandingRow {
            version: self.version,
            ..row
        };
        kept(repos.standing().end_standing(&row, last_day)?)?;
        let after = last_day.saturating_add(1.day());
        for session in repos.standing().standing_sessions(&row.id, after)? {
            // One that was moved to an earlier day goes too, unless it is over.
            if session.state == SessionState::Open && session.slot.starts_at > ask.now {
                take_out(&session, repos, ask)?;
            }
        }
        note(&DomainEvent::StandingEnded { standing: row.id }, repos, ask)?;
        Ok(Done {})
    }
}

fn info((row, name): (StandingRow, PersonName), studio: &StudioRow) -> StandingTimeInfo {
    StandingTimeInfo {
        standing_id: row.id,
        studio_id: row.studio,
        appointment_option_id: row.option,
        instructor_id: Some(row.instructor),
        person_id: row.person,
        given_name: name.given,
        family_name: name.family,
        client_place_id: row.home,
        weekday: row.weekday,
        time: clock(row.rule.time),
        time_zone: studio.time_zone.name().to_owned(),
        every_weeks: row.rule.every_weeks,
        from: row.rule.from_on,
        until: row.rule.until_on,
        version: row.version,
    }
}

impl Query for ListStandingTimes {
    type Answer = StandingTimes;
    const FACTS: Facts = Facts {
        name: "list_standing_times",
        path: "/api/v1/appointments/standing",
        title: "Standing times",
        description: "The private sessions that clients of a studio have every week, or every few weeks. Instructors see their own.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StandingTimes, Stop> {
        let Setting { studio, today } = setting(&self.studio_id, repos, ask)?;
        let rows = repos.standing().standing_in(&studio.id, today)?;
        let own = rows.into_iter().filter(|(row, _)| is_ones_own(row, ask));
        Ok(StandingTimes {
            items: own.map(|row| info(row, &studio)).collect(),
        })
    }
}

impl Query for ListMyStandingTimes {
    type Answer = StandingTimes;
    const FACTS: Facts = Facts {
        name: "list_my_standing_times",
        path: "/api/v1/me/standing-times",
        title: "My standing times",
        description: "The private sessions that the person who asks, or someone they look after, has every week or every few weeks.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StandingTimes, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let today = repos.company().time_zone()?.day(ask.now);
        let studios = repos.places().studios()?;
        let shown = shown_instructors(repos)?;
        let rows = repos.standing().standing_of(&person, today)?;
        let items = rows.into_iter().filter_map(|row| {
            let studio = studios.iter().find(|studio| studio.id == row.0.studio)?;
            let info = info(row, studio);
            let instructor_id = info.instructor_id.filter(|person| shown.contains(person));
            Some(StandingTimeInfo {
                instructor_id,
                ..info
            })
        });
        Ok(StandingTimes {
            items: items.collect(),
        })
    }
}

/// The rooms of the option changed. Those whose usual room is no longer one of them get another, in
/// their own studio.
pub fn keep_to_rooms(option: &OptionRow, repos: &dyn Repos) -> Result<(), DbFault> {
    let studios = repos.places().studios()?;
    for row in repos.standing().standing_of_option(&option.id)? {
        let stays = row
            .room
            .as_ref()
            .is_some_and(|room| option.rooms.contains(room));
        let studio = studios.iter().find(|studio| studio.id == row.studio);
        let Some(studio) = studio.filter(|_| !stays) else {
            continue;
        };
        let search = Search {
            option,
            studio,
            with: None,
            client: None,
            own: None,
            home: None,
        };
        let rooms = rooms_here(&search, repos)?;
        let room = room_for_standing(&row, (&rooms, &studio.time_zone), repos)?;
        repos.standing().set_standing_room(&row.id, room.as_ref())?;
    }
    Ok(())
}

/// One that goes on still makes sessions of its option.
pub fn check_none(option: &Id<AppointmentOption>, repos: &dyn Repos) -> Result<(), Stop> {
    if !repos.standing().standing_of_option(option)?.is_empty() {
        return Err(ProblemCode::InUse.into());
    }
    Ok(())
}
