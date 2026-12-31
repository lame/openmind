//! The apps of others that the studio connects to its own account there.

use jiff::Timestamp;
use openmind_core::day_blocks::WorkHours;
use openmind_core::id::{Challenge, Connection, Id};
use openmind_core::linked::{AppProvider, LinkState, LinkTrouble, LinkedApp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Connections {
    /// This is a deployment for tests. It still writes in the account that is connected here.
    pub is_test: bool,
    /// Every app there could be.
    pub items: Vec<AppInfo>,
    /// To enter at a provider as the place where people come back.
    pub return_address: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AppInfo {
    pub app: LinkedApp,
    pub name: String,
    pub provider: AppProvider,
    pub provider_name: String,
    /// Whether an app is registered with the provider for this instance. Nobody can connect before.
    pub registered: bool,
    /// Whether a person can paste a key of their account instead. Then nothing has to be registered.
    pub takes_key: bool,
    /// Missing if it is not connected.
    pub connection: Option<ConnectionInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ConnectionInfo {
    pub connection_id: Id<Connection>,
    /// What the account is known by there, such as an address.
    pub account: String,
    pub state: LinkState,
    #[schemars(with = "Option<String>")]
    pub last_ok_at: Option<Timestamp>,
    /// We can do more with this app than when it was connected. To connect again brings it.
    pub newer_version: bool,
    /// Why the last try did not work. Missing if it did.
    pub trouble: Option<LinkTrouble>,
}

/// Begins to connect one or more apps of one provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartConnection {
    pub apps: Vec<LinkedApp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ConnectionStarted {
    /// The provider sends the same text back as `state`.
    pub challenge_id: Id<Challenge>,
    /// Where to send the person.
    pub address: String,
    /// To keep in this browser until the person comes back. So nobody can be made to connect an
    /// account that is not theirs.
    pub browser_secret: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishConnection {
    pub challenge_id: Id<Challenge>,
    pub browser_secret: Token,
    /// What the provider gave the person to bring back.
    pub code: Token,
}

/// The caller's own calendar, for their tasks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyCalendar {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyCalendar {
    /// Whether an app is registered with the provider for this instance. Nobody can connect before.
    pub registered: bool,
    /// Missing if it is not connected.
    pub connection: Option<ConnectionInfo>,
    pub hours: WorkHours,
}

/// Says when the caller works on tasks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyWorkHours {
    pub hours: WorkHours,
}

/// Connects an app with a key that the person made in their account there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectWithKey {
    pub app: LinkedApp,
    pub key: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Connected {
    /// Those that work now. It can be fewer than were asked for, if the person took rights out.
    pub apps: Vec<LinkedApp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DisconnectApp {
    pub connection_id: Id<Connection>,
}
