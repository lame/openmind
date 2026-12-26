//! What opens the account of a connection. It is sealed for that row alone.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::sign_in::Token;
use openmind_core::id::{Connection, Id};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::linked::{AppProvider, LinkState};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::linked::{OutsideAccount, Renewed};
use openmind_ports::repos::Repos;
use openmind_ports::repos::linked::LinkRow;
use openmind_ports::service::{FaultKind, ServiceFault, Written};
use serde::{Deserialize, Serialize};

use super::catch_up::{TURN, Trouble, lane, revise, turn};
use super::{apps, registration};
use crate::action::Ask;
use crate::effects::Outside;

/// A key that ends sooner than this is renewed first, so it does not end on the way.
const SPARE: SignedDuration = SignedDuration::from_mins(2);
/// A right that nobody could give back by then stays, until the person takes it back there.
const GIVES_BACK_FOR: SignedDuration = SignedDuration::from_hours(48);

#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    /// `None` where the access key lasts by itself.
    lasting: Option<Token>,
    access: Token,
    until: Option<Timestamp>,
}

pub fn seal(
    id: &Id<Connection>,
    keys: &Renewed,
    root: &RootKey,
    random: [u8; 24],
) -> Result<String, DbFault> {
    let kept = Kept {
        lasting: keys.lasting.clone().map(Token),
        access: Token(keys.access.key.clone()),
        until: keys.access.until,
    };
    let kept = serde_json::to_string(&kept).map_err(|_| DbFault::TooLarge)?;
    let kept = Secret::new(kept);
    root.seal(Purpose::ServiceSecret, id.as_str(), &kept, random)
        .map_err(|_| DbFault::TooLarge)
}

/// `None` for what another root key sealed, such as in a copy of the database.
fn unseal(id: &Id<Connection>, sealed: &str, root: &RootKey) -> Option<Kept> {
    let kept = root
        .open(Purpose::ServiceSecret, id.as_str(), sealed)
        .ok()?;
    serde_json::from_str(kept.reveal()).ok()
}

/// Which key to open the account with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// The one we have, unless it ends soon.
    Kept,
    /// The one we have was refused before its time.
    New,
}

/// A key that opens the account now. A new one is saved before it is used, because a provider may
/// end the old one with it.
pub async fn open(outside: Outside<'_>, link: &mut LinkRow, key: Key) -> Result<Secret, Trouble> {
    let root = &outside.secrets.root;
    let sealed = link.sealed.as_deref();
    let kept = sealed.and_then(|sealed| unseal(&link.id, sealed, root));
    let kept = kept.ok_or(Trouble::SignedOut)?;
    let soon = after(outside.clock.now(), SPARE);
    if key == Key::Kept && kept.until.is_none_or(|until| until > soon) {
        return Ok(kept.access.0);
    }
    let lasting = kept.lasting.ok_or(Trouble::SignedOut)?.0;
    let provider = link.app.facts().provider;
    let ours = registration(provider, outside.secrets).ok_or(Trouble::NotRegistered)?;
    let renewed = outside.apps.sign_in(provider).renew(&ours, &lasting).await;
    let mut renewed = renewed.map_err(Trouble::Service)?;
    renewed.lasting = renewed.lasting.or(Some(lasting));
    let mut random = [0; 24];
    outside.entropy.fill(&mut random);
    let sealed = seal(&link.id, &renewed, root, random)?;
    let keep = |row: &mut LinkRow, _: &dyn Repos| {
        row.sealed = Some(sealed.clone());
        Ok(())
    };
    if !revise(outside, link, &keep)? {
        return Err(Trouble::Replaced);
    }
    Ok(renewed.access.key)
}

/// Whether an app that is connected uses this account. A provider ends all rights of an account
/// together.
pub fn is_used(
    provider: AppProvider,
    account: &OutsideAccount,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let is_same =
        |row: &LinkRow| row.app.facts().provider == provider && row.account.id == account.id;
    Ok(repos.linked().links()?.iter().any(is_same))
}

/// Goes in the lane of the connection, behind what is under way there.
pub fn plan_to_give_back(row: &LinkRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let id = ask.new_id()?;
    let effect = NewEffect {
        once_key: format!("give-back:{id}"),
        id,
        effect: Effect::GiveBackAccess {
            connection: row.id.clone(),
            provider: row.app.facts().provider,
        },
        lane: lane(&row.id),
        merchant: None,
        run_after: ask.now,
        give_up_at: after(ask.now, GIVES_BACK_FOR),
    };
    repos.effects().add(&effect, ask.now)
}

/// Why the key is still needed. A key that opens nothing any more is not.
async fn last_words(
    outside: Outside<'_>,
    link: &LinkRow,
    access: &Secret,
) -> Result<Option<ServiceFault>, DbFault> {
    let app = apps::of(link.app, link.version);
    let Some((app, place)) = app.zip(link.place.as_deref()) else {
        return Ok(None);
    };
    let until = after(outside.clock.now(), TURN);
    let turn = turn(outside, link, (access, until));
    Ok(match app.last_words(&turn, place).await? {
        Ok(()) => None,
        Err(fault) => match fault.kind {
            FaultKind::Down | FaultKind::RateLimited => Some(fault),
            FaultKind::SignIn
            | FaultKind::Refused
            | FaultKind::NotFound
            | FaultKind::ChangedFormat => None,
        },
    })
}

/// `None` if there is nothing to give back any more, such as when the same account was connected
/// again meanwhile. Its new right would end too.
pub(crate) async fn give_back(
    outside: Outside<'_>,
    (id, provider): (&Id<Connection>, AppProvider),
) -> Result<Option<Written<()>>, DbFault> {
    let mut link = None;
    let mut is_used = false;
    outside.store.look(&mut |repos| {
        link = repos.linked().link(id)?;
        if let Some(link) = &link {
            is_used = self::is_used(provider, &link.account, repos)?;
        }
        Ok(())
    })?;
    let Some(mut link) = link.filter(|link| link.state == LinkState::Removed) else {
        return Ok(None);
    };
    let sealed = link.sealed.as_deref();
    let kept = sealed.and_then(|sealed| unseal(id, sealed, &outside.secrets.root));
    let given = match kept.filter(|_| !is_used) {
        Some(kept) => {
            if let Some(fault) = last_words(outside, &link, &kept.access.0).await? {
                return Ok(Some(Written::Not(fault)));
            }
            let key = kept.lasting.unwrap_or(kept.access).0;
            Some(outside.apps.sign_in(provider).give_back(&key).await)
        }
        None => None,
    };
    if given.is_none() || given == Some(Written::Done(())) {
        revise(outside, &mut link, &|row, _| {
            row.sealed = None;
            Ok(())
        })?;
    }
    Ok(given)
}

/// Forgets the keys whose right nobody could give back in time.
pub fn forget_ended(repos: &dyn Repos, now: Timestamp) -> Result<(), DbFault> {
    for link in repos.linked().ending_links()? {
        if !repos.effects().is_busy(&lane(&link.id))? {
            let sealed = None;
            repos.linked().keep_link(&LinkRow { sealed, ..link }, now)?;
        }
    }
    Ok(())
}
