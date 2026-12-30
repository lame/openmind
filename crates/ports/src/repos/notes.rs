//! Notes that staff keep about a client.

use jiff::Timestamp;
use openmind_core::id::{Id, Note, Person, Session, Studio};
use openmind_core::note::Audience;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, PartialEq, Eq)]
pub struct NoteRow {
    pub id: Id<Note>,
    pub person: Id<Person>,
    /// Where it was written.
    pub studio: Id<Studio>,
    pub body: String,
    pub audience: Audience,
    pub sensitive: bool,
    pub pinned: bool,
    pub author: Option<Author>,
    pub written_at: Timestamp,
    pub version: u32,
}

/// What it says may be about someone's health, so it never prints.
impl std::fmt::Debug for NoteRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("NoteRow").field(&self.id).finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    pub person: Id<Person>,
    pub name: String,
}

pub trait NoteRepo {
    /// The pinned ones first, and of each the newest first.
    fn about(&self, person: &Id<Person>, most: u32) -> Result<Vec<NoteRow>, DbFault>;
    /// The pinned ones about everyone who has or had a place in a session, the newest first.
    fn pinned(&self, session: &Id<Session>) -> Result<Vec<NoteRow>, DbFault>;
    fn get(&self, id: &Id<Note>) -> Result<Option<NoteRow>, DbFault>;
    fn add(&self, row: &NoteRow) -> Result<(), DbFault>;
    /// Only what it says and for whom.
    fn change(&self, row: &NoteRow) -> Result<Saved, DbFault>;
    fn remove(&self, id: &Id<Note>) -> Result<(), DbFault>;
}
