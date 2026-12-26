//! Where clients have private sessions when the instructor travels.

use jiff::Timestamp;
use openmind_core::id::{ClientPlace, Id, Person};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeRow {
    pub id: Id<ClientPlace>,
    pub person: Id<Person>,
    pub label: String,
    /// Sealed for this id.
    pub address: String,
    /// Each way.
    pub travel_minutes: u16,
}

/// None of these answers with one that was removed.
pub trait HomeRepo {
    fn home(&self, id: &Id<ClientPlace>) -> Result<Option<HomeRow>, DbFault>;
    fn homes_of(&self, person: &Id<Person>) -> Result<Vec<HomeRow>, DbFault>;
    fn add_home(&self, row: &HomeRow) -> Result<(), DbFault>;
    fn set_travel(&self, id: &Id<ClientPlace>, minutes: u16) -> Result<(), DbFault>;
    /// The longest way to any place this client ever had here.
    fn longest_way(&self, person: &Id<Person>) -> Result<u16, DbFault>;
    /// Whether this instructor has or had something with this client: a session, a standing time or
    /// a request for them.
    fn is_client_of(&self, client: &Id<Person>, instructor: &Id<Person>) -> Result<bool, DbFault>;
    /// Whether a time there is offered, and the client has yet to answer.
    fn is_offered(&self, id: &Id<ClientPlace>, now: Timestamp) -> Result<bool, DbFault>;
    /// Whether a session that is not over, a standing time or an open request is there.
    fn is_visited(&self, id: &Id<ClientPlace>, now: Timestamp) -> Result<bool, DbFault>;
    /// Its address is gone for good.
    fn remove_home(&self, id: &Id<ClientPlace>, now: Timestamp) -> Result<(), DbFault>;
}
