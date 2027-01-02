//! What a studio holds, as everyone and as its staff see it.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_contract::schedule::{
    GetOfficeSchedule, GetSchedule, ListSeries, OfficeSchedule, OfficeSession, PublicSession,
    Repeats, Schedule, SeriesInfo, SeriesList, SessionClient,
};
use openmind_contract::typed::Typed;
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::booking::Places;
use openmind_core::id::{Id, Room, Service};
use openmind_core::schedule::{Changed, SessionState};
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::Filled;
use openmind_ports::repos::schedule::{SeriesRow, SessionRow};

use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Stop};
use crate::booking::leads_it;
use crate::form::Form;
use crate::plan::{setting, told, when};
use crate::telling::Tells;

/// Two months, with a week on each side.
const MOST_DAYS: i32 = 62;

/// The first and the last day that were asked for.
pub fn days(from: &Typed<Date>, to: &Typed<Date>, most: i32) -> Result<(Date, Date), Refusal> {
    let mut form = Form::default();
    let from = form.take("from", from);
    let to = form.take("to", to);
    if let (Ok(from), Ok(to)) = (&from, &to) {
        let long = to.since(*from).map(|span| span.get_days());
        form.check("to", long.is_ok_and(|days| (0..most).contains(&days)));
    }
    form.finish()?;
    Ok((from?, to?))
}

/// What the public may know, to tell a session with.
struct Public {
    rooms: BTreeMap<Id<Room>, String>,
    planned: Vec<Id<Service>>,
    instructors: Vec<Id<openmind_core::id::Person>>,
}

impl Public {
    fn read(repos: &dyn Repos) -> Result<Self, DbFault> {
        let rooms = repos.places().rooms()?.into_iter();
        let services = repos.services().all()?.into_iter();
        let profiles = repos.schedule().profiles()?.into_iter();
        Ok(Self {
            rooms: rooms.map(|room| (room.id, room.name)).collect(),
            planned: services
                .filter(|service| service.kind.is_planned())
                .map(|service| service.id)
                .collect(),
            instructors: profiles
                .filter(|profile| profile.published)
                .map(|profile| profile.person)
                .collect(),
        })
    }

    /// `None` for what is no business of the public.
    fn tell(&self, row: SessionRow, filled: Filled) -> Option<PublicSession> {
        let is_public = matches!(row.state, SessionState::Open | SessionState::Cancelled);
        if !is_public || !self.planned.contains(&row.service) {
            return None;
        }
        let left_in_person = places_left(&row, filled);
        let instructor = row.staging.instructor;
        let places = Places {
            in_person: row.staging.capacity,
            online: row.staging.online_capacity,
        };
        let left = places.minus(filled.taken);
        let room = row.staging.room.and_then(|room| self.rooms.get(&room));
        Some(PublicSession {
            session_id: row.id,
            service_id: row.service,
            course_run_id: row.course,
            when: when(&row.slot),
            instructor_id: instructor.filter(|person| self.instructors.contains(person)),
            room: room.cloned(),
            online: row.staging.online_capacity > 0,
            places_left: left_in_person,
            online_places_left: left.online,
            cancelled: row.state == SessionState::Cancelled,
        })
    }
}

/// How many places in the room a session has left, as the public page shows it.
pub(crate) fn places_left(session: &SessionRow, filled: Filled) -> u32 {
    let places = Places {
        in_person: session.staging.capacity,
        online: session.staging.online_capacity,
    };
    places.minus(filled.taken).in_person
}

fn is_wanted<T: PartialEq>(wanted: Option<&T>, has: Option<&T>) -> bool {
    wanted.is_none_or(|wanted| has == Some(wanted))
}

