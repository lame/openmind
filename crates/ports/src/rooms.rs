//! The service whose live rooms webinars and meetings take place in.

use std::collections::BTreeMap;
use std::rc::Rc;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::cloud::CloudAccess;
use openmind_core::locale::Locale;
use openmind_core::online::{LiveRole, Stay};
use openmind_core::secret::Secret;

use crate::service::{ServiceFault, Written};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewRoom {
    pub title: String,
    /// In which the host speaks, for the live captions.
    pub language: Locale,
    /// Names that a machine would write down wrong.
    pub words: Vec<String>,
}

/// A room, and where in the account it is.
#[derive(Clone, Copy, Debug)]
pub struct RoomAt<'a> {
    pub place: &'a str,
    pub room: &'a str,
}

/// `Debug` prints no name.
#[derive(Clone, PartialEq, Eq)]
pub struct Entrant {
    /// Ours. The same one again is the same person there.
    pub id: String,
    /// Everyone in the room reads it.
    pub name: String,
    pub role: LiveRole,
    /// When their pass ends.
    pub until: Timestamp,
}

impl std::fmt::Debug for Entrant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Entrant(..)")
    }
}

/// Who was in a room and when, by our own ids.
pub type Stays = BTreeMap<String, Vec<Stay>>;

#[async_trait(?Send)]
pub trait RoomHost {
    /// Sees that there is a place for the rooms of this company, with what hosts, helpers and guests
    /// may do in them, and says what the place is called there.
    async fn prepare(&self, company: &str) -> Written<String>;
    async fn make_room(&self, place: &str, room: &NewRoom) -> Written<String>;
    /// A pass for one person. Nothing keeps it, and asking again gives a new one.
    async fn admit(&self, room: RoomAt<'_>, who: &Entrant) -> Written<Secret>;
    /// Sends everyone home, and lets nobody in any more.
    async fn close(&self, room: RoomAt<'_>) -> Written<()>;
    async fn stays(&self, room: RoomAt<'_>) -> Result<Stays, ServiceFault>;
    /// Forgets some of those who were there. `false`: there are more.
    async fn forget(&self, room: RoomAt<'_>) -> Written<bool>;
}

pub trait RoomHosts {
    fn open(&self, access: CloudAccess) -> Rc<dyn RoomHost>;
}

/// The name of the roles is new with each change to what they may do, so a room of an earlier version
/// keeps its own.
pub const ROLES_VERSION: u32 = 1;
