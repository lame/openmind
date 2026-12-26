//! Studios, the addresses they have, and the rooms there.

use openmind_core::id::{Id, Location, Room, Studio};
use openmind_core::studio::{StudioState, StudioStyle};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The studios that are open, for everyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Studios {
    pub items: Vec<StudioInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StudioInfo {
    pub studio_id: Id<Studio>,
    pub slug: String,
    pub name: String,
    pub style: StudioStyle,
    /// Its own clock, such as `America/New_York`.
    pub time_zone: String,
    pub language: String,
    pub locations: Vec<LocationInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LocationInfo {
    pub location_id: Id<Location>,
    pub name: String,
    pub address: Address,
    /// To send with its next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Address {
    /// The street and number, and what else stands above the city.
    #[schemars(length(min = 1, max = 3))]
    pub lines: Vec<String>,
    pub city: String,
    /// A state or province, where addresses have one.
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub postal_code: String,
    /// Two letters, such as `US`.
    pub country: String,
}

/// Every studio with its rooms, for staff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Places {
    pub items: Vec<StudioPlaces>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StudioPlaces {
    pub studio: StudioInfo,
    pub state: StudioState,
    /// To send with the next change of the studio.
    pub version: u32,
    pub rooms: Vec<RoomInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RoomInfo {
    pub room_id: Id<Room>,
    pub location_id: Id<Location>,
    pub name: String,
    pub capacity: u32,
    /// To send with its next change.
    pub version: u32,
}

/// Adds a studio. Only staff see it until it is opened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateStudio {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub style: StudioStyle,
    pub time_zone: String,
    pub language: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StudioCreated {
    pub studio_id: Id<Studio>,
}

/// Replaces what is said about a studio. Its address on the web stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeStudio {
    pub studio_id: Id<Studio>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub style: StudioStyle,
    pub time_zone: String,
    pub language: String,
    pub version: u32,
}

/// Shows a studio to everyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenStudio {
    pub studio_id: Id<Studio>,
}

/// Hides a studio for good, or until it is opened again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseStudio {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateLocation {
    pub studio_id: Id<Studio>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub address: Address,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LocationCreated {
    pub location_id: Id<Location>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeLocation {
    pub studio_id: Id<Studio>,
    pub location_id: Id<Location>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub address: Address,
    pub version: u32,
}

/// Its rooms go with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveLocation {
    pub studio_id: Id<Studio>,
    pub location_id: Id<Location>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateRoom {
    pub studio_id: Id<Studio>,
    pub location_id: Id<Location>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// How many people fit.
    #[schemars(range(min = 1, max = 10_000))]
    pub capacity: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RoomCreated {
    pub room_id: Id<Room>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRoom {
    pub studio_id: Id<Studio>,
    pub room_id: Id<Room>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[schemars(range(min = 1, max = 10_000))]
    pub capacity: u32,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveRoom {
    pub studio_id: Id<Studio>,
    pub room_id: Id<Room>,
}
