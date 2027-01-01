//! Gift cards that were sold.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::gift_card::GiftCardState;
use openmind_core::id::{GiftCard, Id, Merchant, OrderLine, Person, Studio};
use openmind_core::money::Cents;

use crate::database::DbFault;
use crate::repos::orders::SoldThrough;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GiftCardRow {
    pub id: Id<GiftCard>,
    pub merchant: Id<Merchant>,
    /// `None` for one that was imported.
    pub line: Option<Id<OrderLine>>,
    pub code_hash: String,
    pub code_sealed: String,
    pub amount: Cents,
    pub last_day: Option<Date>,
    pub state: GiftCardState,
}

/// Who bought a card, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GiftCardSale {
    pub buyer: Option<Id<Person>>,
    pub studio: Id<Studio>,
    pub through: SoldThrough,
}

pub trait GiftCardRepo {
    fn add(&self, row: &GiftCardRow, at: Timestamp) -> Result<(), DbFault>;
    fn get(&self, card: &Id<GiftCard>) -> Result<Option<GiftCardRow>, DbFault>;
    fn by_code(&self, code_hash: &str) -> Result<Option<GiftCardRow>, DbFault>;
    fn of_line(&self, line: &Id<OrderLine>) -> Result<Option<GiftCardRow>, DbFault>;
    fn sale_of(&self, card: &Id<GiftCard>) -> Result<Option<GiftCardSale>, DbFault>;
    /// Whether a bank took back money that was paid for it, and that is not settled.
    fn is_stopped(&self, card: &Id<GiftCard>) -> Result<bool, DbFault>;
    /// With who used it, if someone did.
    fn set_state(
        &self,
        card: &Id<GiftCard>,
        state: GiftCardState,
        by: Option<&Id<Person>>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Those of a merchant that are still active, and whose last day is before this one.
    fn over(
        &self,
        merchant: &Id<Merchant>,
        today: Date,
        most: u32,
    ) -> Result<Vec<GiftCardRow>, DbFault>;
}
