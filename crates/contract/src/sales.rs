//! Sales at the desk: what someone takes, what it costs, how they pay, and what goes back.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::Tender;
use openmind_core::desk::DeskPolicy;
use openmind_core::id::{
    Id, Order, OrderLine, Pass, Payment, Person, Product, Refund, Site, Studio,
};
use openmind_core::money::Cents;
use openmind_core::order::{AfterRefund, BackTo, Fulfilment, OrderState};
use openmind_core::payment::RefundState;
use openmind_core::referral::ReferralState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::gift_cards::GiftCardInfo;

use crate::typed::{Line, Typed, Within, or_blank};

/// Works out what someone has to pay, and holds that for half an hour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartSale {
    pub studio_id: Id<Studio>,
    /// Nothing for someone who does not say who they are.
    #[serde(default)]
    pub buyer_id: Option<Id<Person>>,
    #[schemars(length(min = 1, max = 50))]
    pub lines: Vec<SaleLine>,
    #[serde(default)]
    pub discount: Option<SaleDiscount>,
    #[serde(default)]
    pub tip: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaleLine {
    pub product_id: Id<Product>,
    #[serde(default = "one")]
    #[schemars(range(min = 1, max = 50))]
    pub quantity: u32,
    /// Who gets the pass. The buyer, if nobody is named.
    #[serde(default)]
    pub for_person_id: Option<Id<Person>>,
    /// Of a gift card, whose buyer chooses it. Anything else has its price.
    #[serde(default)]
    pub amount: Option<Cents>,
}

fn one() -> u32 {
    1
}

/// Off the whole sale, before tax that is added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SaleDiscount {
    /// In hundredths of a percent: 1000 is 10%.
    Percent {
        bps: Within<u16, 1, 10_000>,
    },
    Amount {
        amount: Cents,
    },
    /// A code of the studio.
    Code {
        code: Line<0, 40>,
    },
}

/// Takes the money, and gives what was bought. Together the payments must be the whole total.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaySale {
    pub order_id: Id<Order>,
    #[schemars(length(max = 5))]
    pub payments: Vec<DeskPayment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeskPayment {
    pub with: DeskTender,
    pub amount: Cents,
}

/// Money that is there at once, and that no provider brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeskTender {
    Cash,
    Check,
    /// Paid elsewhere, such as with a card machine of the studio or by a transfer.
    External,
    /// What the buyer has to spend at this merchant.
    Credit,
}

impl From<DeskTender> for Tender {
    fn from(with: DeskTender) -> Self {
        match with {
            DeskTender::Cash => Self::Cash,
            DeskTender::Check => Self::Check,
            DeskTender::External => Self::External,
            DeskTender::Credit => Self::Credit,
        }
    }
}

/// Gives up a sale that was not paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DropSale {
    pub order_id: Id<Order>,
}

/// Pays back some or all of one line, or of the tip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefundOrder {
    pub order_id: Id<Order>,
    /// Nothing for the tip.
    #[serde(default)]
    pub order_line_id: Option<Id<OrderLine>>,
    /// The payment the money came with.
    pub payment_id: Id<Payment>,
    /// With tax.
    pub amount: Cents,
    pub back_to: BackTo,
    /// What becomes of the pass. It means nothing for other things.
    pub after: AfterRefund,
    pub reason: Line<1, 300>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Refunded {
    pub refund_id: Id<Refund>,
    pub order: OrderInfo,
}

/// Lets what a payment paid for count again, although the bank of the client took it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SettleDispute {
    pub order_id: Id<Order>,
    pub payment_id: Id<Payment>,
    /// How it was settled, for staff.
    pub reason: Line<1, 300>,
}

/// What the desk of a studio may do without a manager.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetDeskRules {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskRules {
    pub rules: DeskPolicy,
    /// To send with the next change. That of the studio.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetDeskRules {
    pub studio_id: Id<Studio>,
    pub rules: DeskPolicy,
    pub version: u32,
}

/// The sales of a studio, the newest first. Those of one day with `on`, or those that fit `search`, but
/// not both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSales {
    pub studio_id: Id<Studio>,
    /// The number of the last one of a page, to see the next page.
    #[serde(default)]
    pub below: Option<i64>,
    /// Only what was paid on this day, on the clock of the studio.
    #[serde(default, deserialize_with = "or_blank")]
    pub on: Option<Typed<Date>>,
    /// The number of a sale, or the start of a name, an email or a phone number of who bought. Fewer than
    /// 7 digits, or any after a `#`, are the number of a sale.
    #[serde(default)]
    pub search: Option<String>,
}

