//! Sees a new video through until it is ready, and takes one away at the service that keeps it.

use jiff::Timestamp;
use openmind_core::access::{Actor, OwnWork};
use openmind_core::id::{Id, Video};
use openmind_core::video::{VideoState, look_again};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Effect;
use openmind_ports::repos::videos::VideoRow;
use openmind_ports::repos::{DomainEvent, Ending, Repos};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_ports::videos::{HostedState, HostedVideo, VideoHost};

use super::asking::open;
use crate::action::Ask;
use crate::checkout::follow::{own_ask, plan};
use crate::effects::Outside;

pub(super) fn lane(video: &Id<Video>) -> String {
    format!("video:{video}")
}

/// Asks how it is doing, at this time.
pub(super) fn follow_at(
    video: &Id<Video>,
    (asked, at): (u32, Timestamp),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = Effect::FollowVideo {
        video: video.clone(),
        asked,
    };
    let once = format!("follow_video:{video}:{asked}");
    plan(effect, (once, lane(video)), at, (repos, ask))
}

/// The row as the service sees it now.
pub(super) fn as_seen(row: &VideoRow, seen: &HostedVideo) -> VideoRow {
    VideoRow {
        state: match seen.state {
            HostedState::Waiting => VideoState::Uploading,
            HostedState::Working => VideoState::Processing,
            HostedState::Ready => VideoState::Ready,
            HostedState::Failed => VideoState::Failed,
        },
        percent: seen.percent.min(100),
        seconds: seen.seconds.or(row.seconds),
        player: seen.player.clone().or_else(|| row.player.clone()),
        ..row.clone()
    }
}

/// Keeps what is new of it.
pub(super) fn note(
    before: &VideoRow,
    now: &VideoRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if before == now {
        return Ok(());
    }
    repos.videos().note_state(now)?;
    let video = now.id.clone();
    repos
        .events()
        .add(&DomainEvent::VideoChanged { video }, ask.actor, ask.now)
}

/// Nothing can be asked without an account, so a person has to set it up.
fn not_set_up() -> ServiceFault {
    ServiceFault {
        service: Service::CloudflareStream,
        step: Step("stream.look"),
        kind: FaultKind::SignIn,
        status: None,
        code: None,
        retry_after: None,
    }
}

/// `None`: it is not there any more, because the time for the upload ran out.
async fn seen(host: &dyn VideoHost, row: &VideoRow) -> Result<Option<HostedVideo>, Written<()>> {
    let seen = match host.look(&row.host_ref).await {
        Ok(seen) => seen,
        Err(fault) if fault.kind == FaultKind::NotFound => return Ok(None),
        Err(fault) => return Err(Written::Not(fault)),
    };
    if !seen.is_locked {
        let locked = host.lock(&row.host_ref).await;
        if locked != Written::Done(()) {
            return Err(locked);
        }
    }
    Ok(Some(seen))
}

fn row(outside: Outside<'_>, video: &Id<Video>) -> Result<Option<VideoRow>, DbFault> {
    let mut row = None;
    outside.store.look(&mut |repos| {
        row = repos.videos().get(video)?;
        Ok(())
    })?;
    Ok(row)
}

/// `None` when there is nothing to do any more.
pub(crate) async fn follow(
    outside: Outside<'_>,
    video: &Id<Video>,
    asked: u32,
) -> Result<Option<Written<()>>, DbFault> {
    let is_kept = |row: &VideoRow| row.state != VideoState::Archived;
    let Some(before) = row(outside, video)?.filter(is_kept) else {
        return Ok(None);
    };
    let Some(host) = open(outside.videos, outside.secrets) else {
        return Ok(Some(Written::Not(not_set_up())));
    };
    let seen = match seen(&*host, &before).await {
        Ok(seen) => seen,
        Err(written) => return Ok(Some(written)),
    };
    outside.store.change(&mut |repos| {
        let ask = Ask {
            actor: &Actor::Job(OwnWork::TendOnline),
            ..own_ask(outside)
        };
        // Someone may have taken it away meanwhile.
        let Some(before) = repos.videos().get(video)?.filter(is_kept) else {
            return Ok(Ending::Keep);
        };
        let mut now = match &seen {
            Some(seen) => as_seen(&before, seen),
            None => VideoRow {
                state: VideoState::Failed,
                ..before.clone()
            },
        };
        if now.state.is_on_its_way() {
            match look_again(asked, now.created_at, ask.now) {
                Some(at) => follow_at(video, (asked.saturating_add(1), at), repos, &ask)?,
                None => now.state = VideoState::Failed,
            }
        }
        note(&before, &now, repos, &ask)?;
        Ok(Ending::Keep)
    })?;
    Ok(Some(Written::Done(())))
}

pub(crate) async fn remove(
    outside: Outside<'_>,
    video: &Id<Video>,
) -> Result<Option<Written<()>>, DbFault> {
    let Some(row) = row(outside, video)? else {
        return Ok(None);
    };
    if row.state != VideoState::Archived {
        return Ok(None);
    }
    let Some(host) = open(outside.videos, outside.secrets) else {
        return Ok(Some(Written::Not(not_set_up())));
    };
    Ok(Some(host.remove(&row.host_ref).await))
}
