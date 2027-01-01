//! Browsers whose connection a quantum computer could open later.

use jiff::civil::Date;
use openmind_contract::older_browsers::BrowserDay;
use openmind_core::connection::{BrowserOf, Connection, OlderClients};

use crate::database::DbFault;

pub trait OlderBrowserRepo {
    /// The usual one until someone has set it.
    fn clients(&self) -> Result<OlderClients, DbFault>;
    fn set_clients(&self, clients: OlderClients) -> Result<(), DbFault>;
    /// One browser more. Nothing says which one.
    fn note(&self, day: Date, of: BrowserOf, connection: Connection) -> Result<(), DbFault>;
    fn days(&self, since: Date) -> Result<Vec<BrowserDay>, DbFault>;
    fn forget(&self, before: Date) -> Result<(), DbFault>;
}
