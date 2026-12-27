//! The card readers on the counters, and paying a sale at one.

use openmind_core::id::{CardReader, Id, Merchant, Order, Payment, Studio};
use openmind_core::payment::{PaymentFailure, PaymentState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sales::OrderInfo;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCardReaders {
    pub merchant_id: Id<Merchant>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardReaders {
    /// Those that Stripe has now, and those that stand here and are no longer there.
    pub items: Vec<CardReaderInfo>,
    /// Why only those that stand here are shown.
    pub no_answer: Option<NoReaders>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoReaders {
    /// The merchant has no account that takes cards.
    NoAccount,
    /// The key may not use card readers.
    NoRight,
    /// Stripe did not answer.
    NotNow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardReaderInfo {
    /// Stripe's name for it, which begins with `tmr_`.
    pub known_as: String,
    pub name: String,
    pub is_online: bool,
    /// Where it stands. `None`: nowhere yet.
    pub place: Option<ReaderPlace>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReaderPlace {
    pub reader_id: Id<CardReader>,
    pub studio_id: Id<Studio>,
}

/// Says in which studio a reader stands, or that it stands in another one now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceCardReader {
    pub merchant_id: Id<Merchant>,
    pub known_as: String,
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveCardReader {
    pub reader_id: Id<CardReader>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDeskReaders {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskReaders {
    /// Empty where no cards are taken.
    pub items: Vec<DeskReader>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskReader {
    pub reader_id: Id<CardReader>,
    pub name: String,
}

/// Has a reader ask for a card for the whole of a sale or a bill.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayAtReader {
    pub order_id: Id<Order>,
    pub reader_id: Id<CardReader>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckReader {
    pub order_id: Id<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StopReader {
    pub order_id: Id<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AtReader {
    pub order: OrderInfo,
    /// The last try at a reader. `None`: there was none.
    pub payment: Option<ReaderPayment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReaderPayment {
    pub payment_id: Id<Payment>,
    pub reader_name: String,
    /// While it is open, the sale cannot be paid in another way.
    pub state: PaymentState,
    pub is_open: bool,
    /// Known a little before the end too.
    pub failure: Option<PaymentFailure>,
}
