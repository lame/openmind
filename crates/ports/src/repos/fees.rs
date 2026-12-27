//! Fees for late cancels and missed visits.

use jiff::Timestamp;
use openmind_core::booking::policy::FeeReason;
use openmind_core::id::{Booking, Id, Merchant, Person, Product};
use openmind_core::money::Cents;

use crate::database::DbFault;

/// What someone agreed to when they booked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgreementRow {
    pub booking: Id<Booking>,
    /// Who said yes.
    pub person: Id<Person>,
    pub late_cancel: Option<Cents>,
    pub no_show: Option<Cents>,
    pub at: Timestamp,
}

/// One that waits until the visit is settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueFeeRow {
    pub booking: Id<Booking>,
    pub reason: FeeReason,
    /// Before tax that is added.
    pub amount: Cents,
    pub due_at: Timestamp,
}

pub trait FeeRepo {
    /// In place of what they agreed to before.
    fn agree(&self, row: &AgreementRow) -> Result<(), DbFault>;
    fn agreement(&self, booking: &Id<Booking>) -> Result<Option<AgreementRow>, DbFault>;
    /// In place of one that waits already.
    fn owe(&self, row: &DueFeeRow) -> Result<(), DbFault>;
    fn waits(&self, booking: &Id<Booking>) -> Result<Option<DueFeeRow>, DbFault>;
    fn forget(&self, booking: &Id<Booking>) -> Result<(), DbFault>;
    /// Those that are due, the first first.
    fn due(&self, now: Timestamp, most: u32) -> Result<Vec<DueFeeRow>, DbFault>;
    fn product(
        &self,
        merchant: &Id<Merchant>,
        reason: FeeReason,
    ) -> Result<Option<Id<Product>>, DbFault>;
    fn set_product(
        &self,
        merchant: &Id<Merchant>,
        reason: FeeReason,
        product: &Id<Product>,
    ) -> Result<(), DbFault>;
}
