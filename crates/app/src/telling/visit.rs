//! A booking as an email tells it.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::places::Address;
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::id::{Booking, Id, Person};
use openmind_core::locale::Locale;
use openmind_core::telling::Audience;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::places::LocationRow;
use openmind_ports::repos::schedule::SessionRow;

use crate::action::Stop;
use crate::booking::Place;
use crate::words::{Language, language};

/// Where it takes place, for whoever goes there. The address of a client is never in an email.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Where {
    Studio,
    AtClient,
    Online,
}

/// All that a letter can say about a booking.
#[derive(Clone, Debug)]
pub(super) struct Visit {
    pub booking: Id<Booking>,
    pub state: BookingState,
    /// Goes up when the session changes.
    pub edition: u32,
    pub place: Place,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    /// What they knew before, if the time is new.
    pub was: Option<(Timestamp, Timestamp)>,
    /// "Slow yoga", or "Massage, 60 minutes".
    pub what: String,
    /// Only one whom the studio shows to clients.
    pub with: Option<String>,
    pub place_kind: Where,
    pub room: Option<String>,
    pub address: Option<String>,
    pub kept_until: Option<Timestamp>,
    /// It was cancelled, and the visit is lost.
    pub used_up: bool,
    /// Who comes, if that is not who reads this.
    pub who: Option<String>,
}

/// Whoever signed up with a code by email may have given no name yet.
pub(super) fn full_name(name: &PersonName, locale: &Locale) -> String {
    let full = format!("{} {}", name.given, name.family);
    match (full.trim(), language(locale)) {
        ("", Language::English) => "Someone without a name yet".to_owned(),
        ("", Language::Spanish) => "Alguien que aún no dio su nombre".to_owned(),
        (full, _) => full.to_owned(),
    }
}

/// The text in their language, or else in that of the studio, or else in any.
pub(super) fn copy_in<'a, T>(
    copy: &'a BTreeMap<String, T>,
    locale: &Locale,
    studio: &Locale,
) -> Option<&'a T> {
    let short = |locale: &Locale| locale.as_str().get(..2).unwrap_or_default().to_owned();
    let wanted = [
        locale.as_str().to_owned(),
        short(locale),
        studio.as_str().to_owned(),
        short(studio),
    ];
    let found = wanted.iter().find_map(|one| copy.get(one));
    found.or_else(|| copy.values().next())
}

/// As clients know them. `None` for someone whom the studio does not show.
pub(super) fn instructor_name(
    person: &Id<Person>,
    (locale, studio): (&Locale, &Locale),
    repos: &dyn Repos,
) -> Result<Option<String>, DbFault> {
    let mut rows = repos.schedule().profiles()?.into_iter();
    let row = rows.find(|row| row.person == *person && row.published);
    Ok(row.and_then(|row| copy_in(&row.copy, locale, studio).map(|copy| copy.name.clone())))
}

/// What was booked, by name.
pub(super) fn what(place: &Place, locale: &Locale, repos: &dyn Repos) -> Result<String, DbFault> {
    let studio = &place.studio.locale;
    let mut services = repos.services().all()?.into_iter();
    let service = services.find(|row| row.id == place.session.service);
    let service = service.and_then(|row| {
        let copy = copy_in(&row.copy, locale, studio);
        copy.map(|copy| copy.name.clone())
    });
    let service = service.unwrap_or_default();
    let option = place.option.as_ref();
    let option = option.and_then(|option| copy_in(&option.copy, locale, studio));
    Ok(match option {
        Some(option) => format!("{service}, {}", option.name),
        None => service,
    })
}

fn one_line(address: &Address) -> String {
    let city = [&address.city, &address.region, &address.postal_code];
    let city: Vec<_> = city.into_iter().filter(|part| !part.is_empty()).collect();
    let city = city.into_iter().map(String::as_str).collect::<Vec<_>>();
    let lines = address.lines.iter().cloned();
    lines.chain([city.join(" ")]).collect::<Vec<_>>().join(", ")
}

/// The room, and the address of the house it is in. Without a room, the studio's only address.
fn room_and_address(
    session: &SessionRow,
    repos: &dyn Repos,
) -> Result<(Option<String>, Option<String>), DbFault> {
    let mut rooms = repos.places().rooms()?.into_iter();
    let room = rooms.find(|room| Some(&room.id) == session.staging.room.as_ref());
    let locations = repos.places().locations()?.into_iter();
    let locations: Vec<LocationRow> = locations
        .filter(|location| match &room {
            Some(room) => location.id == room.location,
            None => location.studio == session.studio,
        })
        .collect();
    let address = match locations.as_slice() {
        [only] => Some(one_line(&only.address)),
        _ => None,
    };
    Ok((room.map(|room| room.name), address))
}

fn place_kind(row: &BookingRow, session: &SessionRow) -> Where {
    let private = session.private.as_ref();
    if private.is_some_and(|private| private.home.is_some()) {
        Where::AtClient
    } else if row.mode == Attendance::Online {
        Where::Online
    } else {
        Where::Studio
    }
}

/// Who reads it.
pub(super) struct Reader<'a> {
    pub person: &'a Id<Person>,
    pub locale: &'a Locale,
    pub audience: Audience,
}

/// `None` if the session is no longer there.
pub(super) fn visit(
    row: &BookingRow,
    reader: &Reader<'_>,
    repos: &dyn Repos,
) -> Result<Option<Visit>, Stop> {
    let Some(session) = repos.schedule().session(&row.session)? else {
        return Ok(None);
    };
    let place = Place::of(session, repos)?;
    let session = &place.session;
    let place_kind = place_kind(row, session);
    let (room, address) = match place_kind {
        Where::Studio => room_and_address(session, repos)?,
        Where::AtClient | Where::Online => (None, None),
    };
    let locales = (reader.locale, &place.studio.locale);
    let with = match &session.staging.instructor {
        Some(person) if reader.audience == Audience::Client => {
            instructor_name(person, locales, repos)?
        }
        Some(_) | None => None,
    };
    let who = if reader.person == &row.person {
        None
    } else {
        let name = repos.people().name(&row.person)?;
        name.map(|name| full_name(&name, reader.locale))
    };
    let used_up =
        row.state == BookingState::LateCancelled && repos.passes().used_by(&row.id)?.is_some();
    Ok(Some(Visit {
        booking: row.id.clone(),
        state: row.state,
        edition: session.version,
        starts_at: session.slot.starts_at,
        ends_at: session.slot.ends_at,
        was: None,
        what: what(&place, reader.locale, repos)?,
        with,
        place_kind,
        room,
        address,
        kept_until: row.runs_out_at,
        used_up,
        who,
        place,
    }))
}
