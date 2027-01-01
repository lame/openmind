//! What the company sells: visits, packs, memberships, courses, gift cards and things.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{
    AppointmentOption, ClientLevel, Id, Merchant, Price, Product, Service, Studio, Tag, TaxRate,
};
use openmind_core::looks::As;
use openmind_core::money::Cents;
use openmind_core::order::TaxMode;
use openmind_core::product::{Audience, Coverage, Digital, ProductTerms};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed, Within};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Products {
    pub items: Vec<ProductInfo>,
    /// Who can sell something new.
    pub sellers: Vec<Seller>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Seller {
    pub merchant_id: Id<Merchant>,
    pub name: String,
    /// Three letters, such as `USD`. All that they sell is in it.
    pub currency: String,
    /// The clock that their prices and taxes begin and end by.
    pub time_zone: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProductInfo {
    pub product_id: Id<Product>,
    pub merchant_id: Id<Merchant>,
    /// Three letters, such as `USD`. Every amount of this product is in it.
    pub currency: String,
    pub terms: ProductTerms,
    /// By language. The company's own language is always there.
    pub copy: BTreeMap<String, ProductCopy>,
    pub digital: Digital,
    pub client_level_id: Option<Id<ClientLevel>>,
    pub tax_rate_id: Option<Id<TaxRate>>,
    pub on_sale: bool,
    pub coverage: Vec<CoverageLine>,
    /// Those that hold now, and those that come.
    pub prices: Vec<PriceInfo>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PriceInfo {
    pub price_id: Id<Price>,
    pub amount: Cents,
    #[schemars(with = "String")]
    pub from: Timestamp,
    /// The first moment it no longer holds.
    #[schemars(with = "Option<String>")]
    pub until: Option<Timestamp>,
    pub audience: Audience,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProductCopy {
    pub name: Line<1, 80>,
    /// One or two sentences for a list.
    #[serde(default)]
    pub summary: Line<0, 300>,
}

/// Sessions it can be used for. What is left out means any, and all that is named must fit.
/// A private session is covered only by a line that names its service, a tag of it, or its option.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoverageLine {
    #[serde(default)]
    pub service_id: Option<Id<Service>>,
    /// Services with this tag.
    #[serde(default)]
    pub service_tag_id: Option<Id<Tag>>,
    /// Only this option of a private service, such as 60 minutes alone.
    #[serde(default)]
    pub appointment_option_id: Option<Id<AppointmentOption>>,
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// Also the videos of these services.
    #[serde(default)]
    pub includes_video: bool,
}

impl CoverageLine {
    pub fn sessions(&self) -> Coverage {
        Coverage {
            service: self.service_id.clone(),
            tag: self.service_tag_id.clone(),
            option: self.appointment_option_id.clone(),
            studio: self.studio_id.clone(),
        }
    }

    /// Whether the other line allows at least the same.
    pub fn is_within(&self, wider: &Self) -> bool {
        self.sessions().is_within(&wider.sessions())
            && (!self.includes_video || wider.includes_video)
    }
}

/// What can be bought today, as a website shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ForSale {
    pub items: Vec<Offer>,
    /// Whether clients can pay by card online. If not, they can only buy what a code or their credit
    /// pays in full.
    pub takes_cards: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Offer {
    pub product_id: Id<Product>,
    pub merchant_id: Id<Merchant>,
    /// Three letters, such as `USD`.
    pub currency: String,
    pub terms: ProductTerms,
    pub copy: BTreeMap<String, ProductCopy>,
    pub coverage: Vec<CoverageLine>,
    /// What everyone pays now. Nothing for a gift card, whose buyer chooses the amount, and nothing
    /// for what only new clients can buy, or only people with some tag.
    pub price: Option<Cents>,
    /// What someone new pays, where that is less.
    pub new_client_price: Option<Cents>,
    /// Whether tax is added to these prices, or is in them already.
    pub tax_mode: TaxMode,
    /// The tax of today, in millionths: 8.875% is 88750. Zero when none is due.
    pub tax_rate_millionths: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateProduct {
    /// Who sells it. It may be left out when the company has only one merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    pub terms: ProductTerms,
    /// By language. It must have the company's own.
    pub copy: BTreeMap<String, ProductCopy>,
    #[serde(default)]
    pub digital: Digital,
    /// Only for a membership: the level it gives.
    #[serde(default)]
    pub client_level_id: Option<Id<ClientLevel>>,
    /// Nothing means that no tax is due.
    #[serde(default)]
    pub tax_rate_id: Option<Id<TaxRate>>,
    /// Only for visits, packs and memberships, which need at least one line.
    #[serde(default)]
    #[schemars(length(max = 50))]
    pub coverage: Vec<CoverageLine>,
    /// What everyone pays from now on. A gift card has none.
    #[serde(default)]
    pub price: Option<Cents>,
    /// Whether clients can buy it at once. Never for a fee.
    pub on_sale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProductCreated {
    pub product_id: Id<Product>,
}

/// Replaces what a product is. The kind stays. Once someone has it, the terms and the level it
/// gives stay too, and what it covers can only grow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeProduct {
    pub product_id: Id<Product>,
    pub terms: ProductTerms,
    pub copy: BTreeMap<String, ProductCopy>,
    #[serde(default)]
    pub digital: Digital,
    #[serde(default)]
    pub client_level_id: Option<Id<ClientLevel>>,
    #[serde(default)]
    pub tax_rate_id: Option<Id<TaxRate>>,
    #[serde(default)]
    #[schemars(length(max = 50))]
    pub coverage: Vec<CoverageLine>,
    pub on_sale: bool,
    pub version: u32,
}

/// It can no longer be bought. Whoever has it keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveProduct {
    pub product_id: Id<Product>,
}

/// Adds a price. A buyer always gets the lowest one that is for them. A price without an end takes
/// the place of the one before it for the same people. One with an end stands beside it, so it can
/// only make something cheaper for a while.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPrice {
    pub product_id: Id<Product>,
    pub amount: Cents,
    /// Nothing means now.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub from: Option<Timestamp>,
    /// The first moment it no longer holds.
    #[serde(default)]
    #[schemars(with = "Option<As<Timestamp>>")]
    pub until: Option<Timestamp>,
    pub audience: Audience,
    /// Such as "Opening week".
    #[serde(default)]
    pub label: Line<0, 80>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PriceSet {
    pub price_id: Id<Price>,
}

/// Ends a price now, or never lets it begin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndPrice {
    pub price_id: Id<Price>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaxRates {
    pub items: Vec<TaxRateInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaxRateInfo {
    pub tax_rate_id: Id<TaxRate>,
    pub merchant_id: Id<Merchant>,
    pub name: String,
    /// In millionths: 8.875% is 88750.
    pub rate_millionths: u32,
    #[schemars(with = "String")]
    pub from: Date,
    /// The last day it holds.
    #[schemars(with = "Option<String>")]
    pub until: Option<Date>,
}

/// A name that is there already gets a new version from that day on. Products that name the old one
/// follow by themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddTaxRate {
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// Such as "City sales tax".
    pub name: Line<1, 80>,
    pub rate_millionths: Within<u32, 0, 1_000_000>,
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TaxRateAdded {
    pub tax_rate_id: Id<TaxRate>,
}

/// Its last day, today or later. Products that name it are sold without tax afterwards, until they
/// name another. The day before it begins takes back one that has not begun.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndTaxRate {
    pub tax_rate_id: Id<TaxRate>,
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}
