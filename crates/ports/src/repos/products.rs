//! What is sold, for how much, and with what tax.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::products::{CoverageLine, ProductCopy};
use openmind_core::id::TaxRate as TaxRateKind;
use openmind_core::id::{ClientLevel, CourseRun, Id, Merchant, Price as PriceKind, Product};
use openmind_core::product::{Digital, Price, ProductTerms};
use openmind_core::tax::RateDays;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductRow {
    pub id: Id<Product>,
    pub merchant: Id<Merchant>,
    pub terms: ProductTerms,
    /// By language.
    pub copy: BTreeMap<String, ProductCopy>,
    pub digital: Digital,
    /// What a member is while the membership runs.
    pub level: Option<Id<ClientLevel>>,
    pub tax_rate: Option<Id<TaxRateKind>>,
    pub on_sale: bool,
    pub coverage: Vec<CoverageLine>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceRow {
    pub id: Id<PriceKind>,
    pub product: Id<Product>,
    pub price: Price,
    /// Such as "Opening week".
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaxRateRow {
    pub id: Id<TaxRateKind>,
    pub merchant: Id<Merchant>,
    /// The same for every version of it.
    pub name: String,
    pub days: RateDays,
}

/// What a product names, and which must be there and in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named<'a> {
    Coverage(&'a CoverageLine),
    CourseRun(&'a Id<CourseRun>),
    /// One that people can still join at this moment.
    RunToJoin(&'a Id<CourseRun>, Timestamp),
}

pub trait ProductRepo {
    /// In the order they were made, without the archived ones.
    fn all(&self) -> Result<Vec<ProductRow>, DbFault>;
    /// With the archived ones, whose passes clients may still have.
    fn with_archived(&self) -> Result<Vec<ProductRow>, DbFault>;
    /// Also of one that is archived, for what was sold before.
    fn terms(&self, product: &Id<Product>) -> Result<Option<ProductTerms>, DbFault>;
    /// By language, also of one that is archived.
    fn name(&self, product: &Id<Product>) -> Result<BTreeMap<String, String>, DbFault>;
    /// Which tax it has, also when it is archived. An `Err` when there is no such product.
    fn tax_of(&self, product: &Id<Product>) -> Result<Option<Id<TaxRateKind>>, DbFault>;
    fn add(&self, product: &ProductRow) -> Result<(), DbFault>;
    /// Everything but the merchant and the kind. Writes only if the version is still that of the
    /// row, and adds one to it.
    fn change(&self, product: &ProductRow) -> Result<Saved, DbFault>;
    fn archive(&self, product: &Id<Product>, at: Timestamp) -> Result<(), DbFault>;
    /// Whether anyone has it, or was promised it in an email.
    fn is_sold(&self, product: &Id<Product>, now: Timestamp) -> Result<bool, DbFault>;
    /// Whether a private service is still paid for with it.
    fn is_asked_for(&self, product: &Id<Product>) -> Result<bool, DbFault>;
    fn is_there(&self, named: Named<'_>) -> Result<bool, DbFault>;

    /// Those whose end has not passed, in the order they begin. Some may have been replaced.
    fn prices(&self, now: Timestamp) -> Result<Vec<PriceRow>, DbFault>;
    fn add_price(&self, price: &PriceRow) -> Result<(), DbFault>;
    fn end_price(&self, price: &Id<PriceKind>, until: Timestamp) -> Result<(), DbFault>;

    fn tax_rates(&self) -> Result<Vec<TaxRateRow>, DbFault>;
    fn add_tax_rate(&self, rate: &TaxRateRow) -> Result<(), DbFault>;
    fn end_tax_rate(&self, rate: &Id<TaxRateKind>, until: Date) -> Result<(), DbFault>;
}
