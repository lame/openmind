//! The account at Stripe that takes the cards of each merchant.

use openmind_core::card_account::{AccountState, MoneyKind};
use openmind_core::id::{Connection, Id, Merchant};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// Connects an account, or brings new keys for the one that is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectCardAccount {
    pub merchant_id: Id<Merchant>,
    /// A restricted key, which begins with `rk_`.
    pub secret_key: Token,
    /// The publishable key of the same account, which begins with `pk_`.
    pub public_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DisconnectCardAccount {
    pub connection_id: Id<Connection>,
    /// For a key that will never work again. Payments under way count as not made then, and refunds
    /// that Stripe did not confirm as not sent. Whether it was so shows only at Stripe.
    #[serde(default)]
    pub even_if_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardAccounts {
    /// Every merchant, also one without an account.
    pub items: Vec<MerchantCards>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MerchantCards {
    pub merchant_id: Id<Merchant>,
    pub merchant_name: String,
    pub account: Option<CardAccount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardAccount {
    pub connection_id: Id<Connection>,
    pub state: AccountState,
    /// With `test`, cards are only played with: nobody pays, and what they buy is given all the
    /// same.
    pub money: MoneyKind,
}
