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

use super::apps::{self, ConnectedApp, Reached, Standing, Turn};
use super::keys::{self, Key};
use crate::action::Ask;
use crate::board::works_with_tasks;
use crate::effects::Outside;

/// How long a change here can take until it is there.
const BETWEEN: SignedDuration = SignedDuration::from_mins(5);
const NOTHING_CONNECTED: SignedDuration = SignedDuration::from_hours(1);
/// A turn begins nothing new after this. What it began then still ends before its lease does.
pub const TURN: SignedDuration = SignedDuration::from_secs(15);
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

/// What is still wrong once all that can be done is done.
fn left(standing: Standing) -> Option<LinkTrouble> {
    match standing {
        Standing::Behind | Standing::Level => None,
        Standing::LevelButRefused => Some(LinkTrouble::Refused),
    }
}

/// Whether it is of a person who works with tasks in no studio any more, or whom staff keep out.
fn has_left(link: &LinkRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(person) = &link.person else {
        return Ok(false);
    };
    for studio in repos.places().studios()? {
        if works_with_tasks(&studio.id, person, repos)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Looks at each app that works, and plans a turn for those that are behind.
pub fn compare(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let mut next = NOTHING_CONNECTED;
    for link in repos.linked().links()? {
        if has_left(&link, repos)? {
            super::end(link, repos, ask)?;
            continue;
        }
        let app = apps::of(link.app, link.version);
        let Some(app) = app.filter(|_| link.state == LinkState::Working) else {
            continue;
        };
        next = BETWEEN;
        let trouble = match app.standing(&link, repos, ask.now) {
            Ok(Standing::Behind) => {
                if !repos.effects().is_busy(&lane(&link.id))? {
                    plan(&link.id, ask.ids, ask.now, repos)?;
                }
                continue;
            }
            Ok(level) => left(level),
            // The database itself. That is nothing of this app.
            Err(DbFault::Unavailable) => return Err(DbFault::Unavailable),
            Err(DbFault::Constraint(_) | DbFault::Corrupt { .. } | DbFault::TooLarge) => {
                Some(LinkTrouble::OurFault)
            }
        };
        if link.trouble != trouble {
            let row = LinkRow { trouble, ..link };
            repos.linked().keep_link(&row, ask.now)?;
        }
    }
    keys::forget_ended(repos, ask.now)?;
    Ok(after(ask.now, next))
}

/// What else has to be true together with the row is changed there too.
type Revision<'a> = dyn Fn(&mut LinkRow, &dyn Repos) -> Result<(), DbFault> + 'a;

/// Changes the row, if it is still the one that was read. `false` if a person changed it meanwhile.
pub fn revise(
    outside: Outside<'_>,
    link: &mut LinkRow,
    change: &Revision<'_>,
) -> Result<bool, DbFault> {
    let mut is_same = false;
    outside.store.change(&mut |repos| {
        let row = repos.linked().link(&link.id)?;
        let row = row.filter(|row| row.sealed == link.sealed && row.state == link.state);
        is_same = row.is_some();
        if let Some(mut row) = row {
            change(&mut row, repos)?;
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

/// Whether the key itself was refused. A provider can end one before its time.
fn is_key_refused(went: &Result<Reached, Trouble>) -> bool {
    matches!(went, Err(Trouble::Service(fault))
        if fault.kind == FaultKind::SignIn && fault.status == Some(401))
}

async fn work(
    outside: Outside<'_>,
    app: &dyn ConnectedApp,
    link: &mut LinkRow,
) -> Result<Reached, Trouble> {
    let until = after(outside.clock.now(), TURN);
    let went = attempt(outside, app, link, (Key::Kept, until)).await;
    if is_key_refused(&went) {
        return attempt(outside, app, link, (Key::New, until)).await;
    }
    went
}

pub fn turn<'a>(
    outside: Outside<'a>,
    link: &'a LinkRow,
    (access, until): (&'a Secret, Timestamp),
) -> Turn<'a> {
    Turn {
        until,
        link,
        access,
        root: &outside.secrets.root,
        store: outside.store,
        clock: outside.clock,
        apps: outside.apps,
    }
}

async fn attempt(
    outside: Outside<'_>,
    app: &dyn ConnectedApp,
    link: &mut LinkRow,
    (key, until): (Key, Timestamp),
) -> Result<Reached, Trouble> {
    let access = keys::open(outside, link, key).await?;
    let place = if let Some(place) = link.place.clone() {
        place
    } else {
        let made = app
            .make_place(&turn(outside, link, (&access, until)))
            .await?;
        let place = made.map_err(Trouble::Service)?;
        let now = outside.clock.now();
        let keep = |row: &mut LinkRow, repos: &dyn Repos| {
            row.place = Some(place.clone());
            row.last_ok_at = Some(now);
            // A new place is empty, whatever we knew of an earlier one.
            app.forget(&row.id, repos)
        };
        if !revise(outside, link, &keep)? {
            return Err(Trouble::Replaced);
        }
        place
    };
    let turn = turn(outside, link, (&access, until));
    app.catch_up(&turn, &place).await?.map_err(Trouble::Service)
}

fn settle(
    outside: Outside<'_>,
    app: &dyn ConnectedApp,
    mut link: LinkRow,
    reached: Reached,
) -> Result<(), DbFault> {
    if reached == Reached::PlaceGone {
        return place_gone(outside, app, &mut link);
    }
    let now = outside.clock.now();
    let keep = |row: &mut LinkRow, repos: &dyn Repos| {
        row.last_ok_at = Some(now);
        row.trouble = None;
        if reached == Reached::Some {
            return plan(&row.id, outside.ids, now, repos);
        }
        row.trouble = left(app.standing(row, repos, now)?);
        Ok(())
    };
    revise(outside, &mut link, &keep)?;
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
    let now = outside.clock.now();
    let keep = |row: &mut LinkRow, repos: &dyn Repos| {
        row.place = None;
        app.forget(&row.id, repos)?;
        if is_new {
            return plan(&row.id, outside.ids, now, repos);
        }
        row.state = LinkState::Paused;
        row.trouble = Some(LinkTrouble::PlaceGone);
        Ok(())
    };
    revise(outside, link, &keep)?;
    Ok(())
}

/// What the studio reads about it.
fn seen(trouble: &Trouble) -> Option<LinkTrouble> {
    match trouble {
        Trouble::SignedOut => Some(LinkTrouble::SignedOut),
        Trouble::NotRegistered => Some(LinkTrouble::NotRegistered),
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
    let keep = |row: &mut LinkRow, _: &dyn Repos| {
        row.trouble = Some(trouble);
        if trouble == LinkTrouble::SignedOut {
            row.state = LinkState::NeedsSignIn;
        }
        Ok(())
    };
    revise(outside, link, &keep)?;
    Ok(())
}
