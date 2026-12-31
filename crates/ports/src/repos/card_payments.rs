//! Payments that go through a provider, from the first request until they are over.

use jiff::Timestamp;
use openmind_core::id::{CardReader, Id, Merchant, Order, Payment, PaymentMethod, Person};
use openmind_core::money::Cents;
use openmind_core::payment::{PaymentFailure, PaymentState};

use super::payment_box::InBox;
use crate::database::DbFault;
use crate::payments::ProviderPayment;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardPaymentRow {
    pub id: Id<Payment>,
    pub order: Id<Order>,
    pub merchant: Id<Merchant>,
    pub amount: Cents,
    /// Without tax and tips.
    pub goods: Cents,
    pub state: PaymentState,
    /// `None` until the provider told us.
    pub provider: Option<ProviderPayment>,
    /// Counts the tries to pay one order.
    pub attempt: u32,
    /// The saved card it is taken from. `None`: the person fills in a form.
    pub card: Option<Id<PaymentMethod>>,
    /// It is paid in the payment box of a website, with this.
    pub here: Option<InBox>,
    /// The person holds their card to this reader.
    pub reader: Option<Id<CardReader>>,
    /// Known before the end too, when a saved card was declined.
    pub failure: Option<PaymentFailure>,
    pub created_at: Timestamp,
    pub settled_at: Option<Timestamp>,
}

impl CardPaymentRow {
    /// Whether nobody is asked for money before we know its number and say so.
    pub fn waits_for_our_go(&self) -> bool {
        self.here.is_some() || self.reader.is_some()
    }
}

pub trait CardPaymentRepo {
    fn add(&self, row: &CardPaymentRow) -> Result<(), DbFault>;
    fn get(&self, id: &Id<Payment>) -> Result<Option<CardPaymentRow>, DbFault>;
    /// The last try to pay it by card.
    fn last_of(&self, order: &Id<Order>) -> Result<Option<CardPaymentRow>, DbFault>;
    /// The newest one that was begun in the payment box of a website.
    fn last_in_box(&self, order: &Id<Order>) -> Result<Option<CardPaymentRow>, DbFault>;
    fn by_provider(
        &self,
        merchant: &Id<Merchant>,
        payment: &ProviderPayment,
    ) -> Result<Option<CardPaymentRow>, DbFault>;
    /// Its state, its number at the provider, and how it ended.
    fn change(&self, row: &CardPaymentRow) -> Result<(), DbFault>;
    /// Those of a merchant that are not over yet.
    fn open_of(&self, merchant: &Id<Merchant>) -> Result<Vec<CardPaymentRow>, DbFault>;
    /// How many orders on the web someone has begun to pay, and not finished.
    fn begun_by(&self, person: &Id<Person>) -> Result<u32, DbFault>;
}
