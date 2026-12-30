//! Tells each server what it has not heard yet, one after the other. What it said yes to is settled.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::webhooks::PublicEvent;
use openmind_core::id::{Id, WebhookTarget};
use openmind_core::sign_in::after;
use openmind_core::site::CalledAddress;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{APP_LANE, Effect, NewEffect};
use openmind_ports::repos::webhooks::WebhookRow;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::Written;
use openmind_ports::websites::SignedCall;

use super::signature;
use crate::effects::Outside;

/// Then others get their turn.
const AT_ONCE: usize = 20;
/// Apps and other servers may wait for this one to end.
const LONGEST: SignedDuration = SignedDuration::from_secs(10);
/// After so long without a yes it is left alone, and the studio sees that.
const PATIENCE: SignedDuration = SignedDuration::from_hours(24);
/// The target is paused before. If it is not, because we were away for long, another one is planned.
const GIVE_UP: SignedDuration = SignedDuration::from_hours(48);

/// Plans to tell those who have not heard it all.
pub fn plan(outside: Outside<'_>) -> Result<(), DbFault> {
    let mut behind = false;
    outside.store.look(&mut |repos| {
        let newest = repos.events().newest()?;
        behind = repos
            .webhooks()
            .all()?
            .iter()
            .any(|row| row.paused_at.is_none() && row.sent_seq < newest);
        Ok(())
    })?;
    if !behind {
        return Ok(());
    }
    let now = outside.clock.now();
    outside.store.change(&mut |repos| {
        let newest = repos.events().newest()?;
        for row in repos.webhooks().all()? {
            if row.paused_at.is_none() && row.sent_seq < newest {
                plan_one(row, newest, repos, (outside.ids, now))?;
            }
        }
        Ok(Ending::Keep)
    })?;
    Ok(())
}

fn plan_one(
    row: WebhookRow,
    newest: i64,
    repos: &dyn Repos,
    (ids, now): (&dyn IdSource, Timestamp),
) -> Result<(), DbFault> {
    let news = repos.webhooks().events_after(row.sent_seq, &row.kinds, 1)?;
    if news.is_empty() {
        let sent_seq = newest;
        return repos.webhooks().keep(&WebhookRow { sent_seq, ..row });
    }
    let lane = format!("{APP_LANE}{}", row.id);
    if repos.effects().is_busy(&lane)? {
        // It reads on by itself. A second one would be due all the time, and wake us for nothing.
        return Ok(());
    }
    let column = "effect_id";
    let id = ids.next("eff").parse();
    let effect = NewEffect {
        id: id.map_err(|_| DbFault::Corrupt { column })?,
        once_key: format!("tell:{}:{}", row.id, now.as_millisecond()),
        lane,
        effect: Effect::TellServer(row.id),
        merchant: None,
        run_after: now,
        give_up_at: after(now, GIVE_UP),
    };
    repos.effects().add(&effect, now)
}

fn next(
    store: &dyn Store,
    target: &Id<WebhookTarget>,
) -> Result<Option<(WebhookRow, PublicEvent)>, DbFault> {
    let mut found = None;
    store.look(&mut |repos| {
        let mut all = repos.webhooks().all()?.into_iter();
        let row = all.find(|row| row.id == *target && row.paused_at.is_none());
        let Some(row) = row else {
            return Ok(());
        };
        let events = repos.webhooks().events_after(row.sent_seq, &row.kinds, 1)?;
        found = events.into_iter().next().map(|event| (row, event));
        Ok(())
    })?;
    Ok(found)
}

/// Keeps how it went, and says whether it is told more.
/// The server may have been removed, resumed or given a new secret meanwhile.
fn settle(
    outside: Outside<'_>,
    (target, seq): (&Id<WebhookTarget>, i64),
    is_told: bool,
) -> Result<bool, DbFault> {
    let now = outside.clock.now();
    let mut goes_on = false;
    outside.store.change(&mut |repos| {
        let mut all = repos.webhooks().all()?.into_iter();
        let Some(mut row) = all.find(|row| row.id == *target) else {
            return Ok(Ending::Keep);
        };
        if is_told {
            row.sent_seq = row.sent_seq.max(seq);
            row.last_ok_at = Some(now);
            row.failing_since = None;
        } else {
            let since = *row.failing_since.get_or_insert(now);
            if now.duration_since(since) >= PATIENCE {
                row.paused_at = Some(now);
            }
        }
        repos.webhooks().keep(&row)?;
        goes_on = row.paused_at.is_none();
        Ok(Ending::Keep)
    })?;
    Ok(goes_on)
}

/// Carries out [`Effect::TellServer`]. `None`: there is nothing to tell it any more.
pub async fn tell(
    outside: Outside<'_>,
    target: &Id<WebhookTarget>,
) -> Result<Option<Written<()>>, DbFault> {
    let begun = outside.clock.now();
    for _ in 0..AT_ONCE {
        if outside.clock.now().duration_since(begun) >= LONGEST {
            break;
        }
        let Some((row, event)) = next(outside.store, target)? else {
            return Ok(None);
        };
        let went = tell_one(outside, &row, &event).await?;
        if !settle(outside, (target, event.seq), went == Written::Done(()))? {
            return Ok(None);
        }
        // Whatever it says against it, it is asked again: it may be mended by then. When, is for us
        // to say.
        if let Written::Not(mut fault) | Written::Maybe(mut fault) = went {
            fault.retry_after = None;
            return Ok(Some(Written::Maybe(fault)));
        }
    }
    Ok(Some(Written::Done(())))
}

async fn tell_one(
    outside: Outside<'_>,
    row: &WebhookRow,
    event: &PublicEvent,
) -> Result<Written<()>, DbFault> {
    let address: Result<CalledAddress, _> = row.url.parse();
    let address = address.map_err(|_| DbFault::Corrupt { column: "url" })?;
    let body = serde_json::to_string(event).map_err(|_| DbFault::TooLarge)?;
    let signature = signature(&outside.secrets.root, row, &body, outside.clock.now());
    let news = SignedCall { body, signature };
    Ok(outside.websites.tell(&address, &news).await)
}
