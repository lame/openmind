//! The open classes of the next weeks, in a calendar that we make in the studio's Google account.
//!
//! Only what the public schedule shows goes there: never a private session, a client, or how many
//! come.

use std::collections::BTreeMap;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Connection, Id, Person, Room, Session, Studio};
use openmind_core::keys::hex;
use openmind_core::locale::Locale;
use openmind_core::merchant::MerchantState;
use openmind_core::schedule::SessionState;
use openmind_core::sign_in::after;
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::linked::{CalendarEvent, OurCalendar, Put};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::linked::{CalendarLink, LinkRow};
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::services::ServiceRow;
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{ServiceFault, Written};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{ConnectedApp, Reached, Standing, Turn};
use crate::lines;
use crate::telling::visit::{copy_in, instructor_name, room_and_address};
use crate::words::{Language, language};

const AHEAD: SignedDuration = SignedDuration::from_hours(60 * 24);
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// In one turn, so other work never waits long.
const WRITES_AT_ONCE: usize = 10;
/// What Google did not take is tried again after this, or when it changes.
const REFUSED_FOR: SignedDuration = SignedDuration::from_hours(6);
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

fn merchant_of(studio: &Id<Studio>, repos: &dyn Repos) -> Result<Option<MerchantRow>, DbFault> {
    let rules = repos.places().rules(studio)?;
    let mut merchants = repos.books().merchants()?.into_iter();
    Ok(rules.and_then(|rules| merchants.find(|one| one.id == rules.merchant)))
}

/// Whose schedule people see here. Until a studio is live, and until a line of its business is
/// ours, its old system still shows it.
fn shows(studio: &StudioRow, repos: &dyn Repos) -> Result<Option<MerchantRow>, DbFault> {
    let merchant = merchant_of(&studio.id, repos)?;
    Ok(
        merchant
            .filter(|one| studio.state == StudioState::Open && one.state == MerchantState::Live),
    )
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
    let kinds = repos.services().kinds()?;
    let mut all = Vec::new();
    for studio in repos.places().studios()? {
        let Some(merchant) = shows(&studio, repos)? else {
            continue;
        };
        // One that began yesterday may still go on.
        let from = now.checked_sub(DAY).unwrap_or(now);
        let days = [from, after(now, AHEAD)].map(|at| studio.time_zone.day(at));
        let [from, to] = days;
        let sessions = repos.schedule().sessions(&studio.id, from, to)?;
        for session in sessions.iter().filter(|session| is_for_all(session, now)) {
            if merchant
                .live(Some(lines::of_session_among(session, &kinds)))
                .is_none()
            {
                continue;
            }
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

#[derive(Default)]
struct Todo {
    /// The soonest class first.
    steps: Vec<Step>,
    /// Google did not take some of it lately.
    is_refused: bool,
}

/// During a pause nothing is written, so what is there stays as it is.
fn is_paused(session: &Id<Session>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(session) = repos.schedule().session(session)? else {
        return Ok(false);
    };
    let merchant = merchant_of(&session.studio, repos)?;
    Ok(merchant.is_some_and(|one| one.state == MerchantState::Paused))
}

/// What differs.
fn todo(link: &Id<Connection>, repos: &dyn Repos, now: Timestamp) -> Result<Todo, DbFault> {
    let there = repos.calendar_links().in_calendar(link, now)?;
    let mut there: BTreeMap<_, _> = there
        .into_iter()
        .map(|link| (link.session.clone(), link))
        .collect();
    let mut puts = Vec::new();
    let mut todo = Todo::default();
    for wanted in wanted(link, repos, now)? {
        let has = there.remove(&wanted.session);
        let has = has.filter(|has| has.content_hash == wanted.hash);
        match has.map(|has| has.refused_at) {
            Some(None) => {}
            Some(Some(refused_at)) if after(refused_at, REFUSED_FOR) > now => {
                todo.is_refused = true;
            }
            Some(Some(_)) | None => puts.push(wanted),
        }
    }
    // What was cancelled misleads people, so it goes first.
    for left in there.into_values() {
        if !is_paused(&left.session, repos)? {
            todo.steps.push(Step::TakeOut(left));
        }
    }
    puts.sort_by_key(|wanted| wanted.event.starts_at);
    let puts = puts.into_iter().map(|wanted| Step::Put(Box::new(wanted)));
    todo.steps.extend(puts);
    Ok(todo)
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
    calendar: OurCalendar<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let id = &turn.link.id;
    let google = turn.apps.google_calendar();
    let wanted = match step {
        Step::Put(wanted) => wanted,
        Step::TakeOut(link) => {
            return match google.remove(calendar, &link.event).await {
                Written::Done(()) => {
                    keep(turn, &|repos| {
                        repos.calendar_links().out_of_calendar(id, &link.session)
                    })?;
                    Ok(Ok(Put::Done))
                }
                Written::Maybe(fault) | Written::Not(fault) => Ok(Err(fault)),
            };
        }
    };
    let refused_at = match google.put(calendar, &wanted.event).await {
        Written::Done(Put::Done) => None,
        Written::Done(Put::PlaceGone) => return Ok(Ok(Put::PlaceGone)),
        // Something in this one class. It must not keep the others waiting.
        Written::Not(fault) if fault.status == Some(400) => Some(turn.clock.now()),
        Written::Maybe(fault) | Written::Not(fault) => return Ok(Err(fault)),
    };
    let link = CalendarLink {
        session: wanted.session,
        event: wanted.event.id,
        content_hash: wanted.hash,
        ends_at: wanted.event.ends_at,
        refused_at,
    };
    keep(turn, &|repos| {
        repos.calendar_links().put_in_calendar(id, &link)
    })?;
    Ok(Ok(Put::Done))
}

#[async_trait(?Send)]
impl ConnectedApp for First {
    fn standing(
        &self,
        link: &LinkRow,
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<Standing, DbFault> {
        // The calendar appears at once, also in a studio that has no class yet.
        if link.place.is_none() {
            return Ok(Standing::Behind);
        }
        let todo = todo(&link.id, repos, now)?;
        Ok(match (todo.steps.is_empty(), todo.is_refused) {
            (false, _) => Standing::Behind,
            (true, true) => Standing::LevelButRefused,
            (true, false) => Standing::Level,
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

    async fn catch_up(
        &self,
        turn: &Turn<'_>,
        place: &str,
    ) -> Result<Result<Reached, ServiceFault>, DbFault> {
        let begun = turn.clock.now();
        let id = &turn.link.id;
        let mut steps = Vec::new();
        turn.store.look(&mut |repos| {
            steps = todo(id, repos, begun)?.steps;
            Ok(())
        })?;
        let calendar = OurCalendar {
            access: turn.access,
            id: place,
        };
        let is_all = steps.len() <= WRITES_AT_ONCE;
        for step in steps.into_iter().take(WRITES_AT_ONCE) {
            if turn.clock.now() > turn.until {
                return Ok(Ok(Reached::Some));
            }
            match take(step, calendar, turn).await? {
                Ok(Put::Done) => {}
                Ok(Put::PlaceGone) => return Ok(Ok(Reached::PlaceGone)),
                Err(fault) => return Ok(Err(fault)),
            }
        }
        if !is_all {
            return Ok(Ok(Reached::Some));
        }
        keep(turn, &|repos| {
            repos.calendar_links().forget_calendar(id, begun)
        })?;
        Ok(Ok(Reached::All))
    }

    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault> {
        repos.calendar_links().forget_calendar(link, Timestamp::MAX)
    }
}