impl Query for GetSchedule {
    type Answer = Schedule;
    const FACTS: Facts = Facts {
        name: "get_schedule",
        path: "/api/v1/schedule",
        title: "The schedule",
        description: "What a studio holds between two days, by time, with what was cancelled. At most 62 days at once.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            from: "2027-01-04".into(),
            to: "2027-01-10".into(),
            service_id: None,
            instructor_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Schedule, Stop> {
        let (from, to) = days(&self.from, &self.to, MOST_DAYS)?;
        let studio = setting(&self.studio_id, repos, ask)?.studio;
        if studio.state != StudioState::Open {
            return Err(ProblemCode::NotFound.into());
        }
        let public = Public::read(repos)?;
        let rows = repos.schedule().sessions(&studio.id, from, to)?.into_iter();
        let filled = repos
            .bookings()
            .filled_between(&studio.id, (from, to), ask.now)?;
        let of = |row: &SessionRow| filled.get(&row.id).copied().unwrap_or_default();
        let items = rows.filter_map(|row| {
            let filled = of(&row);
            public.tell(row, filled)
        });
        let items = items.filter(|item| {
            is_wanted(self.service_id.as_ref(), Some(&item.service_id))
                && is_wanted(self.instructor_id.as_ref(), item.instructor_id.as_ref())
        });
        Ok(Schedule {
            time_zone: studio.time_zone.name().to_owned(),
            items: items.collect(),
        })
    }
}

fn office(
    row: SessionRow,
    filled: Filled,
    is_told: bool,
    client: Option<SessionClient>,
) -> OfficeSession {
    let long = row.slot.ends_at.duration_since(row.slot.starts_at);
    let minutes = u32::try_from(long.as_mins()).unwrap_or(u32::MAX);
    OfficeSession {
        session_id: row.id,
        service_id: row.service,
        when: when(&row.slot),
        plan: told(row.slot.time, minutes, row.staging),
        state: row.state,
        cancelled_reason: row.cancelled_reason,
        booked: filled.taken.in_person.saturating_add(filled.taken.online),
        kept: filled.kept,
        waiting: filled.waiting,
        clients_are_told: is_told,
        client_place_id: row
            .private
            .as_ref()
            .and_then(|private| private.home.clone()),
        appointment_option_id: row.private.map(|private| private.option),
        course_run_id: row.course,
        series_id: row.in_series.map(|place| place.series),
        changed: row.changed != Changed::default(),
        version: row.version,
        client,
    }
}

/// Whether whoever asks may see who has a private session. An agent also has to be allowed to read
/// about people.
fn sees_client(session: &SessionRow, ask: &Ask<'_>) -> bool {
    let reads_people = match ask.actor {
        Actor::Agent { scopes, .. } => scopes.contains(&ApiScope::ReadPeople),
        Actor::Person { .. } | Actor::OnSite { .. } | Actor::Visitor | Actor::Job(_) => true,
    };
    reads_people && leads_it(session, ask).is_ok()
}

impl Query for GetOfficeSchedule {
    type Answer = OfficeSchedule;
    const FACTS: Facts = Facts {
        name: "get_office_schedule",
        path: "/api/v1/schedule/office",
        title: "The schedule for staff",
        description: "Everything a studio holds between two days, also drafts, with its places, room and instructor.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            from: "2027-01-04".into(),
            to: "2027-01-10".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::ScheduleView,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OfficeSchedule, Stop> {
        let (from, to) = days(&self.from, &self.to, MOST_DAYS)?;
        let studio = setting(&self.studio_id, repos, ask)?.studio;
        let rows = repos.schedule().sessions(&studio.id, from, to)?;
        let filled = repos
            .bookings()
            .filled_between(&studio.id, (from, to), ask.now)?;
        let tells = Tells::of(&studio.id, repos)?;
        let sees_clients = rows
            .iter()
            .any(|row| row.private.is_some() && sees_client(row, ask));
        let mut clients = if sees_clients {
            repos
                .bookings()
                .private_clients(&studio.id, (from, to), ask.now)?
        } else {
            BTreeMap::new()
        };
        let items = rows.into_iter().map(|row| {
            let filled = filled.get(&row.id).copied().unwrap_or_default();
            let is_told = tells.clients_of(&row, ask.now);
            let client = clients.remove(&row.id).filter(|_| sees_client(&row, ask));
            office(row, filled, is_told, client)
        });
        Ok(OfficeSchedule {
            time_zone: studio.time_zone.name().to_owned(),
            items: items.collect(),
        })
    }
}

fn series(row: SeriesRow) -> SeriesInfo {
    SeriesInfo {
        series_id: row.id,
        service_id: row.service,
        from: row.rule.from_on,
        repeats: Repeats {
            days: row.rule.days.list(),
            every_weeks: row.rule.every_weeks.into(),
            until: row.rule.until_on.map(|day| day.to_string().into()),
        },
        plan: told(row.rule.time, row.minutes, row.staging),
        version: row.version,
    }
}

impl Query for ListSeries {
    type Answer = SeriesList;
    const FACTS: Facts = Facts {
        name: "list_series",
        path: "/api/v1/series",
        title: "What repeats",
        description: "What a studio holds every week, or every few weeks, and still goes on.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::ScheduleView,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SeriesList, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let rows = repos
            .schedule()
            .series_after(&self.studio_id, setting.today)?;
        Ok(SeriesList {
            items: rows.into_iter().map(series).collect(),
        })
    }
}
