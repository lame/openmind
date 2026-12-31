//! Private sessions at the client's place. The address is stored sealed. The client sees it, and so
//! do the staff of a session there, but no program and no agent, and it is in no list.

use jiff::SignedDuration;
use openmind_contract::homes::{
    AddClientPlace, AddMyPlace, Address, ClientPlaceInfo, ClientPlaces, GetVisitAddress,
    ListClientPlaces, ListMyPlaces, MyPlace, MyPlaces, PlaceAdded, RemoveClientPlace,
    RemoveMyPlace, SetTravelTime, TravelTimeSet, VisitAddress,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Scope};
use openmind_core::appointment::HeldAt;
use openmind_core::id::{ClientPlace, Id, Person, Studio};
use openmind_core::keys::Purpose;
use openmind_core::schedule::SessionState;
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::homes::HomeRow;

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::appointments::standing::not_free_at;
use crate::booking::{Place, leads_it, sees_who_comes, works_the_desk};
use crate::family::on_behalf_of;
use crate::form::Form;
use crate::plan::setting;
use crate::run::require;

const LONGEST_LABEL: usize = 60;
const LONGEST_ADDRESS: usize = 500;
pub const LONGEST_TRAVEL: u16 = 240;
const MOST_PLACES: usize = 10;
/// After a session its staff can still look something up.
const STAYS_VISIBLE: SignedDuration = SignedDuration::from_hours(24);

/// Where this option is held for this person: at one of their places if it is held at home, and at
/// none if it is not. Which place is said
/// on our own pages only, never on a website.
pub fn home(
    option: &OptionRow,
    asked: Option<&Id<ClientPlace>>,
    person: &Id<Person>,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<Option<HomeRow>, Stop> {
    let wrong = || Stop::from(Refusal::wrong("client_place_id"));
    if option.held_at != HeldAt::Client {
        return if asked.is_none() {
            Ok(None)
        } else {
            Err(wrong())
        };
    }
    if ask.is_from_elsewhere() {
        return Err(ask.on_our_pages("/book"));
    }
    let home = asked.map(|id| repos.homes().home(id)).transpose()?;
    let home = home.flatten().filter(|home| home.person == *person);
    home.map(Some).ok_or_else(wrong)
}

fn open(home: &HomeRow, ask: &Ask<'_>) -> Result<Address, DbFault> {
    let root = &ask.secrets.root;
    let address = root.open(Purpose::HomeAddress, home.id.as_str(), &home.address);
    let column = "address_sealed";
    address
        .map(Address)
        .map_err(|_| DbFault::Corrupt { column })
}

/// What is kept of a place.
struct Said<'a> {
    person: Id<Person>,
    label: &'a str,
    address: &'a Address,
    travel_minutes: u16,
}

fn add(said: Said<'_>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PlaceAdded, Stop> {
    let mut form = Form::default();
    let label = form.text("label", said.label, LONGEST_LABEL);
    let address = form.lines("address", said.address.0.reveal(), LONGEST_ADDRESS);
    form.must_be_there("address", &address);
    form.check("travel_minutes", said.travel_minutes <= LONGEST_TRAVEL);
    form.finish()?;
    let client = repos.directory().get(&said.person)?;
    if client.is_none_or(|person| person.presence != Presence::Active) {
        return Err(ProblemCode::NotFound.into());
    }
    if repos.homes().homes_of(&said.person)?.len() >= MOST_PLACES {
        return Err(Refusal::wrong("label").into());
    }
    let id: Id<ClientPlace> = ask.new_id()?;
    let root = &ask.secrets.root;
    let plain = Secret::new(address);
    let sealed = root
        .seal(Purpose::HomeAddress, id.as_str(), &plain, ask.random())
        .map_err(|_| DbFault::TooLarge)?;
    repos.homes().add_home(&HomeRow {
        id: id.clone(),
        person: said.person,
        label,
        address: sealed,
        travel_minutes: said.travel_minutes,
    })?;
    Ok(PlaceAdded {
        client_place_id: id,
    })
}

fn example_address() -> Address {
    Address(Secret::new("1 Example Street, second bell".to_owned()))
}

