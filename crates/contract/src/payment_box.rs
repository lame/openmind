//! The payment box: our own page in a frame on a website of the studio. Only the box makes these
//! calls, with the ticket that the website gave it. A website never has to know them.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::contact::Email;
use openmind_core::id::{Id, PaymentMethod};
use openmind_core::looks::{As, EmailedCode};
use openmind_core::money::Cents;
use openmind_core::product::BillingInterval;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sales::OrderInfo;
use crate::sign_in::Token;

use crate::typed::{Typed, or_blank};

/// Takes the money from a card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayInBox {
    pub with: PayWith,
    /// What the check for robots gave, where the box shows one. Each is good once.
    #[serde(default)]
    #[schemars(length(min = 1, max = 2_048))]
    pub robot_answer: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum PayWith {
    /// What was typed into the form of Stripe.
    NewCard {
        /// Stripe's name for it, which only our key can use.
        #[schemars(length(min = 1, max = 255))]
        confirmation_token: String,
        /// Where the card is kept, the buyer types their email address. It shows that they pay into
        /// their own account.
        #[serde(default, deserialize_with = "or_blank")]
        email: Option<Typed<Email>>,
    },
    /// After the emailed code. The box sends what it got for that along.
    SavedCard { card_id: Id<PaymentMethod> },
}

/// Sends the buyer a code, with which a card they keep can pay this one order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartSavedCard {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardCodeSent {
    /// How long it is good.
    pub minutes: u8,
}

/// Shows the cards that the buyer keeps, for the right code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenSavedCards {
    /// Eight digits. Spaces and dashes do not matter.
    #[schemars(with = "As<EmailedCode>")]
    pub code: Token,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SavedCardsOpened {
    /// Goes along with each later call of the box, in `Openmind-Card-Secret`. It is good for this
    /// order, until a new code is asked for.
    pub secret: Token,
    pub cards: Vec<CardInBox>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardInBox {
    pub card_id: Id<PaymentMethod>,
    /// Such as "visa".
    pub brand: String,
    pub last4: String,
    /// Year and month.
    pub expires: Option<String>,
}

/// What is taken again, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Repeats {
    /// With tax, as it is today.
    pub price: Cents,
    pub every: BillingInterval,
    #[schemars(with = "String")]
    pub next_on: Date,
}

/// The bank has checked the person, or they gave up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GoOnInBox {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a page reads all of them at once"
)]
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
    /// A membership is paid again and again.
    pub repeats: Option<Repeats>,
    /// The buyer keeps a card here, and can pay with it after a code by email.
    pub has_saved_card: bool,
    /// Nothing here is real, also not the cards.
    pub is_try_out: bool,
    /// Names the studio's account to Stripe. Missing if there is none any more.
    pub public_key: Option<String>,
    /// It was owed before, and is still owed when it is not paid here.
    pub is_bill: bool,
    /// Many cards were declined, so a check for robots has to be passed before each try. This names
    /// it to Cloudflare Turnstile.
    pub robot_check: Option<String>,
    /// Until then the price holds. For a bill, until then it can be paid here.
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
    /// The bank wants to check the person. The secret opens that, and can't take money. Missing for
    /// a saved card, if the box did not send what it got for the code. Then ask for a new code.
    BankCheck {
        client_secret: Option<Token>,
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
