//! The open classes of the next weeks, in a calendar that we make in the studio's Google account.
//!
//! Only what the public schedule shows goes there: never a private session, a client, or how many
//! come.

use std::collections::BTreeMap;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Connection, Id, Person, Room, Session};
use openmind_core::keys::hex;
use openmind_core::locale::Locale;
use openmind_core::schedule::SessionState;
use openmind_core::sign_in::after;
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::linked::{CalendarEvent, OurCalendar, Put};
use openmind_ports::repos::linked::{CalendarLink, LinkRow};
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::services::ServiceRow;
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{FaultKind, ServiceFault, Written};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{ConnectedApp, Reached, Turn};
use crate::telling::visit::{copy_in, instructor_name, room_and_address};
use crate::words::{Language, language};

const AHEAD: SignedDuration = SignedDuration::from_hours(60 * 24);
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// In one turn, so other work never waits long.
const WRITES_AT_ONCE: usize = 10;
/// A turn begins no new write after this. The longest write still ends before its lease does.
const TURN: SignedDuration = SignedDuration::from_secs(15);
/// Google takes ids of up to 1024 letters. So many never clash.
const ID_LETTERS: usize = 40;

/// Version 1.
pub struct First;

/// A class as the calendar should have it.
struct Wanted {
    session: Id<Session>,
    event: CalendarEvent,
    hash: String,
}

/// One thing to do there.
enum Step {
    Put(Box<Wanted>),
    TakeOut(CalendarLink),
}

/// The names that many classes share are looked up once.
struct Names<'a> {
    repos: &'a dyn Repos,
    language: Locale,
    services: Vec<ServiceRow>,
    people: BTreeMap<Id<Person>, Option<String>>,
    places: BTreeMap<(String, Option<Id<Room>>), String>,
}

impl Names<'_> {
    fn title(
        &mut self,
        session: &SessionRow,
        studio: &StudioRow,
    ) -> Result<Option<String>, DbFault> {
        let mut services = self.services.iter();
        let service = services.find(|row| row.id == session.service && row.kind.is_planned());
        let copy = service.and_then(|row| copy_in(&row.copy, &self.language, &studio.locale));
        let Some(copy) = copy else {
            return Ok(None);
        };
        let Some(person) = &session.staging.instructor else {
            return Ok(Some(copy.name.clone()));
        };
        let known = self.people.get(person).cloned();
        let name = if let Some(name) = known {
            name
        } else {
            let name = instructor_name(person, (&self.language, &studio.locale), self.repos)?;
            self.people.insert(person.clone(), name.clone());
            name
        };
        let with = match language(&self.language) {
            Language::English => "with",
            Language::Spanish => "con",
        };
        Ok(Some(match name {
            Some(name) => format!("{} {with} {name}", copy.name),
            None => copy.name.clone(),
        }))
    }

    fn place(&mut self, session: &SessionRow) -> Result<String, DbFault> {
        if session.staging.capacity == 0 && session.staging.online_capacity > 0 {
            return Ok(match language(&self.language) {
                Language::English => "Online".to_owned(),
                Language::Spanish => "En línea".to_owned(),
            });
        }
        let room = session.staging.room.clone();
        let key = (session.studio.as_str().to_owned(), room);
        if let Some(place) = self.places.get(&key) {
            return Ok(place.clone());
        }
        let found = room_and_address((key.1.as_ref(), &session.studio), self.repos)?;
        let parts: Vec<String> = [found.0, found.1].into_iter().flatten().collect();
        let place = parts.join(", ");
        self.places.insert(key, place.clone());
        Ok(place)
    }
}

fn digest(text: &[u8]) -> String {
    let digest: [u8; 32] = Sha256::digest(text).into();
    hex(&digest)
}

/// The same for the same class each time, so sending it twice makes one event.
fn event_id(link: &Id<Connection>, session: &Id<Session>) -> String {
    let mut id = digest(format!("{link}/{session}").as_bytes());
    id.truncate(ID_LETTERS);
    id
}

#[derive(Serialize)]
struct Said<'a>(&'a str, &'a str, Timestamp, Timestamp, &'a str);

fn hash(event: &CalendarEvent) -> Result<String, DbFault> {
    let said = Said(
        &event.title,
        &event.place,
        event.starts_at,
        event.ends_at,
        &event.time_zone,
    );
    let said = serde_json::to_vec(&said).map_err(|_| DbFault::TooLarge)?;
    Ok(digest(&said))
}

fn is_for_all(session: &SessionRow, now: Timestamp) -> bool {
    session.state == SessionState::Open && session.private.is_none() && session.slot.ends_at > now
}

