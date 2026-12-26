//! What the rest of the program knows of a connected app.
//!
//! To add one: a line in `core::linked::LinkedApp`, a door in `ports::linked::OutsideApps`, a file
//! here, and a line in [`of`]. Commands, page, keys, retries and disconnecting are there already, and
//! nothing of the other apps changes. `tests/linked.rs` puts each through the same trial.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::id::{Connection, Id};
use openmind_core::linked::LinkedApp;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Clock;
use openmind_ports::database::DbFault;
use openmind_ports::linked::OutsideApps;
use openmind_ports::repos::linked::LinkRow;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::ServiceFault;

mod google_calendar;

/// How far one turn came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reached {
    /// Nothing is left to do.
    All,
    /// It goes on in the next turn.
    Some,
    /// What we write in is no longer there.
    PlaceGone,
    Stopped(ServiceFault),
}

/// One turn of a connection. No other of it runs at the same time.
pub struct Turn<'a> {
    pub link: &'a LinkRow,
    pub access: &'a Secret,
    pub store: &'a dyn Store,
    pub clock: &'a dyn Clock,
    pub apps: &'a dyn OutsideApps,
}

/// One version of one app.
#[async_trait(?Send)]
pub trait ConnectedApp: Sync {
    /// Whether the account holds something else than the studio has here. It only reads.
    fn is_behind(&self, link: &LinkRow, repos: &dyn Repos, now: Timestamp)
    -> Result<bool, DbFault>;

    /// Makes in the account what we write in, and answers its id there. Asked once, before the first
    /// turn.
    async fn make_place(&self, turn: &Turn<'_>) -> Result<Result<String, ServiceFault>, DbFault>;

    /// Brings the account closer, for some seconds at most. It saves each step, so one that is cut
    /// short goes on from there.
    async fn catch_up(&self, turn: &Turn<'_>, place: &str) -> Result<Reached, DbFault>;

    /// Forgets what the account held, because the place is gone.
    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault>;
}

/// `None` for a version that this program does not know, such as after going back to an older one.
/// Such a connection is left as it is.
pub fn of(app: LinkedApp, version: u16) -> Option<&'static dyn ConnectedApp> {
    match app {
        LinkedApp::GoogleCalendar => match version {
            1 => Some(&google_calendar::First),
            _ => None,
        },
    }
}
