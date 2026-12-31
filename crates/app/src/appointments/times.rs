//! The times that are free for a private session. The list that a client sees and the booking ask
//! the same function.

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use openmind_contract::appointments::{FreeTimeInfo, FreeTimes, ListFreeTimes};
use openmind_contract::problem::{Param, ProblemCode};
use openmind_core::access::{ApiScope, Need};
use openmind_core::appointment::{
    Around, DayRange, FreeTime, FreeTimeFacts, Known, RoomNeed, RoomTimes, StaffTimes, Way,
    closest, free_times,
};
use openmind_core::busy::Interval;
use openmind_core::id::{Id, Person, Room, Session, StandingTime, Studio};
use openmind_core::schedule::{Rule, Slot, slot};
use openmind_core::studio::StudioState;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::homes::HomeRow;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::schedule::{Resource, SeriesRow, SessionRow, Staging};
use openmind_ports::repos::standing::StandingRow;

use super::moving::times_to_move;
use super::option;
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::homes::home;
use crate::instructors::shown_instructors;
use crate::plan::{room_for, setting, when};
use crate::schedule::days;

const MOST_DAYS: i32 = 31;
/// Nobody can be booked further ahead.
const MOST_AHEAD: i32 = 365;
/// Around a day that was asked for, to tell what is close.
const DAYS_NEAR: i32 = 7;
const MOST_CLOSE: usize = 3;
/// Within this, any two rules that will ever meet do so: turns of up to 8 weeks repeat together after
/// 56 weeks at the latest, and either may begin some months later than the other.
pub const DAYS_TO_MEET: i32 = 56 * 7 + 130;
const EVERY_SERIES: u32 = 10_000;

/// What free times are looked for.
#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    pub option: &'a OptionRow,
    pub studio: &'a StudioRow,
    /// `None`: with anyone.
    pub with: Option<&'a Id<Person>>,
    /// `None`: someone we do not know.
    pub client: Option<&'a Id<Person>>,
    /// One that is moved, so its own time is free.
    pub own: Option<&'a SessionRow>,
    /// Where, if it is at the client's place.
    pub home: Option<&'a HomeRow>,
}

impl Search<'_> {
    /// All that is blocked around it, with the way.
    pub fn around(&self) -> Around {
        let travel = self.home.map_or(0, |home| home.travel_minutes);
        self.option.around.with_travel(travel)
    }

    fn own_id(&self) -> Option<&Id<Session>> {
        self.own.map(|own| &own.id)
    }

    /// Whether it is moved, and stays with this person. They agreed to have this client.
    fn stays_with(&self, person: &Id<Person>) -> bool {
        let own = self.own.and_then(|own| own.staging.instructor.as_ref());
        own == Some(person)
    }
}