fn wanted(
    link: &Id<Connection>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<Wanted>, DbFault> {
    let Some(company) = repos.company().get()? else {
        return Ok(Vec::new());
    };
    let mut names = Names {
        repos,
        language: company.default_locale,
        services: repos.services().all()?,
        people: BTreeMap::new(),
        places: BTreeMap::new(),
    };
    let mut all = Vec::new();
    let studios = repos.places().studios()?.into_iter();
    for studio in studios.filter(|studio| studio.state == StudioState::Open) {
        // One that began yesterday may still go on.
        let from = now.checked_sub(DAY).unwrap_or(now);
        let days = [from, after(now, AHEAD)].map(|at| studio.time_zone.day(at));
        let [from, to] = days;
        let sessions = repos.schedule().sessions(&studio.id, from, to)?;
        for session in sessions.iter().filter(|session| is_for_all(session, now)) {
            let Some(title) = names.title(session, &studio)? else {
                continue;
            };
            let event = CalendarEvent {
                id: event_id(link, &session.id),
                title,
                place: names.place(session)?,
                starts_at: session.slot.starts_at,
                ends_at: session.slot.ends_at,
                time_zone: studio.time_zone.name().to_owned(),
            };
            all.push(Wanted {
                session: session.id.clone(),
                hash: hash(&event)?,
                event,
            });
        }
    }
    Ok(all)
}

/// What differs, the soonest class first.
fn steps(link: &Id<Connection>, repos: &dyn Repos, now: Timestamp) -> Result<Vec<Step>, DbFault> {
    let there = repos.calendar_links().in_calendar(link, now)?;
    let mut there: BTreeMap<_, _> = there
        .into_iter()
        .map(|link| (link.session.clone(), link))
        .collect();
    let mut puts = Vec::new();
    for wanted in wanted(link, repos, now)? {
        let has = there.remove(&wanted.session);
        if has.is_none_or(|has| has.content_hash != wanted.hash) {
            puts.push(wanted);
        }
    }
    puts.sort_by_key(|wanted| wanted.event.starts_at);
    // What was cancelled misleads people, so it goes first.
    let outs = there.into_values().map(Step::TakeOut);
    let puts = puts.into_iter().map(|wanted| Step::Put(Box::new(wanted)));
    Ok(outs.chain(puts).collect())
}

type Change<'a> = dyn Fn(&dyn Repos) -> Result<(), DbFault> + 'a;

fn keep(turn: &Turn<'_>, change: &Change<'_>) -> Result<(), DbFault> {
    turn.store.change(&mut |repos| {
        change(repos)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// What one step came to. `None` when it is done.
async fn take(
    step: Step,
    calendar: OurCalendar<'_>,
    turn: &Turn<'_>,
) -> Result<Option<Reached>, DbFault> {
    let id = &turn.link.id;
    let google = turn.apps.google_calendar();
    match step {
        Step::TakeOut(link) => match google.remove(calendar, &link.event).await {
            Written::Done(()) => {
                keep(turn, &|repos| {
                    repos.calendar_links().out_of_calendar(id, &link.session)
                })?;
                Ok(None)
            }
            Written::Maybe(fault) | Written::Not(fault) => Ok(Some(Reached::Stopped(fault))),
        },
        Step::Put(wanted) => match google.put(calendar, &wanted.event).await {
            Written::Done(Put::Done) => {
                let link = CalendarLink {
                    session: wanted.session,
                    event: wanted.event.id,
                    content_hash: wanted.hash,
                    ends_at: wanted.event.ends_at,
                };
                keep(turn, &|repos| {
                    repos.calendar_links().put_in_calendar(id, &link)
                })?;
                Ok(None)
            }
            Written::Done(Put::CalendarGone) => Ok(Some(Reached::PlaceGone)),
            Written::Maybe(fault) | Written::Not(fault) => Ok(Some(Reached::Stopped(fault))),
        },
    }
}

#[async_trait(?Send)]
impl ConnectedApp for First {
    fn is_behind(
        &self,
        link: &LinkRow,
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<bool, DbFault> {
        // The calendar appears at once, also in a studio that has no class yet.
        Ok(link.place.is_none() || !steps(&link.id, repos, now)?.is_empty())
    }

    async fn make_place(&self, turn: &Turn<'_>) -> Result<Result<String, ServiceFault>, DbFault> {
        let mut named = None;
        turn.store.look(&mut |repos| {
            let company = repos.company().get()?;
            named = company
                .map(|company| company.name)
                .zip(Some(repos.company().time_zone()?));
            Ok(())
        })?;
        let (name, zone) = named.ok_or(DbFault::Corrupt { column: "company" })?;
        let google = turn.apps.google_calendar();
        Ok(match google.make(turn.access, &name, zone.name()).await {
            Written::Done(id) => Ok(id),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        })
    }

    async fn catch_up(&self, turn: &Turn<'_>, place: &str) -> Result<Reached, DbFault> {
        let begun = turn.clock.now();
        let id = &turn.link.id;
        let mut todo = Vec::new();
        turn.store.look(&mut |repos| {
            todo = steps(id, repos, begun)?;
            Ok(())
        })?;
        let calendar = OurCalendar {
            access: turn.access,
            id: place,
        };
        let is_all = todo.len() <= WRITES_AT_ONCE;
        let mut refused = None;
        for step in todo.into_iter().take(WRITES_AT_ONCE) {
            if turn.clock.now() > after(begun, TURN) {
                return Ok(Reached::Some);
            }
            match take(step, calendar, turn).await? {
                None => {}
                // One class that Google does not take must not keep the others waiting.
                Some(Reached::Stopped(fault)) if fault.kind == FaultKind::Refused => {
                    refused = Some(fault);
                }
                Some(stopped) => return Ok(stopped),
            }
        }
        if let Some(fault) = refused {
            return Ok(Reached::Stopped(fault));
        }
        if !is_all {
            return Ok(Reached::Some);
        }
        keep(turn, &|repos| {
            repos.calendar_links().forget_calendar(id, begun)
        })?;
        Ok(Reached::All)
    }

    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault> {
        repos.calendar_links().forget_calendar(link, Timestamp::MAX)
    }
}