impl Command for AddMyPlace {
    type Done = PlaceAdded;
    const FACTS: Facts = Facts {
        name: "add_my_place",
        path: "/api/v1/me/places/add",
        title: "Keep a place of mine",
        description: "Keeps an address of the person who asks, or of someone they look after, for private sessions that are held at the client's place. Only they and the staff of a session there see it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            person_id: None,
            label: "Home".to_owned(),
            address: example_address(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PlaceAdded, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let said = Said {
            label: &self.label,
            address: &self.address,
            // Staff say how long the way is. Until then it is as long as the longest they know.
            travel_minutes: repos.homes().longest_way(&person)?,
            person,
        };
        add(said, repos, ask)
    }
}

fn remove(home: &HomeRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    if repos.homes().is_visited(&home.id, ask.now)? {
        return Err(ProblemCode::InUse.into());
    }
    repos.homes().remove_home(&home.id, ask.now)?;
    Ok(Done {})
}

/// Instructors look after their own clients, the desk after all.
fn check_client(
    client: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if require(ask.actor, &works_the_desk(studio)).is_ok() {
        return Ok(());
    }
    if repos.homes().is_client_of(client, ask.person()?)? {
        return Ok(());
    }
    Err(ProblemCode::NotFound.into())
}

/// The same for the rules of who may do what.
fn of_client(
    client: Option<&Id<Person>>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<About, Stop> {
    let mut about = About::at(Scope::Studio(studio.clone()));
    if let (Some(client), Ok(caller)) = (client, ask.person())
        && repos.homes().is_client_of(client, caller)?
    {
        about.leads.push(caller.clone());
    }
    Ok(about)
}

impl Command for RemoveMyPlace {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_my_place",
        path: "/api/v1/me/places/remove",
        title: "Remove a place of mine",
        description: "Deletes an address for good. It is refused while something is booked or asked for there.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            client_place_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.homes().home(&self.client_place_id)?;
        about::of_owner(row.map(|row| row.person), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let home = repos.homes().home(&self.client_place_id)?;
        let home = home.ok_or(ProblemCode::NotFound)?;
        on_behalf_of(Some(&home.person), repos, ask)?;
        remove(&home, repos, ask)
    }
}

impl Command for RemoveClientPlace {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_client_place",
        path: "/api/v1/people/places/remove",
        title: "Remove a place of a client",
        description: "Deletes an address of a client for good. It is refused while something is booked or asked for there.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            client_place_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let home = repos.homes().home(&self.client_place_id)?;
        remove(&home.ok_or(ProblemCode::NotFound)?, repos, ask)
    }
}

impl Query for ListMyPlaces {
    type Answer = MyPlaces;
    const FACTS: Facts = Facts {
        name: "list_my_places",
        path: "/api/v1/me/places",
        title: "My places",
        description: "The addresses that the person who asks, or someone they look after, keeps for private sessions at their place.",
        from: CalledFrom::OwnPages,
        scope: None,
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyPlaces, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let mut items = Vec::new();
        for home in repos.homes().homes_of(&person)? {
            items.push(MyPlace {
                address: open(&home, ask)?,
                client_place_id: home.id,
                label: home.label,
            });
        }
        Ok(MyPlaces { items })
    }
}

impl Command for AddClientPlace {
    type Done = PlaceAdded;
    const FACTS: Facts = Facts {
        name: "add_client_place",
        path: "/api/v1/people/places/add",
        title: "Keep a place of a client",
        description: "Keeps an address of a client for private sessions that are held there, and how long the way takes. Afterwards only the client and the staff of a session there see the address.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            label: "Home".to_owned(),
            address: example_address(),
            travel_minutes: 20,
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PlaceAdded, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let said = Said {
            person: self.person_id.clone(),
            label: &self.label,
            address: &self.address,
            travel_minutes: self.travel_minutes,
        };
        add(said, repos, ask)
    }
}

impl Command for SetTravelTime {
    type Done = TravelTimeSet;
    const FACTS: Facts = Facts {
        name: "set_travel_time",
        path: "/api/v1/people/places/travel",
        title: "Say how long the way to a client takes",
        description: "Sets the minutes that the calendar of the instructor is blocked before and after a private session at a client's place. What is booked keeps the time it has. It is refused while a time there is offered. The answer names the days on which a standing time there cannot be, now that the way is longer. Instructors can do it for their own clients.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            client_place_id: Id::example(1),
            travel_minutes: 20,
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let home = repos.homes().home(&self.client_place_id)?;
        let client = home.map(|home| home.person);
        of_client(client.as_ref(), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TravelTimeSet, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let home = repos.homes().home(&self.client_place_id)?;
        let home = home.ok_or(ProblemCode::NotFound)?;
        check_client(&home.person, &self.studio_id, repos, ask)?;
        // What is offered is kept as it was, so the client's yes always counts.
        if repos.homes().is_offered(&home.id, ask.now)? {
            return Err(ProblemCode::InUse.into());
        }
        if self.travel_minutes > LONGEST_TRAVEL {
            return Err(Refusal::wrong("travel_minutes").into());
        }
        repos.homes().set_travel(&home.id, self.travel_minutes)?;
        Ok(TravelTimeSet {
            not_free: not_free_at(&home, repos, ask)?,
        })
    }
}

impl Query for ListClientPlaces {
    type Answer = ClientPlaces;
    const FACTS: Facts = Facts {
        name: "list_client_places",
        path: "/api/v1/people/places",
        title: "The places of a client",
        description: "What a client calls the places where private sessions can be held, and how long the way takes. Without the addresses. Instructors see those of their own clients.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        of_client(Some(&self.person_id), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClientPlaces, Stop> {
        setting(&self.studio_id, repos, ask)?;
        check_client(&self.person_id, &self.studio_id, repos, ask)?;
        let homes = repos.homes().homes_of(&self.person_id)?.into_iter();
        let items = homes.map(|home| ClientPlaceInfo {
            client_place_id: home.id,
            label: home.label,
            travel_minutes: home.travel_minutes,
        });
        Ok(ClientPlaces {
            items: items.collect(),
        })
    }
}

impl Query for GetVisitAddress {
    type Answer = VisitAddress;
    const FACTS: Facts = Facts {
        name: "get_visit_address",
        path: "/api/v1/appointments/address",
        title: "Where a private session is",
        description: "The address of a private session at the client's place, for its instructor and the desk, until a day after its end.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::in_session(&self.session_id, &self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<VisitAddress, Stop> {
        let session = repos.schedule().session(&self.session_id)?;
        let session = session.filter(|session| session.studio == self.studio_id);
        let place = Place::of(session.ok_or(ProblemCode::NotFound)?, repos)?;
        leads_it(&place, ask)?;
        let session = &place.session;
        let is_past = ask.now.duration_since(session.slot.ends_at) > STAYS_VISIBLE;
        if session.state == SessionState::Cancelled || is_past {
            return Err(ProblemCode::NotOpen.into());
        }
        let id = session.private.as_ref().and_then(|one| one.home.as_ref());
        let home = id.map(|id| repos.homes().home(id)).transpose()?.flatten();
        let home = home.ok_or(ProblemCode::NotFound)?;
        Ok(VisitAddress {
            address: open(&home, ask)?,
            label: home.label,
        })
    }
}
