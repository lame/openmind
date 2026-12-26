//! What opens the account of a connection. It is sealed for that row alone.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::sign_in::Token;
use openmind_core::id::{Connection, Id};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::linked::AppProvider;
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::linked::Renewed;
use openmind_ports::repos::Repos;
use openmind_ports::repos::linked::LinkRow;
use openmind_ports::service::Written;
use serde::{Deserialize, Serialize};

use super::catch_up::{Trouble, lane, revise};
use super::registration;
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

/// A key that opens the account now. A new one is saved before it is used, because a provider may
/// end the old one with it.
pub async fn open(outside: Outside<'_>, link: &mut LinkRow) -> Result<Secret, Trouble> {
    let root = &outside.secrets.root;
    let sealed = link.sealed.as_deref();
    let kept = sealed.and_then(|sealed| unseal(&link.id, sealed, root));
    let kept = kept.ok_or(Trouble::SignedOut)?;
    let soon = after(outside.clock.now(), SPARE);
    if kept.until.is_none_or(|until| until > soon) {
        return Ok(kept.access.0);
    }
    let lasting = kept.lasting.ok_or(Trouble::SignedOut)?.0;
    let provider = link.app.facts().provider;
    let ours = registration(provider, outside.secrets).ok_or(Trouble::NotRegistered)?;
    let renewed = outside.apps.sign_in(provider).renew(ours, &lasting).await;
    let mut renewed = renewed.map_err(Trouble::Service)?;
    renewed.lasting = renewed.lasting.or(Some(lasting));
    let mut random = [0; 24];
    outside.entropy.fill(&mut random);
    let sealed = seal(&link.id, &renewed, root, random)?;
    if !revise(outside, link, &|row| row.sealed = Some(sealed.clone()))? {
        return Err(Trouble::Replaced);
    }
    Ok(renewed.access.key)
}

/// Goes in the lane of the connection, behind what is under way there.
pub fn plan_to_give_back(
    row: &LinkRow,
    sealed: String,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let id = ask.new_id()?;
    let effect = NewEffect {
        once_key: format!("give-back:{id}"),
        id,
        effect: Effect::GiveBackAccess {
            connection: row.id.clone(),
            provider: row.app.facts().provider,
            sealed,
        },
        lane: lane(&row.id),
        merchant: None,
        run_after: ask.now,
        give_up_at: after(ask.now, GIVES_BACK_FOR),
    };
    repos.effects().add(&effect, ask.now)
}

/// `None` if there is nothing to give back any more, such as when the same account was connected
/// again meanwhile. Its new right would end too.
pub(crate) async fn give_back(
    outside: Outside<'_>,
    (id, provider): (&Id<Connection>, AppProvider),
    sealed: &str,
) -> Result<Option<Written<()>>, DbFault> {
    let mut is_used = false;
    outside.store.look(&mut |repos| {
        let gone = repos.linked().link(id)?;
        let is_same = |row: &LinkRow| {
            let account = gone.as_ref().map(|gone| &gone.account.id);
            row.app.facts().provider == provider && Some(&row.account.id) == account
        };
        is_used = repos.linked().links()?.iter().any(is_same);
        Ok(())
    })?;
    let kept = unseal(id, sealed, &outside.secrets.root);
    let Some(kept) = kept.filter(|_| !is_used) else {
        return Ok(None);
    };
    let key = kept.lasting.unwrap_or(kept.access).0;
    let given = outside.apps.sign_in(provider).give_back(&key).await;
    Ok(Some(given))
}
