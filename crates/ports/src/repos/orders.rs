//! Orders, what was paid for them and what went back.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{RefundParts, Tender};
use openmind_core::id::{Booking, Id, Merchant, Order, OrderLine, Pass, Payment, Person};
use openmind_core::id::{Price, Product, Refund, Studio};
use openmind_core::money::{Cents, Currency};
use openmind_core::order::{BackTo, Fulfilment, OrderState};
use openmind_core::payment::RefundState;
use serde::{Deserialize, Serialize};

use super::Saved;
use crate::database::DbFault;

/// Where it was bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoldThrough {
    Web,
    Ios,
    Android,
    Desk,
    Billing,
    Import,
}

/// What of a booking an order pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookingPart {
    Whole,
    Deposit,
    Rest,
    Fee,
}

/// The visit that an order pays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaidVisit {
    pub booking: Id<Booking>,
    pub part: BookingPart,
    pub starts_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderRow {
    pub id: Id<Order>,
    /// The one people see, counted for the whole company.
    pub number: i64,
    pub merchant: Id<Merchant>,
    pub studio: Id<Studio>,
    /// `None`: someone who did not say who they are.
    pub buyer: Option<Id<Person>>,
    pub sold_by: Option<Id<Person>>,
    pub through: SoldThrough,
    pub state: OrderState,
    pub currency: Currency,
    pub subtotal: Cents,
    pub discount: Cents,
    pub tax: Cents,
    pub tip: Cents,
    pub total: Cents,
    /// While nobody paid. After it, the prices may have changed.
    pub expires_at: Option<Timestamp>,
    /// The last day to pay a bill.
    pub pay_by: Option<Date>,
    pub created_at: Timestamp,
    pub paid_at: Option<Timestamp>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLineRow {
    pub id: Id<OrderLine>,
    pub product: Id<Product>,
    pub price: Option<Id<Price>>,
    pub for_person: Option<Id<Person>>,
    pub quantity: u32,
    pub unit: Cents,
    pub discount: Cents,
    pub tax: Cents,
    pub total: Cents,
    pub gives: Fulfilment,
}

/// A line, and what became of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoldLine {
    pub line: OrderLineRow,
    /// Of the product, by language.
    pub name: BTreeMap<String, String>,
    /// The pass it gave.
    pub pass: Option<Id<Pass>>,
    pub refunded: Cents,
    pub tax_refunded: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentRow {
    pub id: Id<Payment>,
    pub tender: Tender,
    pub amount: Cents,
    pub refunded: Cents,
    /// What the bank of the client took back, and did not give back since.
    pub taken_back: Cents,
    /// What staff paid back in the pages of the provider, and not here.
    pub paid_back_there: Cents,
    /// What it paid for stands still, because nobody settled that yet.
    pub stopped: bool,
}

/// Staff settled with the client what a bank took back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledDispute {
    pub payment: Id<Payment>,
    pub reason: String,
    pub by: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefundRow {
    pub id: Id<Refund>,
    pub payment: Id<Payment>,
    /// `None`: the tip.
    pub line: Option<Id<OrderLine>>,
    pub amount: Cents,
    pub back_to: BackTo,
    /// `None`: for the tip.
    pub parts: Option<RefundParts>,
    pub reason: String,
    pub by: Option<Id<Person>>,
    /// A provider takes a while. What staff only note has happened.
    pub state: RefundState,
}

/// A refund, as it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenBack {
    pub id: Id<Refund>,
    pub payment: Id<Payment>,
    /// `None`: the tip.
    pub line: Option<Id<OrderLine>>,
    pub amount: Cents,
    pub back_to: BackTo,
    pub state: RefundState,
    pub at: Timestamp,
}

/// From a moment on, and before another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub since: Timestamp,
    pub before: Timestamp,
}

/// What someone looks for among the sales.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    Number(i64),
    /// The starts of words of who bought, as [`super::directory::DirectoryRepo::find`] takes them.
    Buyer(Vec<String>),
}

/// An amount that came in or went out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub at: Timestamp,
    pub currency: Currency,
    pub amount: Cents,
}

