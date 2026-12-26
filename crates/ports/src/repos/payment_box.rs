//! Orders that are paid in the payment box of a website.

use jiff::Timestamp;
use openmind_core::id::{Id, Order, Payment, Person};
use openmind_core::money::Cents;

use crate::database::DbFault;
use crate::payments::ConfirmationToken;

/// What a payment in the box is made with, so that a lost request can be sent again just the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InBox {
    pub typed: ConfirmationToken,
    pub keeps_card: bool,
    /// Of the network that it was typed in. `None` after a day.
    pub network: Option<String>,
}

pub trait PaymentBoxRepo {
    /// The order is paid in the box, and credit pays so much of it.
    fn open_box(&self, order: &Id<Order>, credit: Cents) -> Result<(), DbFault>;
    /// `None`: it is not paid in the box.
    fn credit_in_box(&self, order: &Id<Order>) -> Result<Option<Cents>, DbFault>;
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
    fn declines_of(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault>;
    fn declines_from(&self, network: &str, since: Timestamp) -> Result<u32, DbFault>;
    /// Forgets the declines and the networks from before then.
    fn forget_networks(&self, before: Timestamp) -> Result<(), DbFault>;
}
