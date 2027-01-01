//! Text messages through the studio's own account at Twilio.

use jiff::Timestamp;
use openmind_core::card_account::AccountState;
use openmind_core::contact::Phone;
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::texting::Registration;
use openmind_core::texting::{AccountSid, KeySid, MOST_PARTS, ServiceSid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;
use crate::typed::{Typed, Within};

/// Connects an account, or brings new keys for the one that is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectTexts {
    pub merchant_id: Id<Merchant>,
    /// Begins with `AC`.
    pub account: Typed<AccountSid>,
    /// The name of an API key, which begins with `SK`.
    pub key: Typed<KeySid>,
    /// The secret of that key.
    pub secret: Token,
    /// The messaging service that holds the studio's numbers. It begins with `MG`.
    pub service: Typed<ServiceSid>,
}

/// Asks Twilio again how the account stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckTexts {
    pub connection_id: Id<Connection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTextLimit {
    pub connection_id: Id<Connection>,
    /// The most parts of texts in a month. A long text has several. Above it, only emails go out.
    pub monthly_parts: Within<u32, 0, { MOST_PARTS }>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DisconnectTexts {
    pub connection_id: Id<Connection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TextAccounts {
    /// Every merchant, also one without an account.
    pub items: Vec<MerchantTexts>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MerchantTexts {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    pub account: Option<TextAccount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TextAccount {
    pub connection_id: Id<Connection>,
    pub state: AccountState,
    /// How far the studio is with registering as a sender in the United States. Free-phone and short
    /// numbers are registered in another way, which does not show here.
    pub registration: Registration,
    /// Whether answers are brought to Openmind. If not, someone has to write `answers_at` into the
    /// messaging service.
    pub hears: bool,
    pub answers_at: String,
    pub monthly_parts: u32,
    /// In this month.
    pub used_parts: u32,
    #[schemars(with = "String")]
    pub checked_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyTexts {
    /// Whether the studio sends texts at all.
    pub offered: bool,
    /// Where they go.
    pub phone: Option<String>,
    pub wanted: bool,
    /// They wrote STOP. Before they get any again, they have to write START to the same number.
    pub stopped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyTexts {
    /// Whether the studio may send texts about what the person booked or gives.
    pub wanted: bool,
    /// The number with its country, such as `+13055550123`. It becomes the main one.
    #[serde(default)]
    pub phone: Option<Typed<Phone>>,
}
