//! Keeps every connected app up to date, each by itself: what goes wrong with one is written down at
//! that one, and the others go on.

use jiff::{SignedDuration, Timestamp};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::id::{Connection, Id};
use openmind_core::linked::{LinkState, LinkTrouble};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::linked::LinkRow;
use openmind_ports::repos::{DomainEvent, Ending, Repos};
use openmind_ports::service::{FaultKind, SafeCode, ServiceFault};

use super::apps::{self, ConnectedApp, Reached, Turn};
use super::keys;
use crate::action::Ask;
use crate::effects::Outside;

/// How long a change here can take until it is there.
const BETWEEN: SignedDuration = SignedDuration::from_mins(5);
const NOTHING_CONNECTED: SignedDuration = SignedDuration::from_hours(1);
/// The next look at what is behind plans it anew.
const GIVE_UP: SignedDuration = SignedDuration::from_hours(1);

/// Why a turn did not work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    SignedOut,
    /// Someone took the registered app out of the settings.
    NotRegistered,
    Service(ServiceFault),
    /// A person connected again or disconnected meanwhile, so what we know of it is old.
    Replaced,
    Db(DbFault),
}

impl From<DbFault> for Trouble {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

/// All that is sent for one connection goes one after the other.
pub fn lane(id: &Id<Connection>) -> String {
    format!("connection:{id}")
}

fn plan(
    link: &Id<Connection>,
    ids: &dyn IdSource,
    now: Timestamp,
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let id = ids.next("eff");
    let id = id.parse().map_err(|_| DbFault::Corrupt { column: "id" })?;
    let effect = NewEffect {
        once_key: format!("catch-up:{id}"),
        id,
        effect: Effect::CatchUpApp(link.clone()),
        lane: lane(link),
        merchant: None,
        run_after: now,
        give_up_at: after(now, GIVE_UP),
    };
    repos.effects().add(&effect, now)
}

/// Looks at each app that works, and plans a turn for those that are behind.
pub fn compare(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let mut next = NOTHING_CONNECTED;
    for link in repos.linked().links()? {
        let app = apps::of(link.app, link.version);
        let Some(app) = app.filter(|_| link.state == LinkState::Working) else {
            continue;
        };
        next = BETWEEN;
        match app.is_behind(&link, repos, ask.now) {
            Ok(false) => {
                if link.trouble == Some(LinkTrouble::OurFault) {
                    let trouble = None;
                    let row = LinkRow { trouble, ..link };
                    repos.linked().keep_link(&row, ask.now)?;
                }
            }
            Ok(true) => {
                if !repos.effects().is_busy(&lane(&link.id))? {
                    plan(&link.id, ask.ids, ask.now, repos)?;
                }
            }
            // The database itself. That is nothing of this app.
            Err(DbFault::Unavailable) => return Err(DbFault::Unavailable),
            Err(DbFault::Constraint(_) | DbFault::Corrupt { .. } | DbFault::TooLarge) => {
                let trouble = Some(LinkTrouble::OurFault);
                repos
                    .linked()
                    .keep_link(&LinkRow { trouble, ..link }, ask.now)?;
            }
        }
    }
    Ok(after(ask.now, next))
}

/// Changes the row, if it is still the one that was read. `false` if a person changed it meanwhile.
pub fn revise(
    outside: Outside<'_>,
    link: &mut LinkRow,
    change: &dyn Fn(&mut LinkRow),
) -> Result<bool, DbFault> {
    let mut is_same = false;
    outside.store.change(&mut |repos| {
        let row = repos.linked().link(&link.id)?;
        let row = row.filter(|row| row.sealed == link.sealed && row.state == link.state);
        is_same = row.is_some();
        if let Some(mut row) = row {
            change(&mut row);
            let now = outside.clock.now();
            repos.linked().keep_link(&row, now)?;
            if row.state != link.state {
                let event = DomainEvent::LinkMoved {
                    connection: row.id.clone(),
                    app: row.app,
                    to: row.state,
                };
                let job = Actor::Job(OwnWork::TimedJobs);
                repos.events().add(&event, &job, now)?;
            }
            *link = row;
        }
        Ok(Ending::Keep)
    })?;
    Ok(is_same)
}

/// One turn. What goes wrong is kept at the connection, where the studio sees it.
pub async fn take_turn(outside: Outside<'_>, id: &Id<Connection>) -> Result<(), DbFault> {
    let mut link = None;
    outside.store.look(&mut |repos| {
        link = repos.linked().link(id)?;
        Ok(())
    })?;
    let Some(mut link) = link.filter(|link| link.state == LinkState::Working) else {
        return Ok(());
    };
    let Some(app) = apps::of(link.app, link.version) else {
        return Ok(());
    };
    match work(outside, app, &mut link).await {
        Ok(reached) => settle(outside, app, link, reached),
        Err(Trouble::Db(DbFault::Unavailable)) => Err(DbFault::Unavailable),
        Err(trouble) => note(outside, &mut link, &trouble),
    }
}

fn turn<'a>(outside: Outside<'a>, link: &'a LinkRow, access: &'a Secret) -> Turn<'a> {
    Turn {
        link,
        access,
        store: outside.store,
        clock: outside.clock,
        apps: outside.apps,
    }
}

