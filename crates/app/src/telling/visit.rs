//! A booking as an email tells it.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::places::Address;
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::id::{Booking, Id, Person, Room, Studio};
use openmind_core::locale::Locale;
use openmind_core::money::{Cents, Currency};
use openmind_core::order::TaxMode;
use openmind_core::telling::Audience;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::news::Before;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::places::LocationRow;
use openmind_ports::repos::schedule::SessionRow;

use crate::action::Stop;
use crate::bills::seller_of;
use crate::booking::Place;
use crate::words::{Language, language};

/// Where it takes place, for whoever goes there. The address of a client is never in an email.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Where {
    Studio,
    AtClient,
    Online,
}

/// What was different before, as far as the reader can see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Was {
    pub time: Option<(Timestamp, Timestamp)>,
    /// "with Ana" or "Blue room", in the reader's language.
    pub rest: Vec<String>,
}

/// What a late cancel costs.
#[derive(Clone, Debug)]
pub(crate) struct LateFee {
    pub amount: Cents,
    pub currency: Currency,
    pub is_before_tax: bool,
}

/// While it waits. After that they have a bill or a receipt.
fn fee_of(row: &BookingRow, place: &Place, repos: &dyn Repos) -> Result<Option<LateFee>, DbFault> {
    let waits = repos.fees().waits(&row.id)?;
    let waits = waits.filter(|_| row.state == BookingState::LateCancelled);
    let Some((due, (seller, _))) = waits.zip(seller_of(place, repos)?) else {
        return Ok(None);
    };
    let product = repos.fees().product(&seller.id, due.reason)?;
    let tax = product.map(|product| repos.products().tax_of(&product));
    let has_tax = tax.transpose()?.flatten().is_some();
    Ok(Some(LateFee {
        amount: due.amount,
        currency: seller.currency,
        is_before_tax: seller.tax_mode == TaxMode::Exclusive && has_tax,
    }))
}

/// All that a letter can say about a booking.
#[derive(Clone, Debug)]
pub(crate) struct Visit {
    pub booking: Id<Booking>,
    /// Who comes.
    pub client: Id<Person>,
    pub state: BookingState,
    /// Goes up when the session changes.
    pub edition: u32,
    pub place: Place,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    /// What they knew before, of what is new to them.
    pub was: Option<Was>,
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
    /// It was cancelled late, and that costs this much.
    pub fee: Option<LateFee>,
    /// Who comes, if that is not who reads this.
    pub who: Option<String>,
}

/// Whoever signed up with a code by email may have given no name yet.
pub(crate) fn full_name(name: &PersonName, locale: &Locale) -> String {
    let full = format!("{} {}", name.given, name.family);
    match (full.trim(), language(locale)) {
        ("", Language::English) => "Someone without a name yet".to_owned(),
        ("", Language::Spanish) => "Alguien que aún no dio su nombre".to_owned(),
        (full, _) => full.to_owned(),
    }
}

/// The text in their language, or else in that of the studio, or else in any.
pub(crate) fn copy_in<'a, T>(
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
pub(crate) fn instructor_name(
    person: &Id<Person>,
    (locale, studio): (&Locale, &Locale),
    repos: &dyn Repos,
) -> Result<Option<String>, DbFault> {
    let mut rows = repos.schedule().profiles()?.into_iter();
    let row = rows.find(|row| row.person == *person && row.published);
    Ok(row.and_then(|row| {
        copy_in(&row.copy, locale, studio).map(|copy| copy.name.as_typed().to_owned())
    }))
}

/// What was booked, by name.
pub(crate) fn what(place: &Place, locale: &Locale, repos: &dyn Repos) -> Result<String, DbFault> {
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
        None => service.as_typed().to_owned(),
    })
}

fn one_line(address: &Address) -> String {
    let city = [
        address.city.as_typed(),
        address.region.as_typed(),
        address.postal_code.as_typed(),
    ];
    let city: Vec<_> = city.into_iter().filter(|part| !part.is_empty()).collect();
    let city = city.join(" ");
    let mut lines = address.street();
    lines.push(&city);
    lines.join(", ")
}

/// The room, and the address of the house it is in. Without a room, the studio's only address.
pub(crate) fn room_and_address(
    (room, studio): (Option<&Id<Room>>, &Id<Studio>),
    repos: &dyn Repos,
) -> Result<(Option<String>, Option<String>), DbFault> {
    let mut rooms = repos.places().rooms()?.into_iter();
    let room = rooms.find(|one| Some(&one.id) == room);
    let locations = repos.places().locations()?.into_iter();
    let locations: Vec<LocationRow> = locations
        .filter(|location| match &room {
            Some(room) => location.id == room.location,
            None => location.studio == *studio,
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
pub(crate) struct Reader<'a> {
    pub person: &'a Id<Person>,
    pub locale: &'a Locale,
    pub audience: Audience,
}

/// Whom clients come to. An instructor knows that it is they.
fn with(
    instructor: Option<&Id<Person>>,
    studio: &Locale,
    reader: &Reader<'_>,
    repos: &dyn Repos,
) -> Result<Option<String>, DbFault> {
    match instructor {
        Some(person) if reader.audience == Audience::Client => {
            instructor_name(person, (reader.locale, studio), repos)
        }
        Some(_) | None => Ok(None),
    }
}

/// What the reader knew otherwise. `None` if all that they can see is as it was, such as when an
/// instructor whom clients do not know was replaced.
pub(crate) fn known_before(
    before: &Before,
    visit: &Visit,
    reader: &Reader<'_>,
    repos: &dyn Repos,
) -> Result<Option<Was>, DbFault> {
    let say = |english: &str, spanish: &str| match language(reader.locale) {
        Language::English => english.to_owned(),
        Language::Spanish => spanish.to_owned(),
    };
    let mut rest = Vec::new();
    let instructor = before.instructor.as_ref();
    let had = with(instructor, &visit.place.studio.locale, reader, repos)?;
    if had != visit.with {
        rest.push(match had {
            Some(name) => format!("{} {name}", say("with", "con")),
            None => say("no instructor named", "sin instructor indicado"),
        });
    }
    if visit.place_kind == Where::Studio {
        let studio = &visit.place.session.studio;
        let (room, address) = room_and_address((before.room.as_ref(), studio), repos)?;
        if (&room, &address) != (&visit.room, &visit.address) {
            let address = address.filter(|one| visit.address.as_ref() != Some(one));
            let parts: Vec<_> = [room, address].into_iter().flatten().collect();
            rest.push(if parts.is_empty() {
                say("no room named", "sin sala indicada")
            } else {
                parts.join(", ")
            });
        }
    }
    let time = (before.starts_at, before.ends_at);
    let time = (time != (visit.starts_at, visit.ends_at)).then_some(time);
    let is_same = time.is_none() && rest.is_empty();
    Ok((!is_same).then_some(Was { time, rest }))
}

/// `None` if the session is no longer there.
pub(crate) fn visit(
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
        Where::Studio => room_and_address((session.staging.room.as_ref(), &session.studio), repos)?,
        Where::AtClient | Where::Online => (None, None),
    };
    let instructor = session.staging.instructor.as_ref();
    let with = with(instructor, &place.studio.locale, reader, repos)?;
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
        client: row.person.clone(),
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
        fee: fee_of(row, &place, repos)?,
        who,
        place,
    }))
}
