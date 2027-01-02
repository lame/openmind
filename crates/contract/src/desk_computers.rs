//! Computers at the front desk that stay ready, and the PINs with which people come in there.

use jiff::Timestamp;
use openmind_core::desk_computer::DeskPin;
use openmind_core::id::{DeskComputer, Id, Person, Studio};
use openmind_core::secret::Secret;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed, Within};

/// Makes this browser a computer of the desk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegisterDeskComputer {
    pub studio_id: Id<Studio>,
    /// Such as `Front desk`.
    pub name: Line<1, 80>,
    /// After so long without a touch it locks itself.
    pub lock_minutes: Within<u32, 5, 60>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskComputerRegistered {
    pub desk_computer_id: Id<DeskComputer>,
    /// For the browser alone: whoever is at it, and the computer itself.
    #[serde(skip)]
    pub cookies: Option<(Secret, Secret)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskComputers {
    pub items: Vec<DeskComputerInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskComputerInfo {
    pub desk_computer_id: Id<DeskComputer>,
    pub name: String,
    pub lock_minutes: u32,
    #[schemars(with = "String")]
    pub added_at: Timestamp,
    /// When someone last came in there.
    #[schemars(with = "String")]
    pub used_at: Timestamp,
    /// There were too many wrong PINs, so it takes none until someone opens it.
    pub shut: bool,
    /// The first name of whoever is at it now.
    pub at_it: Option<String>,
    /// The one that asks.
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeDeskComputer {
    pub studio_id: Id<Studio>,
    pub desk_computer_id: Id<DeskComputer>,
    pub name: Line<1, 80>,
    pub lock_minutes: Within<u32, 5, 60>,
}

/// It takes PINs again after too many wrong ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenDeskComputer {
    pub studio_id: Id<Studio>,
    pub desk_computer_id: Id<DeskComputer>,
}

/// From now on it is a browser like any other, and whoever is at it is signed out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndDeskComputer {
    pub studio_id: Id<Studio>,
    pub desk_computer_id: Id<DeskComputer>,
}

/// What a computer of the desk shows while nobody is at it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Desk {
    /// Nothing in any other browser.
    pub computer: Option<DeskShown>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskShown {
    pub name: String,
    pub shut: bool,
    /// Who can come in there with a PIN.
    pub people: Vec<DeskPerson>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskPerson {
    pub person_id: Id<Person>,
    /// The first name, with a letter of the family name where two share it.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnlockDesk {
    pub person_id: Id<Person>,
    pub pin: Typed<DeskPin>,
}

/// Someone touched the computer, so it does not lock itself yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StayAtDesk {}

/// Sets the PIN of whoever asks, or another one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetDeskPin {
    /// Six digits that are not among the first anyone would try.
    pub pin: Typed<DeskPin>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveDeskPin {}

/// The computer of the desk at which someone is now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AtDesk {
    pub computer: String,
    pub studio_id: Id<Studio>,
    pub lock_minutes: u32,
    /// Whether all that their role allows is open, and not only the work at the desk.
    pub full: bool,
    /// Until when, if they came in with a PIN and showed a second factor since.
    #[schemars(with = "Option<String>")]
    pub full_until: Option<Timestamp>,
}