/// An open studio, as clients see it.
pub fn open_studio(id: &Id<Studio>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StudioRow, Stop> {
    let studio = setting(id, repos, ask)?.studio;
    if studio.state == StudioState::Open {
        Ok(studio)
    } else {
        Err(ProblemCode::NotFound.into())
    }
}

/// The rooms of an option that are in this studio.
pub fn rooms_here(search: &Search<'_>, repos: &dyn Repos) -> Result<Vec<Id<Room>>, DbFault> {
    let mut here = Vec::new();
    for room in &search.option.rooms {
        if room_for(room, &search.studio.id, repos)?.is_some() {
            here.push(room.clone());
        }
    }
    Ok(here)
}

/// What a series or a standing time needs, again and again.
#[derive(Debug)]
struct Repeat {
    room: Option<Id<Room>>,
    person: Option<Id<Person>>,
    rule: Rule,
    minutes: u32,
    around: Around,
    zone: Zone,
    made_until: Date,
}

impl Repeat {
    fn uses(&self, resource: Resource<'_>) -> bool {
        match resource {
            Resource::Room(room) => self.room.as_ref() == Some(room),
            Resource::Person(person) => self.person.as_ref() == Some(person),
        }
    }

    fn of_series(row: SeriesRow, zone: Zone) -> Self {
        Self {
            room: row.staging.room,
            person: row.staging.instructor,
            rule: row.rule,
            minutes: row.minutes,
            around: Around::default(),
            zone,
            made_until: row.made_until,
        }
    }

    fn of_standing(row: StandingRow, zone: Zone) -> Self {
        Self {
            room: row.room,
            person: Some(row.instructor),
            rule: row.rule,
            minutes: row.minutes,
            around: row.around,
            zone,
            made_until: row.made_until,
        }
    }

    /// When it needs them on days for which its sessions are not made yet.
    fn needed(&self, days: DayRange) -> impl Iterator<Item = Interval> {
        let first = self.made_until.saturating_add(1.days());
        let first = first.max(days.from.saturating_sub(2.days()));
        let last = days.to.saturating_add(2.days());
        let days = self.rule.days_between(first, last).into_iter();
        days.filter_map(|day| slot(&self.zone, day, self.rule.time, self.minutes).ok())
            .map(|slot| self.around.taken(&slot))
    }
}

/// What standing times will need on days that are not made yet.
#[derive(Debug)]
pub struct StandingNeeds(Vec<Repeat>);

impl StandingNeeds {
    fn read(rows: Vec<StandingRow>, repos: &dyn Repos) -> Result<Self, DbFault> {
        if rows.is_empty() {
            return Ok(Self(Vec::new()));
        }
        let studios = repos.places().studios()?;
        let repeats = rows.into_iter().filter_map(|row| {
            let studio = studios.iter().find(|studio| studio.id == row.studio)?;
            Some(Repeat::of_standing(row, studio.time_zone.clone()))
        });
        Ok(Self(repeats.collect()))
    }

    /// Those with this room or this instructor, for days up to `last`.
    pub fn of_staging(staging: &Staging, last: Date, repos: &dyn Repos) -> Result<Self, DbFault> {
        let last = last.saturating_add(2.days());
        let room = staging.room.as_ref().map(Resource::Room);
        let person = staging.instructor.as_ref().map(Resource::Person);
        let mut rows = Vec::new();
        for resource in [room, person].into_iter().flatten() {
            rows.extend(repos.standing().standing_with(resource, last)?);
        }
        Self::read(rows, repos)
    }

    /// When this client is with someone, but for one standing time of theirs.
    pub fn of_client(
        client: &Id<Person>,
        but: &Id<StandingTime>,
        today: Date,
        repos: &dyn Repos,
    ) -> Result<Self, DbFault> {
        let rows = repos.standing().standing_of(client, today)?.into_iter();
        let rows = rows.map(|(row, _)| row).filter(|row| row.id != *but);
        let rows = rows.map(|row| StandingRow {
            around: Around::default(),
            ..row
        });
        Self::read(rows.collect(), repos)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether one of them has this room or this instructor when the session needs it.
    pub fn need(&self, resource: Resource<'_>, session: &SessionRow) -> bool {
        let users = self.0.iter().filter(|repeat| repeat.uses(resource));
        met(users, session.slot.day, session.needed())
    }

    /// Whether the client is somewhere then.
    pub fn meet(&self, slot: &Slot) -> bool {
        met(self.0.iter(), slot.day, Around::default().taken(slot))
    }
}

fn met<'a>(mut repeats: impl Iterator<Item = &'a Repeat>, day: Date, at: Interval) -> bool {
    let days = DayRange { from: day, to: day };
    repeats.any(|repeat| repeat.needed(days).any(|one| overlap(one, at)))
}

/// The first of these rooms that no other standing time needs at the same time, or else the first.
pub fn room_for_standing(
    row: &StandingRow,
    (rooms, zone): (&[Id<Room>], &Zone),
    repos: &dyn Repos,
) -> Result<Option<Id<Room>>, DbFault> {
    let last = row.made_until.saturating_add(DAYS_TO_MEET.days());
    let own = Repeat::of_standing(row.clone(), zone.clone());
    let days = row.rule.days_between(row.made_until, last);
    for room in rooms {
        let rows = repos.standing().standing_with(Resource::Room(room), last)?;
        let others = rows.into_iter().filter(|other| other.id != row.id);
        let others = StandingNeeds::read(others.collect(), repos)?;
        let mut taken = days.iter().filter_map(|day| {
            let slot = slot(zone, *day, row.rule.time, row.minutes).ok();
            slot.map(|slot| (*day, own.around.taken(&slot)))
        });
        if !taken.any(|(day, at)| met(others.0.iter(), day, at)) {
            return Ok(Some(room.clone()));
        }
    }
    Ok(rooms.first().cloned())
}

fn overlap(one: Interval, other: Interval) -> bool {
    one.start < other.end && other.start < one.end
}

/// Days on which something is looked up, all of that time with some more on both sides, and the
/// series that are not made for all of it yet.
#[derive(Debug)]
struct Span {
    days: DayRange,
    within: Interval,
    repeats: Vec<Repeat>,
}

/// No day that is over, and none that nobody can book yet. Anyone can ask for any day, so this comes
/// before all work.
fn bookable(days: DayRange, today: Date) -> Option<DayRange> {
    let last = today.saturating_add(MOST_AHEAD.days());
    let days = DayRange {
        from: days.from.max(today),
        to: days.to.min(last),
    };
    (days.from <= days.to).then_some(days)
}

impl Span {
    fn read(days: DayRange, studio: &StudioRow, repos: &dyn Repos) -> Result<Self, DbFault> {
        let zone = &studio.time_zone;
        let start = zone.start_of(days.from.saturating_sub(1.days()));
        let end = zone.start_of(days.to.saturating_add(3.days()));
        let within = Interval {
            start: start.unwrap_or(Timestamp::MIN),
            end: end.unwrap_or(Timestamp::MAX),
        };
        let studios = repos.places().studios()?;
        let last = days.to.saturating_add(2.days());
        let zone_of = |id: &Id<Studio>| {
            let studio = studios.iter().find(|studio| studio.id == *id);
            studio.map(|studio| studio.time_zone.clone())
        };
        let mut repeats = Vec::new();
        for series in repos.schedule().series_to_make(last, EVERY_SERIES)? {
            let zone = zone_of(&series.studio);
            repeats.extend(zone.map(|zone| Repeat::of_series(series, zone)));
        }
        for standing in repos.standing().standing_to_make(last, EVERY_SERIES)? {
            let zone = zone_of(&standing.studio);
            repeats.extend(zone.map(|zone| Repeat::of_standing(standing, zone)));
        }
        Ok(Self {
            days,
            within,
            repeats,
        })
    }
}

/// When series and standing times will need a room or a person, on days for which their sessions are
/// not made yet.
fn by_rule(resource: Resource<'_>, span: &Span) -> impl Iterator<Item = Interval> {
    let repeats = span.repeats.iter();
    let users = repeats.filter(move |repeat| repeat.uses(resource));
    users.flat_map(|repeat| repeat.needed(span.days))
}

/// What a room or a person is taken by: what is planned, and what a rule will need.
fn taken(
    resource: Resource<'_>,
    span: &Span,
    own: Option<&Id<Session>>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<Interval>, DbFault> {
    let mut taken = repos
        .appointments()
        .taken(resource, span.within, own, now)?;
    taken.extend(by_rule(resource, span));
    Ok(taken)
}

/// What series and standing times will need around one session that staff plan.
#[derive(Debug)]
pub struct Later(Span);

impl Later {
    pub fn around(
        session: &SessionRow,
        studio: &StudioRow,
        repos: &dyn Repos,
    ) -> Result<Self, DbFault> {
        let day = session.slot.day;
        let days = DayRange { from: day, to: day };
        Span::read(days, studio, repos).map(Self)
    }

    /// Whether one of them will have it at that time.
    pub fn needs(&self, resource: Resource<'_>, at: Interval) -> bool {
        by_rule(resource, &self.0).any(|one| overlap(one, at))
    }
}

fn staff_times(
    person: &Id<Person>,
    search: &Search<'_>,
    span: &Span,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<StaffTimes, DbFault> {
    let rules = repos.appointments().time_rules(person)?;
    let client = match search.client {
        _ if search.stays_with(person) => Ok(Known::Before),
        Some(client) => repos.appointments().knows(person, client, now),
        None => Ok(Known::New),
    };
    Ok(StaffTimes {
        person: person.clone(),
        open: repos.appointments().hours(person, &search.studio.id)?,
        rules: rules.unwrap_or_default(),
        taken: taken(Resource::Person(person), span, search.own_id(), repos, now)?,
        booked: repos
            .appointments()
            .given(person, span.days, search.own_id())?,
        client: client?,
    })
}

/// Whoever gives this option, and still works here.
pub fn staff_here(search: &Search<'_>, repos: &dyn Repos) -> Result<Vec<Id<Person>>, DbFault> {
    let here = repos.schedule().staff_of(&search.studio.id)?.into_iter();
    let gives_it = |person: &Id<Person>| {
        let mut staff = search.option.staff.iter();
        staff.any(|one| one.person_id == *person)
    };
    let staff = here.map(|one| one.person).filter(gives_it);
    let wanted = staff.filter(|person| search.with.is_none_or(|with| with == person));
    Ok(wanted.collect())
}

pub fn find(
    search: &Search<'_>,
    days: DayRange,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<FreeTime>, DbFault> {
    let today = search.studio.time_zone.day(now);
    let Some(days) = bookable(days, today) else {
        return Ok(Vec::new());
    };
    let span = Span::read(days, search.studio, repos)?;
    let mut staff = Vec::new();
    let people = staff_here(search, repos)?;
    for person in people {
        staff.push(staff_times(&person, search, &span, repos, now)?);
    }
    let mut rooms = Vec::new();
    for room in rooms_here(search, repos)? {
        let taken = taken(Resource::Room(&room), &span, search.own_id(), repos, now)?;
        rooms.push(RoomTimes { room, taken });
    }
    let facts = FreeTimeFacts {
        minutes: search.option.minutes,
        around: search.around(),
        way: search.option.way,
        staff,
        rooms: if search.option.rooms.is_empty() {
            RoomNeed::None
        } else {
            RoomNeed::OneOf(rooms)
        },
        zone: search.studio.time_zone.clone(),
    };
    Ok(free_times(&facts, days, now))
}

/// The free time that begins at this moment, for a client to take.
pub fn pick(
    search: &Search<'_>,
    starts_at: Timestamp,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<FreeTime, Stop> {
    let day = search.studio.time_zone.day(starts_at);
    let days = DayRange { from: day, to: day };
    let mut times = find(search, days, repos, now)?.into_iter();
    match times.find(|time| time.slot.starts_at == starts_at) {
        Some(time) if time.way == Way::AtOnce => Ok(time),
        Some(_) => Err(ProblemCode::AskFirst.into()),
        None => {
            let near = DayRange {
                from: day.saturating_sub(DAYS_NEAR.days()),
                to: day.saturating_add(DAYS_NEAR.days()),
            };
            let mut times = find(search, near, repos, now)?;
            times.retain(|time| time.way == Way::AtOnce);
            Err(time_taken(closest(times, starts_at, MOST_CLOSE)).into())
        }
    }
}

fn time_taken(close: Vec<FreeTime>) -> Refusal {
    let close: Vec<_> = close
        .into_iter()
        .map(|time| time.slot.starts_at.to_string())
        .collect();
    let mut refusal: Refusal = ProblemCode::TimeTaken.into();
    if !close.is_empty() {
        let close = Param::Text(close.join(" "));
        refusal.params.insert("closest".to_owned(), close);
    }
    refusal
}

/// A person that clients may ask for by name.
pub fn check_shown(person: Option<&Id<Person>>, repos: &dyn Repos) -> Result<(), Stop> {
    match person {
        Some(person) if !shown_instructors(repos)?.contains(person) => {
            Err(ProblemCode::NotFound.into())
        }
        Some(_) | None => Ok(()),
    }
}

fn told(studio: &StudioRow, times: Vec<FreeTime>, repos: &dyn Repos) -> Result<FreeTimes, Stop> {
    let shown = shown_instructors(repos)?;
    let items = times.into_iter().map(|time| FreeTimeInfo {
        when: when(&time.slot),
        instructor_id: Some(time.staff).filter(|person| shown.contains(person)),
        way: time.way,
    });
    Ok(FreeTimes {
        time_zone: studio.time_zone.name().to_owned(),
        items: items.collect(),
    })
}

impl Query for ListFreeTimes {
    type Answer = FreeTimes;
    const FACTS: Facts = Facts {
        name: "list_free_times",
        path: "/api/v1/appointments/times",
        title: "Free times for a private session",
        description: "When a private session can begin, with anyone or with one instructor, at most 31 days at once. Some times can only be asked for. Who signs in may see more, because some instructors take only people they know.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            appointment_option_id: Id::example(1),
            from: "2027-01-04".to_owned(),
            to: "2027-01-10".to_owned(),
            instructor_id: None,
            person_id: None,
            client_place_id: None,
            moving: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        match &self.moving {
            Some(booking) => about::of_booking(booking, repos),
            None => about::of_owner(self.person_id.clone(), repos),
        }
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FreeTimes, Stop> {
        let (from, to) = days(&self.from, &self.to, MOST_DAYS)?;
        let days = DayRange { from, to };
        if let Some(booking) = &self.moving {
            let (studio, times) = times_to_move(booking, days, repos, ask)?;
            return told(&studio, times, repos);
        }
        let studio = open_studio(&self.studio_id, repos, ask)?;
        let option = option(&self.appointment_option_id, repos)?;
        if option.way == Way::StaffOnly {
            return Err(ProblemCode::NotFound.into());
        }
        check_shown(self.instructor_id.as_ref(), repos)?;
        let client = match &self.person_id {
            Some(person) => Some(on_behalf_of(Some(person), repos, ask)?),
            None => ask.person().ok().cloned(),
        };
        // Whoever has not said where yet sees the times without the way.
        let home = match (&client, &self.client_place_id) {
            (_, None) => None,
            (Some(client), at) => home(&option, at.as_ref(), client, (repos, ask))?,
            (None, Some(_)) => return Err(ProblemCode::NeedsSignIn.into()),
        };
        let search = Search {
            option: &option,
            studio: &studio,
            with: self.instructor_id.as_ref(),
            client: client.as_ref(),
            own: None,
            home: home.as_ref(),
        };
        let times = find(&search, days, repos, ask.now)?;
        told(&studio, times, repos)
    }
}