/// What a studio sold on each of some days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSalesDays {
    pub studio_id: Id<Studio>,
    pub from: Typed<Date>,
    /// The last day, at most 31 with the first.
    pub to: Typed<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SalesDays {
    /// The newest first. A day on which nothing was sold or paid back is not in it.
    pub items: Vec<SalesDay>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SalesDay {
    #[schemars(with = "String")]
    pub day: Date,
    /// Three letters, such as `USD`. A day with sales in two currencies is there twice.
    pub currency: String,
    pub sales: u32,
    /// What was paid for them, with tax and tips.
    pub total: Cents,
    /// What went back on this day, also of older sales.
    pub paid_back: Cents,
}

/// Sales that someone began at a desk and nobody has paid yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListUnfinishedSales {
    pub studio_id: Id<Studio>,
}

/// One order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetOrder {
    pub order_id: Id<Order>,
}

/// What a client bought or got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientOrders {
    pub person_id: Id<Person>,
    /// Instead, the bills that nobody has paid yet, the oldest first.
    #[serde(default)]
    pub unpaid: bool,
}

/// What the caller, or someone they look after, paid for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyOrders {
    /// Someone the caller looks after.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Orders {
    pub items: Vec<OrderInfo>,
}

/// Lets go of the bill of a private session, a class or a fee that nobody paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LetBillGo {
    pub order_id: Id<Order>,
}

/// What the caller still has to pay for private sessions, classes and fees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyBills {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Bills {
    pub items: Vec<Bill>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Bill {
    /// Whether it can be paid by card now. Otherwise at the studio.
    pub by_card: bool,
    pub order: OrderInfo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OrderInfo {
    /// Sold by staff, and not bought on the web or billed by itself.
    pub at_desk: bool,
    pub order_id: Id<Order>,
    /// The one to say aloud.
    pub number: i64,
    pub studio_id: Id<Studio>,
    /// The clock of the studio, such as `America/New_York`.
    pub time_zone: String,
    pub state: OrderState,
    pub buyer_id: Option<Id<Person>>,
    pub buyer_name: Option<String>,
    /// Three letters, such as `USD`.
    pub currency: String,
    pub subtotal: Cents,
    pub discount: Cents,
    pub tax: Cents,
    pub tip: Cents,
    pub tip_refunded: Cents,
    pub total: Cents,
    #[schemars(with = "String")]
    pub created_at: Timestamp,
    #[schemars(with = "Option<String>")]
    pub paid_at: Option<Timestamp>,
    /// The last day to pay a bill.
    #[schemars(with = "Option<String>")]
    pub pay_by: Option<Date>,
    /// When the private session or class begins that it is the bill of.
    #[schemars(with = "Option<String>")]
    pub session_at: Option<Timestamp>,
    /// The client whose code it was. Only where staff look at this one sale.
    pub brought_by: Option<BroughtBy>,
    pub lines: Vec<OrderLineInfo>,
    pub payments: Vec<PaymentInfo>,
    /// How many visits to come use what a payment paid for that a bank took back. They stay until
    /// someone cancels them.
    pub still_booked: u32,
    pub refunds: Vec<RefundInfo>,
    /// Set when it began on a website of the studio.
    pub site: Option<OrderSite>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OrderSite {
    pub site_id: Id<Site>,
    /// What the website wrote with it, for itself.
    pub data: BTreeMap<String, String>,
}

/// A client who brought the buyer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BroughtBy {
    pub person_id: Id<Person>,
    pub name: String,
    /// The credit that they were promised.
    pub reward: Cents,
    pub state: ReferralState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OrderLineInfo {
    pub order_line_id: Id<OrderLine>,
    pub product_id: Id<Product>,
    /// By language.
    pub name: BTreeMap<String, String>,
    /// Tells a membership from signing up for it, which have the same name.
    pub gives: Fulfilment,
    pub for_person_id: Option<Id<Person>>,
    pub quantity: u32,
    pub unit: Cents,
    pub discount: Cents,
    pub tax: Cents,
    /// With tax.
    pub total: Cents,
    pub refunded: Cents,
    /// The pass it gave.
    pub pass_id: Option<Id<Pass>>,
    /// The gift card it gave.
    pub gift_card: Option<GiftCardInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaymentInfo {
    pub payment_id: Id<Payment>,
    pub with: Tender,
    pub amount: Cents,
    /// Also what is still on its way back.
    pub refunded: Cents,
    /// What the bank of the client took back. It cannot be paid back once more.
    pub taken_back: Cents,
    /// What was paid back in Stripe's own pages, and not here. It is not in `refunded`, and cannot
    /// be paid back once more.
    pub paid_back_there: Cents,
    /// What it paid for and is not used stands still, until the bank gives the money back or staff
    /// settle it.
    pub stopped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RefundInfo {
    pub refund_id: Id<Refund>,
    pub payment_id: Id<Payment>,
    /// Nothing for the tip.
    pub order_line_id: Option<Id<OrderLine>>,
    pub amount: Cents,
    pub back_to: BackTo,
    /// One that failed counts for nothing: the money is still at the studio.
    pub state: RefundState,
    #[schemars(with = "String")]
    pub at: Timestamp,
}