pub trait OrderRepo {
    /// The number of the next order.
    fn next_number(&self) -> Result<i64, DbFault>;
    fn add(&self, order: &OrderRow, lines: &[OrderLineRow]) -> Result<(), DbFault>;
    fn get(&self, order: &Id<Order>) -> Result<Option<OrderRow>, DbFault>;
    /// In the order they were added.
    fn lines(&self, order: &Id<Order>) -> Result<Vec<SoldLine>, DbFault>;
    /// Those that went through.
    fn payments(&self, order: &Id<Order>) -> Result<Vec<PaymentRow>, DbFault>;
    /// How many visits to come use what the order paid for.
    fn still_booked(&self, order: &Id<Order>, now: Timestamp) -> Result<u32, DbFault>;
    /// What the payment paid for is good again, unless the bank takes back more.
    fn settle_dispute(&self, settled: &SettledDispute, at: Timestamp) -> Result<(), DbFault>;
    /// In the order they were made, also those that did not arrive.
    fn refunds(&self, order: &Id<Order>) -> Result<Vec<GivenBack>, DbFault>;
    /// What went back of the tip.
    fn tip_refunded(&self, order: &Id<Order>) -> Result<Cents, DbFault>;
    /// Its state and when it was paid. Writes only if the version is still that of the row, and
    /// adds one to it.
    fn change(&self, order: &OrderRow) -> Result<Saved, DbFault>;
    /// Every line gave what it gives.
    fn note_given(&self, order: &Id<Order>, at: Timestamp) -> Result<(), DbFault>;
    /// Money that is there already, such as cash.
    fn add_payment(
        &self,
        order: &OrderRow,
        payment: &PaymentRow,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    fn add_refund(&self, refund: &RefundRow, at: Timestamp) -> Result<(), DbFault>;
    /// Gives up the orders at a desk, and those of a payment box, that nobody paid in time.
    fn drop_old(&self, now: Timestamp) -> Result<(), DbFault>;

    /// Whether this person ever paid for something or came to a session.
    fn is_known(&self, person: &Id<Person>) -> Result<bool, DbFault> {
        self.was_known(person, Timestamp::MAX)
    }

    /// The same, leaving out what they came to from then on. What they bought counts always.
    fn was_known(&self, person: &Id<Person>, before: Timestamp) -> Result<bool, DbFault>;
    /// The people who have a price for new clients in this order.
    fn welcomed(&self, order: &Id<Order>) -> Result<Vec<Id<Person>>, DbFault>;
    /// What this person bought or got in these studios, the newest first.
    fn of_person(
        &self,
        person: &Id<Person>,
        studios: &[Id<Studio>],
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault>;
    /// What this person paid for, the newest first. What someone else paid for them is not in it,
    /// because what else that person bought is not theirs to see.
    fn bought_by(&self, person: &Id<Person>, most: u32) -> Result<Vec<OrderRow>, DbFault>;
    /// The order is about this booking.
    fn tie(
        &self,
        order: &Id<Order>,
        booking: &Id<Booking>,
        part: BookingPart,
    ) -> Result<(), DbFault>;
    fn visit_of(&self, order: &Id<Order>) -> Result<Option<PaidVisit>, DbFault>;
    /// The order is about no booking any more.
    fn untie(&self, order: &Id<Order>) -> Result<(), DbFault>;
    /// What was ordered for this booking, the first first.
    fn of_booking(&self, booking: &Id<Booking>) -> Result<Vec<(BookingPart, OrderRow)>, DbFault>;
    /// The bill that nobody paid yet and that gave this pass.
    fn open_bill_of(&self, pass: &Id<Pass>) -> Result<Option<OrderRow>, DbFault>;
    /// The bills of this person for private sessions, classes and fees that nobody paid yet, the oldest first.
    fn open_bills(&self, buyer: &Id<Person>, most: u32) -> Result<Vec<OrderRow>, DbFault>;
    /// Every bill that this person has to pay, or that is for something of theirs, and that nobody
    /// paid yet, the oldest first.
    fn owed_for(&self, person: &Id<Person>, most: u32) -> Result<Vec<OrderRow>, DbFault>;
    /// The bills of a studio that nobody paid yet, the oldest first.
    fn owed_to(
        &self,
        studio: &Id<Studio>,
        above: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault>;
    /// The sales begun at a desk of a studio that still hold, or whose card may yet go through, the
    /// newest first. None that was begun before `since`.
    fn unfinished(
        &self,
        studio: &Id<Studio>,
        now: Timestamp,
        since: Timestamp,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault>;
    /// Those of a studio that were paid in this time, the last one first. With the number of one of
    /// them, those after it in this order.
    fn paid_within(
        &self,
        studio: &Id<Studio>,
        within: Span,
        after: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault>;
    /// The paid ones of a studio with this number, or of a buyer who has all these starts of words.
    fn found(
        &self,
        studio: &Id<Studio>,
        wanted: &Wanted,
        below: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault>;
    /// What each sale of a studio in this time brought in.
    fn taken(&self, studio: &Id<Studio>, within: Span) -> Result<Vec<Moved>, DbFault>;
    /// What each refund in this time gave back, also of older sales.
    fn given_back(&self, studio: &Id<Studio>, within: Span) -> Result<Vec<Moved>, DbFault>;
    /// The paid ones of a studio with a lower number, the newest first.
    fn of_studio(
        &self,
        studio: &Id<Studio>,
        below: Option<i64>,
        most: u32,
    ) -> Result<Vec<OrderRow>, DbFault>;
}
