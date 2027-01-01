//! Studios, addresses and rooms.

use openmind_contract::places::{
    Address, ArchiveLocation, ArchiveRoom, ChangeLocation, ChangeRoom, ChangeStudio, CloseStudio,
    CreateLocation, CreateRoom, CreateStudio, LocationCreated, OpenStudio, Places, RoomCreated,
    StudioCreated, Studios,
};
use openmind_core::id::{Location, Room};
use openmind_core::studio::StudioState;

use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::places::{ListPlaces, ListStudios};

type StudioId = Id<openmind_core::id::Studio>;

impl Office {
    fn open_names(&self) -> Vec<String> {
        let studios: Studios = read(self.look::<ListStudios>(BO));
        studios.items.into_iter().map(|one| one.name).collect()
    }

    fn places(&self) -> Places {
        read(self.look::<ListPlaces>(ANA))
    }

    fn location(&self, by: u8, studio: u8) -> Outcome {
        let create = CreateLocation {
            studio_id: id(studio),
            ..CreateLocation::example()
        };
        self.act(by, &create)
    }

    fn room(&self, location: &Id<Location>, name: &str) -> Outcome {
        let create = CreateRoom {
            studio_id: id(1),
            location_id: location.clone(),
            name: name.to_owned().into(),
            capacity: 12.into(),
        };
        self.act(ANA, &create)
    }

    /// A location of the first studio with one room.
    fn main_room(&self) -> (Id<Location>, Id<Room>) {
        let location: LocationCreated = read(self.location(ANA, 1));
        let room: RoomCreated = read(self.room(&location.location_id, "Main"));
        (location.location_id, room.room_id)
    }
}

#[test]
fn only_staff_see_a_studio_before_it_opens_and_after_it_closes() {
    let office = Office::open();
    let new: StudioCreated = read(office.act(ANA, &CreateStudio::example()));
    let studio_id: StudioId = new.studio_id;
    let north = "Harbour Yoga North".to_owned();
    assert!(!office.open_names().contains(&north));
    let state = || {
        let mut items = office.places().items.into_iter();
        items
            .find(|one| one.studio.studio_id == studio_id)
            .unwrap()
            .state
    };
    assert_eq!(state(), StudioState::Setup);
    let open = OpenStudio {
        studio_id: studio_id.clone(),
    };
    assert!(office.act(ANA, &open).is_ok());
    assert!(office.open_names().contains(&north));
    let close = CloseStudio {
        studio_id: studio_id.clone(),
    };
    assert!(office.act(ANA, &close).is_ok());
    assert!(!office.open_names().contains(&north));
    assert_eq!(state(), StudioState::Closed);
}

#[test]
fn a_studio_changes_its_name_and_clock_and_keeps_its_address_on_the_web() {
    let office = Office::open();
    let change = |name: &str, time_zone: &str| ChangeStudio {
        name: name.to_owned().into(),
        time_zone: time_zone.to_owned().into(),
        ..ChangeStudio::example()
    };
    let refused = office.act(ANA, &change("Other", "Mars/North"));
    assert_eq!(
        wrong(refused),
        [("time_zone".to_owned(), FieldCode::WrongForm)]
    );
    let refused = office.act(ANA, &change("a", "America/Chicago"));
    assert_eq!(wrong(refused), [("name".to_owned(), FieldCode::Taken)]);
    assert!(office.act(ANA, &change("Xi", "Europe/Madrid")).is_ok());
    let studios: Studios = read(office.look::<ListStudios>(BO));
    let xi = studios.items.iter().find(|one| one.name == "Xi").unwrap();
    assert_eq!(
        (xi.slug.as_str(), xi.time_zone.as_str()),
        ("x", "Europe/Madrid")
    );
    let late = office.act(ANA, &change("Xo", "Europe/Madrid"));
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn a_manager_runs_the_rooms_of_the_own_studio_only() {
    let office = Office::open();
    let (location, room) = office.main_room();
    assert_eq!(code(office.location(BO, 1)), Some(ProblemCode::NotAllowed));
    let other: StudioCreated = read(office.act(ANA, &CreateStudio::example()));
    let manages = openmind_contract::team::GiveRole {
        person_id: id(BO),
        role: openmind_contract::team::RoleChoice::Named {
            role: Role::Manager,
        },
        studio_id: Some(other.studio_id.clone()),
        email: None,
    };
    assert!(office.gives(ANA, manages).is_ok());
    assert_eq!(code(office.location(BO, 1)), Some(ProblemCode::NotAllowed));
    // Naming the own studio with a room of another does not open that room.
    let room = ArchiveRoom {
        studio_id: other.studio_id.clone(),
        room_id: room,
    };
    assert_eq!(code(office.act(BO, &room)), Some(ProblemCode::NotFound));
    let location = ArchiveLocation {
        studio_id: other.studio_id,
        location_id: location,
    };
    assert_eq!(code(office.act(BO, &location)), Some(ProblemCode::NotFound));
}

#[test]
fn an_address_is_checked_and_can_be_changed() {
    let office = Office::open();
    let (location_id, _) = office.main_room();
    let change = |address: Address| ChangeLocation {
        location_id: location_id.clone(),
        address,
        ..ChangeLocation::example()
    };
    let good = ChangeLocation::example().address;
    let bad = Address {
        lines: vec!["x".repeat(121).into()],
        city: String::new().into(),
        country: "usa".into(),
        ..good.clone()
    };
    let fields: Vec<_> = wrong(office.act(ANA, &change(bad)))
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    assert_eq!(fields, ["address.lines", "address.city", "address.country"]);
    let without_street = Address {
        lines: vec![" ".into()],
        ..good.clone()
    };
    let refused = wrong(office.act(ANA, &change(without_street)));
    assert_eq!(refused[0].0, "address.lines");
    let moved = Address {
        lines: vec!["2 Harbour Street".into()],
        ..good
    };
    // The spaces around what was typed are not kept.
    let typed = Address {
        country: format!(" {} ", moved.country.as_typed()).into(),
        ..moved.clone()
    };
    assert!(office.act(ANA, &change(typed)).is_ok());
    let studios: Studios = read(office.look::<ListStudios>(BO));
    let found = studios.items.iter().flat_map(|one| &one.locations);
    let found: Vec<_> = found.map(|one| (&one.address, one.version)).collect();
    assert_eq!(found, [(&moved, 2)]);
}

#[test]
fn a_room_has_its_own_name_and_leaves_with_its_address() {
    let office = Office::open();
    let (location, room) = office.main_room();
    let taken = office.room(&location, "MAIN");
    assert_eq!(wrong(taken), [("name".to_owned(), FieldCode::Taken)]);
    let change = |capacity| ChangeRoom {
        room_id: room.clone(),
        capacity,
        ..ChangeRoom::example()
    };
    let none = office.act(ANA, &change(0.into()));
    assert_eq!(wrong(none), [("capacity".to_owned(), FieldCode::WrongForm)]);
    assert!(office.act(ANA, &change(20.into())).is_ok());
    let rooms = |office: &Office| {
        let items = office.places().items.into_iter();
        let rooms = items.flat_map(|one| one.rooms);
        rooms
            .map(|one| (one.name, one.capacity))
            .collect::<Vec<_>>()
    };
    assert_eq!(rooms(&office), [("Main room".to_owned(), 20)]);
    let archive = ArchiveLocation {
        studio_id: id(1),
        location_id: location,
    };
    assert!(office.act(ANA, &archive).is_ok());
    assert_eq!(rooms(&office), []);
    let gone = office.act(ANA, &change(5.into()));
    assert_eq!(code(gone), Some(ProblemCode::NotFound));
}
