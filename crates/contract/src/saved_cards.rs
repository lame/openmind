//! The cards that a client lets a studio keep, and what memberships are charged to.

use openmind_core::id::{Id, Merchant, Order, PaymentMethod, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// The form of Stripe to save a card in, without paying anything now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSaveCardForm {
    /// The card is saved for the business that sells there.
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SaveCardForm {
    /// Names the studio's account to Stripe.
    pub public_key: String,
    /// Opens the form.
    pub client_secret: Token,
    /// Nothing here is real, also not the cards.
    pub is_try_out: bool,
}

/// Asks which cards of the caller Stripe keeps. A page sends it when the form says that it is done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckMyCards {
    pub studio_id: Id<Studio>,
}

/// From now on memberships are charged to this card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UseMyCard {
    pub card_id: Id<PaymentMethod>,
}

/// Forgets a card, here and at Stripe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveMyCard {
    pub card_id: Id<PaymentMethod>,
}

/// Begins to pay a bill of a membership in the card form. The card is kept for the next ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayMyBill {
    pub order_id: Id<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SavedCards {
    /// The newest first.
    pub items: Vec<SavedCard>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SavedCard {
    pub card_id: Id<PaymentMethod>,
    /// Who keeps it. In a franchise, a studio of another owner cannot charge it.
    pub merchant_id: Id<Merchant>,
    /// Such as "visa".
    pub brand: String,
    pub last4: String,
    /// Year and month, such as "2030-12".
    pub expires: Option<String>,
    /// Memberships are charged to it.
    pub is_in_use: bool,
}
