//! What the rest of the program knows of a connected app.
//!
//! To add one: a line in `core::linked::LinkedApp`, a door in `ports::linked::OutsideApps`, a file
//! here that begins with its name, and a line in [`of`]. Commands, page, keys, retries and disconnecting are there already, and
//! nothing of the other apps changes. `tests/linked.rs` puts each through the same trial.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::id::{Connection, Id};
use openmind_core::keys::{RootKey, hex};
use openmind_core::linked::LinkedApp;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Clock;
use openmind_ports::database::DbFault;
use openmind_ports::linked::OutsideApps;
use openmind_ports::repos::linked::LinkRow;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::ServiceFault;
use sha2::{Digest, Sha256};

mod google_calendar;
mod google_drive;
mod mailchimp;
mod own_calendar;

#[cfg(test)]
pub(crate) use mailchimp::seat_after_begin;

/// What a look at our own database says of an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The account holds something else than the studio has here.
    Behind,
    Level,
    /// All that the app takes is there. The rest is tried again later.
    LevelButRefused,
}

/// How far one turn came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reached {
    /// Nothing is left to do.
    All,
    /// It goes on in the next turn.
    Some,
    /// What we write in is no longer there.
    PlaceGone,
}

/// One turn of a connection. No other of it runs at the same time.
pub struct Turn<'a> {
    pub link: &'a LinkRow,
    pub access: &'a Secret,
    pub root: &'a RootKey,
    pub store: &'a dyn Store,
    pub clock: &'a dyn Clock,
    pub apps: &'a dyn OutsideApps,
    /// It begins nothing new after this.
    pub until: Timestamp,
}

/// One version of one app.
#[async_trait(?Send)]
pub trait ConnectedApp: Sync {
    /// Compares what the account was sent with what the studio has here. It only reads.
    fn standing(
        &self,
        link: &LinkRow,
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<Standing, DbFault>;

    /// Takes over what an earlier version kept of this connection, when a person connects again.
    fn take_over(&self, link: &LinkRow, repos: &dyn Repos) -> Result<(), DbFault>;

    /// Makes in the account what we write in, and answers its id there. Asked once, before the first
    /// turn.
    async fn make_place(&self, turn: &Turn<'_>) -> Result<Result<String, ServiceFault>, DbFault>;

    /// Brings the account closer. It saves each step, so one that is cut short goes on from there.
    async fn catch_up(
        &self,
        turn: &Turn<'_>,
        place: &str,
    ) -> Result<Result<Reached, ServiceFault>, DbFault>;

    /// Hears once more what the account knows and we do not, before the key is given back. After a
    /// fault it is asked again.
    async fn last_words(&self, _: &Turn<'_>, _: &str) -> Result<Result<(), ServiceFault>, DbFault> {
        Ok(Ok(()))
    }

    /// Forgets what the account held, because the place is gone or new.
    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault>;
}

/// The same for the same text each time.
fn digest(text: &[u8]) -> String {
    let digest: [u8; 32] = Sha256::digest(text).into();
    hex(&digest)
}

/// `None` for a version that this program does not know, such as after going back to an older one.
/// Such a connection is left as it is.
pub fn of(app: LinkedApp, version: u16) -> Option<&'static dyn ConnectedApp> {
    match app {
        LinkedApp::GoogleCalendar => match version {
            1 => Some(&google_calendar::First),
            _ => None,
        },
        LinkedApp::GoogleDrive => match version {
            1 => Some(&google_drive::First),
            _ => None,
        },
        LinkedApp::OwnCalendar => match version {
            1 => Some(&own_calendar::First),
            _ => None,
        },
        LinkedApp::Mailchimp => match version {
            1 => Some(&mailchimp::First),
            _ => None,
        },
    }
}
