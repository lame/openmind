//! Sales at the desk: what someone takes, what it costs, how they pay, and what goes back.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::Tender;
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
        #[schemars(range(min = 1, max = 10000))]
        bps: u16,
    },
    Amount {
        amount: Cents,
    },
    /// A code of the studio.
    Code {
        #[schemars(length(max = 40))]
        code: String,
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
    #[schemars(length(min = 1, max = 300))]
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Refunded {
    pub refund_id: Id<Refund>,
    pub order: OrderInfo,
}

/// The sales of a studio, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSales {
    pub studio_id: Id<Studio>,
    /// Only those with a lower number, for the next page.
    #[serde(default)]
    pub below: Option<i64>,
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

/// Lets go of the bill of a private session that nobody paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LetBillGo {
    pub order_id: Id<Order>,
}

/// What the caller still has to pay for private sessions.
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
    /// When the private session begins that it is the bill of.
    #[schemars(with = "Option<String>")]
    pub session_at: Option<Timestamp>,
    /// The client whose code it was. Only where staff look at this one sale.
    pub brought_by: Option<BroughtBy>,
    pub lines: Vec<OrderLineInfo>,
    pub payments: Vec<PaymentInfo>,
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
