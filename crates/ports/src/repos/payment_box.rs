//! Orders that are paid in the payment box of a website.

use jiff::Timestamp;
use openmind_core::id::{Challenge, Id, Order, Payment, PaymentMethod, Person};
use openmind_core::money::Cents;
use openmind_core::sign_in::ChallengeFacts;

use crate::database::DbFault;
use crate::payments::ConfirmationToken;
use crate::repos::site_sessions::SitePlace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoxCard {
    Typed(ConfirmationToken),
    Saved(Id<PaymentMethod>),
}

/// What a payment in the box is made with, so that a lost request can be sent again just the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InBox {
    pub with: BoxCard,
    pub keeps_card: bool,
    /// Of the network that it was typed in. `None` after a day.
    pub network: Option<String>,
}

/// A code that lets the buyer of one order pay it with a card they keep here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardCodeRow {
    pub id: Id<Challenge>,
    pub place: SitePlace,
    /// The buyer.
    pub person: Id<Person>,
    pub order: Id<Order>,
    pub facts: ChallengeFacts,
    /// Of what the box got for the right code.
    pub opened_hash: Option<String>,
}

/// A bill whose box is open on a website, until its end. The bill itself has no end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillBox {
    pub order: Id<Order>,
    pub place: SitePlace,
    pub ends_at: Timestamp,
    /// How many payments of the bill there were before.
    pub tries_before: u32,
}

pub trait PaymentBoxRepo {
    /// The order is paid in the box, and credit pays so much of it.
    fn open_box(&self, order: &Id<Order>, credit: Cents) -> Result<(), DbFault>;
    /// `None`: it is not paid in the box.
    fn credit_in_box(&self, order: &Id<Order>) -> Result<Option<Cents>, DbFault>;
    /// Opens the box for a bill, in place of the one before. What the codes of that one gave is over.
    fn open_bill(&self, bill: &BillBox, at: Timestamp) -> Result<(), DbFault>;
    fn bill_box(&self, order: &Id<Order>) -> Result<Option<BillBox>, DbFault>;
    /// The person gave it up, so no other card is tried, whatever becomes of the last one.
    fn note_left(&self, order: &Id<Order>, at: Timestamp) -> Result<(), DbFault>;
    fn was_left(&self, order: &Id<Order>) -> Result<bool, DbFault>;
    fn note_decline(
        &self,
        payment: &Id<Payment>,
        person: &Id<Person>,
        network: &str,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// The cards of this person that were declined since then, and those that are asked now: any of
    /// them may be declined too, and several can be tried at the same moment.
    fn declines_of(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault>;
    /// The same for a network.
    fn declines_from(&self, network: &str, since: Timestamp) -> Result<u32, DbFault>;
    /// With a keyed hash of the address that it goes to.
    fn add_card_code(
        &self,
        new: &CardCodeRow,
        address_hash: &str,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn card_code(&self, id: &Id<Challenge>) -> Result<Option<CardCodeRow>, DbFault>;
    /// Only the newest one of an order counts.
    fn newest_card_code(&self, order: &Id<Order>) -> Result<Option<CardCodeRow>, DbFault>;
    fn card_codes_for(&self, order: &Id<Order>) -> Result<u32, DbFault>;
    fn card_codes_to(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault>;
    /// The code was right, so it is used up, and what has this hash counts from now on.
    fn open_cards(&self, id: &Id<Challenge>, hash: &str, at: Timestamp) -> Result<(), DbFault>;
    /// Forgets the declines, the codes and the networks from before then.
    fn forget_networks(&self, before: Timestamp) -> Result<(), DbFault>;
}
