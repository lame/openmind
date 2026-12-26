//! Places of a client, where a private session can be held when the instructor travels.

use jiff::civil::Date;
use openmind_core::id::{ClientPlace, Id, Person, Session, Studio};
use openmind_core::secret::Secret;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where someone lives. It is never printed, and stored only sealed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(pub Secret);

impl Serialize for Address {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.0.reveal())
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from).map(|text| Self(Secret::new(text)))
    }
}

impl JsonSchema for Address {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Address".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(generator)
    }
}

/// Keeps a place of the caller, or of someone they look after.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddMyPlace {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// What they call it, such as "Home". Staff see it.
    #[schemars(length(max = 60))]
    pub label: String,
    /// With all that is needed to find the door. At most 500 characters.
    pub address: Address,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlaceAdded {
    pub client_place_id: Id<ClientPlace>,
}

/// Forgets the address for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMyPlace {
    pub client_place_id: Id<ClientPlace>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyPlaces {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyPlace {
    pub client_place_id: Id<ClientPlace>,
    pub label: String,
    pub address: Address,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyPlaces {
    pub items: Vec<MyPlace>,
}

/// The same for a client, by the desk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddClientPlace {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    #[schemars(length(max = 60))]
    pub label: String,
    pub address: Address,
    /// How long the way there takes. It is also added for the way back.
    #[serde(default)]
    #[schemars(range(max = 240))]
    pub travel_minutes: u16,
}

/// How long the way to a client takes, from now on. What is booked keeps the time it has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTravelTime {
    pub studio_id: Id<Studio>,
    pub client_place_id: Id<ClientPlace>,
    #[schemars(range(max = 240))]
    pub travel_minutes: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TravelTimeSet {
    /// Days of the next four months on which a standing time there cannot be.
    #[schemars(with = "Vec<String>")]
    pub not_free: Vec<Date>,
}

/// Deletes the address for good, such as one that was written down wrong.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveClientPlace {
    pub studio_id: Id<Studio>,
    pub client_place_id: Id<ClientPlace>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientPlaces {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
}

/// Without the address, which only the staff of a session there see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientPlaceInfo {
    pub client_place_id: Id<ClientPlace>,
    pub label: String,
    pub travel_minutes: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientPlaces {
    pub items: Vec<ClientPlaceInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetVisitAddress {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VisitAddress {
    pub label: String,
    pub address: Address,
}
