//! Discount codes in marketing: their plans, and what sales with them came to.

use openmind_core::id::{Discount, Id, MarketingPlan, Merchant, Studio};
use openmind_core::money::{Cents, Currency};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSales {
    pub discount: Id<Discount>,
    pub currency: Currency,
    pub sales: u32,
    pub new_clients: u32,
    pub income: Cents,
    pub given: Cents,
}

pub type CodeInPlan = (Id<Discount>, Id<MarketingPlan>);

pub trait CodeRepo {
    /// Who takes the money of these studios.
    fn sellers(&self, studios: &[Id<Studio>]) -> Result<Vec<Id<Merchant>>, DbFault>;
    /// Of the codes that were used in these studios.
    fn sales(&self, studios: &[Id<Studio>]) -> Result<Vec<CodeSales>, DbFault>;
    /// Of the codes that have one.
    fn plans(&self) -> Result<Vec<CodeInPlan>, DbFault>;
    fn set_plan(
        &self,
        discount: &Id<Discount>,
        plan: Option<&Id<MarketingPlan>>,
    ) -> Result<(), DbFault>;
}
