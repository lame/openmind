//! The payment box: our own page in a frame on a website of the studio. Only the box makes these
//! calls, with the ticket that the website gave it. A website never has to know them.

use jiff::Timestamp;
use openmind_core::money::Cents;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sales::OrderInfo;
use crate::sign_in::Token;

/// Takes the money of what was typed into the form of Stripe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayInBox {
    /// Stripe's name for it, which only our key can use.
    #[schemars(length(min = 1, max = 255))]
    pub confirmation_token: String,
    /// Where the card is kept, the buyer types their email address. It shows that they pay into
    /// their own account.
    #[serde(default)]
    #[schemars(length(max = 254))]
    pub email: Option<String>,
}

/// The bank has checked the person, or they gave up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GoOnInBox {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BoxShown {
    /// Where it is sold.
    pub studio: String,
    /// The one address of a page that this box speaks with.
    pub page: String,
    pub order: OrderInfo,
    /// What is paid here. Credit pays the rest of the order, once this is paid.
    pub by_card: Cents,
    /// Whose account it is, so that nobody pays for someone else without knowing.
    pub buyer: BoxBuyer,
    /// The card is kept, and memberships are charged to it from now on. Then the email address has
    /// to be typed.
    pub keeps_card: bool,
    /// Names the studio's account to Stripe. Missing if there is none any more.
    pub public_key: Option<String>,
    /// Until then the price holds.
    #[schemars(with = "Option<String>")]
    pub ends_at: Option<Timestamp>,
    pub now: BoxNow,
}

/// Shortened, because a script of the website can read it too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BoxBuyer {
    /// Such as "Ana D."
    pub name: String,
    /// Such as "a…@example.com".
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BoxAnswer {
    pub now: BoxNow,
}

/// Where the payment stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BoxNow {
    /// A card can be typed.
    Ready,
    /// Stripe or a bank is at work. Ask again in a moment.
    Working,
    /// The bank wants to check the person. The secret opens that, and can't take money.
    BankCheck {
        client_secret: Token,
    },
    /// The card was refused.
    Declined {
        try_again: bool,
    },
    Paid,
    /// It was paid, but what it was for is gone. The money is on its way back.
    SentBack,
    /// The time is over, or the person left.
    Over,
}
