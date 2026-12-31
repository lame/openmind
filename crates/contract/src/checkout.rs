//! Buying on the web, with a card.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::booking::BookingState;
use openmind_core::id::{Booking, Id, Order, Payment, Session, Studio};
use openmind_core::money::Cents;
use openmind_core::payment::{PaymentFailure, PaymentState, RefundState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sales::{OrderInfo, SaleLine};
use crate::sign_in::Token;

/// Works out what the caller has to pay, and begins a payment for it. It holds for half an hour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartCheckout {
    pub studio_id: Id<Studio>,
    /// Empty only for a private session whose time is kept: `booking_id` then says what is due.
    #[schemars(length(max = 50))]
    pub lines: Vec<SaleLine>,
    /// A discount code of the studio.
    #[serde(default)]
    #[schemars(length(max = 40))]
    pub code: Option<String>,
    /// Pay with the caller's credit first, as far as it goes. Not for a membership, which needs a
    /// card.
    #[serde(default)]
    pub use_credit: bool,
    /// A place that is kept for the caller, or for someone they look after. One of the lines has to
    /// give a pass for it. Once the order is paid, the pass is used and the place is booked.
    #[serde(default)]
    pub booking_id: Option<Id<Booking>>,
    /// From a website only: up to 10 short texts of its own, such as a campaign. They come back
    /// with the order, and nothing here acts on them. Nothing personal belongs in them.
    #[serde(default)]
    pub site_data: BTreeMap<String, String>,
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
    /// Nothing for an order without a rest to pay by card. It is paid at once.
    pub payment: Option<CardPayment>,
    /// The place that the order is for, if there is one.
    pub place: Option<PaidPlace>,
    /// From a website, while something is left to pay by card. No payment has begun yet.
    #[serde(rename = "box")]
    pub payment_box: Option<BoxTicket>,
}

/// Opens our payment box in a frame of the website.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BoxTicket {
    /// The address of the frame. What stands after `#` is the ticket for this one order.
    pub url: Token,
    /// The price and the ticket hold until then.
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
}

/// A place in a class that an order is for, as it is now. An order can be paid and the place be
/// gone: then they have the pass, and the page must say so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaidPlace {
    pub booking_id: Id<Booking>,
    pub session_id: Id<Session>,
    pub state: BookingState,
    /// The order is what is due for this private session. If it can not be booked any more when the
    /// money comes, the money goes back. Anything else that was bought stays theirs.
    pub for_this_alone: bool,
    /// While it is only kept. The order itself can be paid for longer.
    #[schemars(with = "Option<String>")]
    pub kept_until: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardPayment {
    pub payment_id: Id<Payment>,
    pub state: PaymentState,
    pub failure: Option<PaymentFailure>,
    /// With `sent_back`, how far the money is on its way back. After `failed` it is tried again.
    pub money_back: Option<RefundState>,
}

/// Money that came too late to give anything for it, and is not back at the client yet. It goes
/// back by itself. An entry that stays here needs a look at Stripe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListUnusedMoney {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct UnusedMoney {
    pub items: Vec<UnusedPayment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct UnusedPayment {
    pub payment_id: Id<Payment>,
    pub order: OrderInfo,
    pub amount: Cents,
    /// Of the last try.
    pub state: RefundState,
    #[schemars(with = "String")]
    pub since: Timestamp,
}

/// Notes that such money went back in another way: at Stripe itself, or by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteMoneyReturned {
    pub payment_id: Id<Payment>,
    #[schemars(length(min = 1, max = 300))]
    pub reason: String,
}

/// Where the card for an order is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaysAt {
    Here,
    Desk,
}

/// What a page needs to show the card form of Stripe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a page reads all of them at once"
)]
pub struct CardForm {
    /// What is paid for, so that the page can say how much before the card is filled in.
    pub order: OrderInfo,
    /// What is paid by card. Credit pays the rest of the order, once this is paid.
    pub by_card: Cents,
    /// A bill of a membership. It is still owed when this payment comes to nothing.
    pub is_bill: bool,
    /// At the desk while the card reader there asks for a card for it. Nobody pays it here then.
    pub pays_at: PaysAt,
    /// An order that is paid has succeeded, also if it cost nothing.
    pub state: PaymentState,
    pub failure: Option<PaymentFailure>,
    /// Names the studio's account to Stripe. Missing if there is none any more.
    pub public_key: Option<String>,
    /// Opens the form. Missing while the payment is still being made, so ask again a moment later,
    /// and once there is nothing left to do.
    pub client_secret: Option<Token>,
    /// The last card was refused. The form takes another one.
    pub declined: bool,
    /// The card is kept, and memberships are charged to it from now on. The page must say so before
    /// it is filled in.
    pub keeps_card: bool,
    /// The place that the order is for, if there is one.
    pub place: Option<PaidPlace>,
    /// Nothing here is real, also not the cards.
    pub is_try_out: bool,
}
