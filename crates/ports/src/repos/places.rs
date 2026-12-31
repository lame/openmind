//! Studios, their addresses, and the rooms there.

use jiff::Timestamp;
use openmind_contract::places::Address;
use openmind_core::booking::policy::BookingPolicy;
use openmind_core::desk::DeskPolicy;
use openmind_core::id::{Id, Location, Merchant, Room, Studio};
use openmind_core::locale::Locale;
use openmind_core::slug::Slug;
use openmind_core::studio::{StudioState, StudioStyle};
use openmind_core::substitute::SubstitutePolicy;
use openmind_core::zone::Zone;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioRow {
    pub id: Id<Studio>,
    pub slug: Slug,
    pub name: String,
    pub style: StudioStyle,
    pub time_zone: Zone,
    pub locale: Locale,
    pub state: StudioState,
    pub version: u32,
}

/// Who takes the money of a studio, and what it decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioRules {
    pub merchant: Id<Merchant>,
    pub booking: BookingPolicy,
    pub substitutes: SubstitutePolicy,
    pub desk: DeskPolicy,
    /// That of the studio.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocationRow {
    pub id: Id<Location>,
    pub studio: Id<Studio>,
    pub name: String,
    pub address: Address,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRow {
    pub id: Id<Room>,
    pub location: Id<Location>,
    pub name: String,
    pub capacity: u32,
    pub version: u32,
}

/// The lists leave out what is archived. A change writes only if the version is still that of the
/// row, and adds one to it.
pub trait PlaceRepo {
    /// In the order they were made.
    fn studios(&self) -> Result<Vec<StudioRow>, DbFault>;
    /// With the first merchant of the company.
    fn add_studio(&self, studio: &StudioRow, at: Timestamp) -> Result<(), DbFault>;
    /// Everything but the slug and the state.
    fn change_studio(&self, studio: &StudioRow) -> Result<Saved, DbFault>;
    /// `None` for a studio that is not there.
    fn rules(&self, studio: &Id<Studio>) -> Result<Option<StudioRules>, DbFault>;
    /// Writes only if the version is still that of the rules, and adds one to it.
    fn set_booking_policy(
        &self,
        studio: &Id<Studio>,
        policy: &BookingPolicy,
        version: u32,
    ) -> Result<Saved, DbFault>;
    /// The same for the part about substitutes.
    fn set_substitute_policy(
        &self,
        studio: &Id<Studio>,
        policy: SubstitutePolicy,
        version: u32,
    ) -> Result<Saved, DbFault>;
    /// The same for what the desk may do without a manager.
    fn set_desk_policy(
        &self,
        studio: &Id<Studio>,
        policy: DeskPolicy,
        version: u32,
    ) -> Result<Saved, DbFault>;
    fn set_state(&self, studio: &Id<Studio>, state: StudioState) -> Result<(), DbFault>;

    fn locations(&self) -> Result<Vec<LocationRow>, DbFault>;
    fn add_location(&self, location: &LocationRow) -> Result<(), DbFault>;
    fn change_location(&self, location: &LocationRow) -> Result<Saved, DbFault>;
    /// With its rooms.
    fn archive_location(&self, location: &Id<Location>, at: Timestamp) -> Result<(), DbFault>;

    fn rooms(&self) -> Result<Vec<RoomRow>, DbFault>;
    fn add_room(&self, room: &RoomRow) -> Result<(), DbFault>;
    fn change_room(&self, room: &RoomRow) -> Result<Saved, DbFault>;
    fn archive_room(&self, room: &Id<Room>, at: Timestamp) -> Result<(), DbFault>;
}