async fn work(
    outside: Outside<'_>,
    app: &dyn ConnectedApp,
    link: &mut LinkRow,
) -> Result<Reached, Trouble> {
    let access = keys::open(outside, link).await?;
    let place = if let Some(place) = link.place.clone() {
        place
    } else {
        let made = app.make_place(&turn(outside, link, &access)).await?;
        let place = made.map_err(Trouble::Service)?;
        let now = outside.clock.now();
        let keep = |row: &mut LinkRow| {
            row.place = Some(place.clone());
            row.last_ok_at = Some(now);
        };
        if !revise(outside, link, &keep)? {
            return Err(Trouble::Replaced);
        }
        place
    };
    Ok(app.catch_up(&turn(outside, link, &access), &place).await?)
}

fn settle(
    outside: Outside<'_>,
    app: &dyn ConnectedApp,
    mut link: LinkRow,
    reached: Reached,
) -> Result<(), DbFault> {
    let is_done = match reached {
        Reached::Stopped(fault) => return note(outside, &mut link, &Trouble::Service(fault)),
        Reached::PlaceGone => return place_gone(outside, app, &mut link),
        Reached::All => true,
        Reached::Some => false,
    };
    let now = outside.clock.now();
    let keep = |row: &mut LinkRow| {
        row.last_ok_at = Some(now);
        row.trouble = None;
    };
    let is_same = revise(outside, &mut link, &keep)?;
    if is_same && !is_done {
        outside.store.change(&mut |repos| {
            plan(&link.id, outside.ids, now, repos)?;
            Ok(Ending::Keep)
        })?;
    }
    Ok(())
}

/// Someone removed it there on purpose, so we stop. Only right after connecting again a new one is
/// made, because that is what the person just asked for.
fn place_gone(
    outside: Outside<'_>,
    app: &dyn ConnectedApp,
    link: &mut LinkRow,
) -> Result<(), DbFault> {
    let is_new = link.last_ok_at.is_none();
    let keep = |row: &mut LinkRow| {
        row.place = None;
        if !is_new {
            row.state = LinkState::Paused;
            row.trouble = Some(LinkTrouble::PlaceGone);
        }
    };
    if !revise(outside, link, &keep)? {
        return Ok(());
    }
    let now = outside.clock.now();
    outside.store.change(&mut |repos| {
        app.forget(&link.id, repos)?;
        if is_new {
            plan(&link.id, outside.ids, now, repos)?;
        }
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// What the studio reads about it.
fn seen(trouble: &Trouble) -> Option<LinkTrouble> {
    match trouble {
        Trouble::SignedOut => Some(LinkTrouble::SignedOut),
        Trouble::NotRegistered => Some(LinkTrouble::TurnedOffThere),
        Trouble::Service(fault) => Some(match fault.kind {
            FaultKind::SignIn => LinkTrouble::SignedOut,
            FaultKind::Down | FaultKind::RateLimited => LinkTrouble::NotReached,
            FaultKind::Refused if fault.code == SafeCode::read("accessNotConfigured") => {
                LinkTrouble::TurnedOffThere
            }
            FaultKind::Refused | FaultKind::NotFound | FaultKind::ChangedFormat => {
                LinkTrouble::Refused
            }
        }),
        Trouble::Replaced => None,
        Trouble::Db(_) => Some(LinkTrouble::OurFault),
    }
}

/// Only keys that are refused need a person. For the rest we try again by ourselves.
fn note(outside: Outside<'_>, link: &mut LinkRow, trouble: &Trouble) -> Result<(), DbFault> {
    let Some(trouble) = seen(trouble) else {
        return Ok(());
    };
    let keep = |row: &mut LinkRow| {
        row.trouble = Some(trouble);
        if trouble == LinkTrouble::SignedOut {
            row.state = LinkState::NeedsSignIn;
        }
    };
    revise(outside, link, &keep)?;
    Ok(())
}
