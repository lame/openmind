//! Money that a merchant owes a client.

use jiff::Timestamp;
use openmind_core::credit::CreditReason;
use openmind_core::id::{CreditMove, Id, Merchant, Payment, Person};
use openmind_core::money::Cents;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditMoveRow {
    pub id: Id<CreditMove>,
    pub merchant: Id<Merchant>,
    pub person: Id<Person>,
    /// Below zero when it was spent or taken back.
    pub amount: Cents,
    pub reason: CreditReason,
    /// Of what it was spent on, or came back from.
    pub payment: Option<Id<Payment>>,
    pub note: Option<String>,
    pub by: Option<Id<Person>>,
    pub at: Timestamp,
}

pub trait CreditRepo {
    /// All that the client is owed, also what stands still.
    fn owed(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault>;
    /// What of it stands still, because a bank took back the money that it came from.
    fn stopped(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault>;
    /// What they can spend.
    fn left(&self, person: &Id<Person>, merchant: &Id<Merchant>) -> Result<Cents, DbFault>;
    /// The newest first.
    fn moves(
        &self,
        person: &Id<Person>,
        merchant: &Id<Merchant>,
        most: u32,
    ) -> Result<Vec<CreditMoveRow>, DbFault>;
    /// Fails if more goes than there is.
    fn add(&self, row: &CreditMoveRow) -> Result<(), DbFault>;
}
