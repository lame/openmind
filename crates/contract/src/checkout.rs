//! Buying on the web, with a card.

use openmind_core::id::{Id, Order, Payment, Studio};
use openmind_core::payment::{PaymentFailure, PaymentState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sales::{OrderInfo, SaleLine};
use crate::sign_in::Token;

/// Works out what the caller has to pay, and begins a payment for it. It holds for half an hour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartCheckout {
    pub studio_id: Id<Studio>,
    #[schemars(length(min = 1, max = 50))]
    pub lines: Vec<SaleLine>,
}

/// Asks what became of the payment. A page sends it when the card form says that it is done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckCheckout {
    pub order_id: Id<Order>,
}

/// Gives up the order, so that its form takes no money any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaveCheckout {
    pub order_id: Id<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCardForm {
    pub order_id: Id<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Checkout {
    pub order: OrderInfo,
    /// Nothing for an order that costs nothing, which is paid at once.
    pub payment: Option<CardPayment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardPayment {
    pub payment_id: Id<Payment>,
    pub state: PaymentState,
    pub failure: Option<PaymentFailure>,
}

/// What a page needs to show the card form of Stripe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardForm {
    pub state: PaymentState,
    /// Names the studio's account to Stripe.
    pub public_key: String,
    /// Opens the form. Missing while the payment is still being made, so ask again a moment later,
    /// and once there is nothing left to do.
    pub client_secret: Option<Token>,
    /// The last card was refused. The form takes another one.
    pub declined: bool,
}
