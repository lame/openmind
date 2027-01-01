//! Gift cards: the code of one that was bought, and turning one into credit.

use jiff::civil::Date;
use openmind_core::gift_card::{GiftCardState, GiftCode};
use openmind_core::id::{GiftCard, Id, Merchant, Person, Studio};
use openmind_core::looks::As;
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// One that was bought. Its code is asked for by itself, because it is as good as money.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GiftCardInfo {
    pub gift_card_id: Id<GiftCard>,
    pub state: GiftCardState,
    /// The bank of the buyer took the money back. It is `void` until that is settled.
    pub stopped: bool,
    #[schemars(with = "Option<String>")]
    pub last_day: Option<Date>,
}

/// The code of a gift card that the caller bought, or that their studio sold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetGiftCardCode {
    pub gift_card_id: Id<GiftCard>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct GiftCardCode {
    /// Such as `ABCD-EFGH-IJKL-MNOP`. Whoever has it can use the card.
    pub code: Token,
}

/// Turns a gift card into the caller's credit, once and as a whole.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UseGiftCard {
    /// Dashes, spaces and small letters do not matter.
    #[schemars(with = "As<GiftCode>")]
    pub code: Token,
}

/// Turns a gift card into the credit of a client at the desk.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UseGiftCardForClient {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    pub code: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GiftCardUsed {
    /// Where the credit can be spent.
    pub merchant_id: Id<Merchant>,
    pub amount: Cents,
    /// Three letters, such as `USD`.
    pub currency: String,
}
