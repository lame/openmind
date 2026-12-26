//! Studios, their addresses, and the rooms there.

use openmind_contract::me::Done;
use openmind_contract::places::{
    Address, ArchiveLocation, ArchiveRoom, ChangeLocation, ChangeRoom, ChangeStudio, CloseStudio,
    CreateLocation, CreateRoom, CreateStudio, LocationCreated, LocationInfo, OpenStudio, Places,
    RoomCreated, RoomInfo, StudioCreated, StudioInfo, StudioPlaces, Studios,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Location, Room, Studio};
use openmind_core::locale::Locale;
use openmind_core::slug::Slug;
use openmind_core::studio::{StudioState, StudioStyle};
use openmind_core::zone::Zone;
use openmind_ports::repos::places::{LocationRow, RoomRow, StudioRow};
use openmind_ports::repos::schedule::UsedBy;
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};
use crate::plan::check_unused;
use crate::sales::lists::sees_some_sales;

const MOST_LINES: usize = 3;
const LONGEST_LINE: usize = 120;
/// More than any room holds, so a slip of the finger is noticed.
pub const MOST_PLACES: u32 = 10_000;

/// Studios themselves are for owners and admins.
fn runs_company() -> Need {
    Need::Strong(Box::new(Need::Can(Permission::CompanyEdit, Scope::Company)))
}

/// What is inside a studio is also for its manager.
fn runs(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::OfferEdit, Scope::Studio(studio.clone()))
}

pub fn kept(saved: Saved) -> Result<(), ProblemCode> {
    match saved {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile),
    }
}

