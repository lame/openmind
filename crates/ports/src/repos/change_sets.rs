//! Changes that were proposed together, and what trying them shows.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::change_sets::{ChangePreview, ChangeSetState, ProposedChange};
use openmind_core::id::{ApiGrant, ChangeSet, Id, Person};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewChangeSet {
    pub id: Id<ChangeSet>,
    pub title: String,
    /// The agent that proposed it, if one did.
    pub grant: Option<Id<ApiGrant>>,
    /// Who proposed it, or for whom.
    pub person: Id<Person>,
    pub changes: Vec<ProposedChange>,
    pub previews: Vec<ChangePreview>,
    pub needs_person: bool,
    pub proposed_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeSetRow {
    pub set: NewChangeSet,
    /// Open also after its time.
    pub state: ChangeSetState,
    pub person_name: String,
    pub program: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Decision<'a> {
    pub state: ChangeSetState,
    pub by: &'a Id<Person>,
    pub at: Timestamp,
    /// What the changes did.
    pub previews: &'a [ChangePreview],
}

/// How far things were before a change was tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub last_event: i64,
    pub planned_sessions: i32,
}

#[derive(Clone, Copy, Debug)]
pub enum Whose<'a> {
    Everyone,
    Person(&'a Id<Person>),
    /// What one agent proposed.
    Grant(&'a Id<ApiGrant>),
}

pub trait ChangeSetRepo {
    fn propose(&self, new: &NewChangeSet) -> Result<(), DbFault>;
    fn change_set(&self, id: &Id<ChangeSet>) -> Result<Option<ChangeSetRow>, DbFault>;
    /// The newest first.
    fn change_sets(&self, of: Whose<'_>) -> Result<Vec<ChangeSetRow>, DbFault>;
    fn decide(&self, id: &Id<ChangeSet>, decision: &Decision<'_>) -> Result<(), DbFault>;

    fn mark(&self) -> Result<Mark, DbFault>;
    /// How many events of each kind there were since.
    fn happened_since(&self, mark: Mark) -> Result<BTreeMap<String, u32>, DbFault>;
    /// What a person needs to read to know which thing this is, or what it says: the name of a room,
    /// the address of a contact, the text of a post. `None` for one that is not there.
    fn name_of(&self, id: &str) -> Result<Option<String>, DbFault>;
}