fn note(studio: &Id<Studio>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let studio = studio.clone();
    let event = DomainEvent::StudioChanged { studio };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn info(row: &StudioRow, locations: &[LocationRow]) -> StudioInfo {
    let own = locations
        .iter()
        .filter(|location| location.studio == row.id);
    let own = own.map(|location| LocationInfo {
        location_id: location.id.clone(),
        name: location.name.clone(),
        address: location.address.clone(),
        version: location.version,
    });
    StudioInfo {
        studio_id: row.id.clone(),
        slug: row.slug.as_str().to_owned(),
        name: row.name.clone(),
        style: row.style,
        time_zone: row.time_zone.name().to_owned(),
        language: row.locale.as_str().to_owned(),
        locations: own.collect(),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListStudios {}

impl Query for ListStudios {
    type Answer = Studios;
    const FACTS: Facts = Facts {
        name: "list_studios",
        path: "/api/v1/studios",
        title: "The studios",
        description: "The open studios with their addresses.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Studios, Stop> {
        let locations = repos.places().locations()?;
        let rows = repos.places().studios()?.into_iter();
        let open = rows.filter(|row| row.state == StudioState::Open);
        Ok(Studios {
            items: open.map(|row| info(&row, &locations)).collect(),
        })
    }
}

fn places_of(row: &StudioRow, locations: &[LocationRow], rooms: &[RoomRow]) -> StudioPlaces {
    let studio = info(row, locations);
    let here = |room: &&RoomRow| {
        let mut own = studio.locations.iter();
        own.any(|location| location.location_id == room.location)
    };
    let rooms = rooms.iter().filter(here).map(|room| RoomInfo {
        room_id: room.id.clone(),
        location_id: room.location.clone(),
        name: room.name.clone(),
        capacity: room.capacity,
        version: room.version,
    });
    StudioPlaces {
        rooms: rooms.collect(),
        state: row.state,
        version: row.version,
        studio,
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPlaces {}

impl Query for ListPlaces {
    type Answer = Places;
    const FACTS: Facts = Facts {
        name: "list_places",
        path: "/api/v1/places",
        title: "Studios and rooms",
        description: "Every studio with its addresses and rooms, also those that are not open.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        // The sales of a studio stay to be seen after it closed.
        Need::AnyOf(vec![
            Need::CanSomewhere(Permission::ScheduleView),
            sees_some_sales(),
        ])
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Places, Stop> {
        let (locations, rooms) = (repos.places().locations()?, repos.places().rooms()?);
        let studios = repos.places().studios()?;
        let items = studios.iter().map(|row| places_of(row, &locations, &rooms));
        Ok(Places {
            items: items.collect(),
        })
    }
}

/// What a person says about a studio.
struct Said<'a> {
    name: &'a str,
    time_zone: &'a str,
    language: &'a str,
}

struct Described {
    name: String,
    time_zone: Zone,
    locale: Locale,
}

/// `own` is the studio itself, whose name is not taken.
fn checked(
    said: &Said<'_>,
    own: Option<&Id<Studio>>,
    studios: &[StudioRow],
) -> Result<Described, Refusal> {
    let mut form = Form::default();
    let others = studios.iter().filter(|other| Some(&other.id) != own);
    let name = form.new_name("name", said.name, others.map(|other| other.name.as_str()));
    let time_zone = form.read("time_zone", said.time_zone);
    let locale = form.read("language", said.language);
    form.finish()?;
    Ok(Described {
        name,
        time_zone: time_zone?,
        locale: locale?,
    })
}

fn studio(id: &Id<Studio>, repos: &dyn Repos) -> Result<StudioRow, Stop> {
    let mut rows = repos.places().studios()?.into_iter();
    Ok(rows
        .find(|row| row.id == *id)
        .ok_or(ProblemCode::NotFound)?)
}

impl Command for CreateStudio {
    type Done = StudioCreated;
    const FACTS: Facts = Facts {
        name: "create_studio",
        path: "/api/v1/studios/create",
        title: "Add a studio",
        description: "Adds a studio. Only staff see it until it is opened.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            name: "Harbour Yoga North".to_owned(),
            style: StudioStyle::Both,
            time_zone: "America/New_York".to_owned(),
            language: "en".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        runs_company()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StudioCreated, Stop> {
        let said = Said {
            name: &self.name,
            time_zone: &self.time_zone,
            language: &self.language,
        };
        let others = repos.places().studios()?;
        let described = checked(&said, None, &others)?;
        let otherwise: Slug = "studio".parse().map_err(|_| ProblemCode::Unavailable)?;
        let taken: Vec<_> = others.into_iter().map(|other| other.slug).collect();
        let row = StudioRow {
            id: ask.new_id()?,
            slug: Slug::of(&described.name, &otherwise).apart_from(&taken),
            name: described.name,
            style: self.style,
            time_zone: described.time_zone,
            locale: described.locale,
            state: StudioState::Setup,
            version: 1,
        };
        repos.places().add_studio(&row, ask.now)?;
        note(&row.id, repos, ask)?;
        Ok(StudioCreated { studio_id: row.id })
    }
}

impl Command for ChangeStudio {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_studio",
        path: "/api/v1/studios/change",
        title: "Change a studio",
        description: "Replaces a studio's name, style, time zone and language. Its address on the web stays.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            name: "Harbour Yoga North".to_owned(),
            style: StudioStyle::Both,
            time_zone: "America/New_York".to_owned(),
            language: "en".to_owned(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_company()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let said = Said {
            name: &self.name,
            time_zone: &self.time_zone,
            language: &self.language,
        };
        let row = studio(&self.studio_id, repos)?;
        let described = checked(&said, Some(&row.id), &repos.places().studios()?)?;
        if described.time_zone != row.time_zone {
            // What is planned would be held at another time than people were told.
            check_unused(UsedBy::Studio(&row.id), repos, ask)?;
        }
        let row = StudioRow {
            name: described.name,
            style: self.style,
            time_zone: described.time_zone,
            locale: described.locale,
            version: self.version,
            ..row
        };
        kept(repos.places().change_studio(&row)?)?;
        note(&row.id, repos, ask)
    }
}

impl Command for OpenStudio {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "open_studio",
        path: "/api/v1/studios/open",
        title: "Open a studio",
        description: "Shows a studio to everyone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_company()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let studio = studio(&self.studio_id, repos)?.id;
        repos.places().set_state(&studio, StudioState::Open)?;
        let event = DomainEvent::StudioOpened { studio };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for CloseStudio {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "close_studio",
        path: "/api/v1/studios/close",
        title: "Close a studio",
        description: "Hides a studio. It can be opened again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_company()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let studio = studio(&self.studio_id, repos)?.id;
        check_unused(UsedBy::Studio(&studio), repos, ask)?;
        repos.places().set_state(&studio, StudioState::Closed)?;
        let event = DomainEvent::StudioClosed { studio };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// Two letters, as countries have them.
fn is_country(text: &str) -> bool {
    text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_uppercase())
}

fn read_address(form: &mut Form, address: &Address) -> Address {
    let lines = address.lines.iter();
    let lines: Vec<_> = lines
        .map(|line| form.maybe_text("address.lines", line, LONGEST_LINE))
        .filter(|line| !line.is_empty())
        .collect();
    form.check("address.lines", (1..=MOST_LINES).contains(&lines.len()));
    form.check("address.country", is_country(&address.country));
    Address {
        lines,
        city: form.text("address.city", &address.city, LONGEST_NAME),
        region: form.maybe_text("address.region", &address.region, LONGEST_NAME),
        postal_code: form.maybe_text("address.postal_code", &address.postal_code, LONGEST_NAME),
        country: address.country.clone(),
    }
}

/// A location of this studio. The permission was asked for the studio, so one of another studio is
/// not found.
fn location(
    id: &Id<Location>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<LocationRow, Stop> {
    let mut rows = repos.places().locations()?.into_iter();
    let row = rows.find(|row| row.id == *id && row.studio == *studio);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

fn example_address() -> Address {
    Address {
        lines: vec!["1 Harbour Street".to_owned()],
        city: "Harbour".to_owned(),
        region: String::new(),
        postal_code: String::new(),
        country: "US".to_owned(),
    }
}

impl Command for CreateLocation {
    type Done = LocationCreated;
    const FACTS: Facts = Facts {
        name: "create_location",
        path: "/api/v1/locations/create",
        title: "Add an address",
        description: "Adds an address to a studio.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            name: "Harbour Street".to_owned(),
            address: example_address(),
        }
    }

    fn needs(&self) -> Need {
        runs(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LocationCreated, Stop> {
        let studio = studio(&self.studio_id, repos)?.id;
        let mut form = Form::default();
        let row = LocationRow {
            id: ask.new_id()?,
            studio,
            name: form.text("name", &self.name, LONGEST_NAME),
            address: read_address(&mut form, &self.address),
            version: 1,
        };
        form.finish()?;
        repos.places().add_location(&row)?;
        note(&row.studio, repos, ask)?;
        Ok(LocationCreated {
            location_id: row.id,
        })
    }
}

impl Command for ChangeLocation {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_location",
        path: "/api/v1/locations/change",
        title: "Change an address",
        description: "Replaces the name and the address of a location.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            location_id: Id::example(1),
            name: "Harbour Street".to_owned(),
            address: example_address(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = location(&self.location_id, &self.studio_id, repos)?;
        let mut form = Form::default();
        let row = LocationRow {
            name: form.text("name", &self.name, LONGEST_NAME),
            address: read_address(&mut form, &self.address),
            version: self.version,
            ..row
        };
        form.finish()?;
        kept(repos.places().change_location(&row)?)?;
        note(&row.studio, repos, ask)
    }
}

impl Command for ArchiveLocation {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_location",
        path: "/api/v1/locations/archive",
        title: "Remove an address",
        description: "Removes a location and its rooms.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            location_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = location(&self.location_id, &self.studio_id, repos)?;
        let rooms = repos.places().rooms()?.into_iter();
        for room in rooms.filter(|room| room.location == row.id) {
            check_unused(UsedBy::Room(&room.id), repos, ask)?;
        }
        repos.places().archive_location(&row.id, ask.now)?;
        note(&row.studio, repos, ask)
    }
}

fn room(id: &Id<Room>, studio: &Id<Studio>, repos: &dyn Repos) -> Result<RoomRow, Stop> {
    let mut rows = repos.places().rooms()?.into_iter();
    let row = rows
        .find(|row| row.id == *id)
        .ok_or(ProblemCode::NotFound)?;
    location(&row.location, studio, repos)?;
    Ok(row)
}

/// The room `row` with a name that no other room of its location has.
fn named(
    (name, capacity): (&str, u32),
    row: RoomRow,
    rooms: &[RoomRow],
) -> Result<RoomRow, Refusal> {
    let mut form = Form::default();
    let others = rooms
        .iter()
        .filter(|other| other.location == row.location && other.id != row.id);
    let name = form.new_name("name", name, others.map(|other| other.name.as_str()));
    form.check("capacity", (1..=MOST_PLACES).contains(&capacity));
    form.finish()?;
    Ok(RoomRow {
        name,
        capacity,
        ..row
    })
}

impl Command for CreateRoom {
    type Done = RoomCreated;
    const FACTS: Facts = Facts {
        name: "create_room",
        path: "/api/v1/rooms/create",
        title: "Add a room",
        description: "Adds a room to a location.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            location_id: Id::example(1),
            name: "Main room".to_owned(),
            capacity: 16,
        }
    }

    fn needs(&self) -> Need {
        runs(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RoomCreated, Stop> {
        let location = location(&self.location_id, &self.studio_id, repos)?;
        let new = RoomRow {
            id: ask.new_id()?,
            location: location.id,
            name: String::new(),
            capacity: self.capacity,
            version: 1,
        };
        let row = named((&self.name, self.capacity), new, &repos.places().rooms()?)?;
        repos.places().add_room(&row)?;
        note(&location.studio, repos, ask)?;
        Ok(RoomCreated { room_id: row.id })
    }
}

impl Command for ChangeRoom {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_room",
        path: "/api/v1/rooms/change",
        title: "Change a room",
        description: "Replaces the name of a room and how many people fit.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            room_id: Id::example(1),
            name: "Main room".to_owned(),
            capacity: 16,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = RoomRow {
            version: self.version,
            ..room(&self.room_id, &self.studio_id, repos)?
        };
        let row = named((&self.name, self.capacity), row, &repos.places().rooms()?)?;
        kept(repos.places().change_room(&row)?)?;
        note(&self.studio_id, repos, ask)
    }
}

impl Command for ArchiveRoom {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_room",
        path: "/api/v1/rooms/archive",
        title: "Remove a room",
        description: "Removes a room. What was held there stays in the history.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            room_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = room(&self.room_id, &self.studio_id, repos)?;
        check_unused(UsedBy::Room(&row.id), repos, ask)?;
        repos.places().archive_room(&row.id, ask.now)?;
        note(&self.studio_id, repos, ask)
    }
}
