//! What the service that keeps the videos has to say before an action.

use std::rc::Rc;

use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::videos::{BringInVideos, CheckVideos, StartVideo};
use openmind_core::cloud::CloudAccess;
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::video::{LONGEST, MOST_BYTES, UPLOAD_LASTS, fits, set_aside, watch_until};
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::{ServiceFault, Written};
use openmind_ports::videos::{NewUpload, VideoHost, VideoHosts};

use super::{WatchVideo, to_watch};
use crate::action::{Ask, Command, Query, Refusal, Said, Secrets, Stop};
use crate::actions::Input;
use crate::run::{read, require};

/// The account that keeps the videos.
pub(super) fn open(hosts: &dyn VideoHosts, secrets: &Secrets) -> Option<Rc<dyn VideoHost>> {
    CloudAccess::for_videos(&secrets.variables).map(|access| hosts.open(access))
}

fn opened(hosts: &dyn VideoHosts, ask: &Ask<'_>) -> Result<Rc<dyn VideoHost>, Stop> {
    let host = open(hosts, ask.secrets);
    Ok(host.ok_or(ProblemCode::NotSetUpHere)?)
}

fn silent(_: ServiceFault) -> Stop {
    ProblemCode::ServiceUnavailable.into()
}

/// What Stream answers when a film of this length does not fit any more.
const TOO_LARGE: u16 = 413;

fn no_room(left: Option<u64>) -> Stop {
    let mut refusal: Refusal = ProblemCode::NoRoomForVideo.into();
    let minutes = i64::try_from(left.unwrap_or(0)).unwrap_or(i64::MAX);
    let minutes = Param::Number(minutes);
    refusal.params.insert("minutes".to_owned(), minutes);
    refusal.into()
}

/// `None` for an action that needs nothing from there.
pub(crate) async fn said(
    hosts: &dyn VideoHosts,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == StartVideo::FACTS.path {
        let wanted: StartVideo = read(Input::Json(input))?;
        place(hosts, store, &wanted, ask).await.map(Some)
    } else if path == WatchVideo::FACTS.path {
        let wanted: WatchVideo = read(Input::Pairs(input))?;
        address(hosts, store, &wanted, ask).await.map(Some)
    } else if [CheckVideos::FACTS.path, BringInVideos::FACTS.path].contains(&path) {
        require(ask.actor, &super::office::manages())?;
        let all = opened(hosts, ask)?.all().await.map_err(silent)?;
        Ok(Some(Said::HostedVideos(all)))
    } else {
        Ok(None)
    }
}

/// What a change cannot say, because it would come too late: a place is made before.
async fn place(
    hosts: &dyn VideoHosts,
    store: &dyn Store,
    wanted: &StartVideo,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    require(ask.actor, &wanted.needs())?;
    if !(1..=MOST_BYTES).contains(&wanted.bytes) {
        return Err(Refusal::wrong("bytes").into());
    }
    let mut upload = None;
    look(store, &mut |repos| {
        let copy = super::office::checked_copy(&wanted.copy, repos)?;
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let title = copy.get(company.default_locale.as_str());
        upload = Some(NewUpload {
            name: title
                .map(|copy| copy.title.clone())
                .unwrap_or_default()
                .as_typed()
                .to_owned(),
            company: repos.company().id()?,
            bytes: wanted.bytes,
            longest: LONGEST,
            until: after(ask.now, UPLOAD_LASTS),
        });
        Ok(())
    })?;
    let mut upload: NewUpload = upload.ok_or(ProblemCode::NotSetUp)?;
    let host = opened(hosts, ask)?;
    let left = host.minutes_left().await.map_err(silent)?;
    if !fits(wanted.seconds, left) {
        return Err(no_room(left));
    }
    upload.longest = set_aside(wanted.seconds, left);
    match host.make_place(&upload).await {
        Written::Done(place) => Ok(Said::VideoPlace(place)),
        // Another upload can have taken the room meanwhile.
        Written::Not(fault) if fault.status == Some(TOO_LARGE) => Err(no_room(left)),
        Written::Maybe(fault) | Written::Not(fault) => Err(silent(fault)),
    }
}

async fn address(
    hosts: &dyn VideoHosts,
    store: &dyn Store,
    wanted: &WatchVideo,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    let mut found = None;
    look(store, &mut |repos| {
        found = Some(to_watch(&wanted.video_id, repos, ask)?);
        Ok(())
    })?;
    let row = found.ok_or(ProblemCode::NotFound)?;
    let player = row.player.ok_or(ProblemCode::WrongMoment)?;
    let host = opened(hosts, ask)?;
    let until = watch_until(row.seconds, ask.now);
    let pass = host.pass(&row.host_ref, until).await.map_err(silent)?;
    let url = Secret::new(format!("https://{player}/{}/iframe", pass.reveal()));
    Ok(Said::VideoAddress { url, until })
}

type Work<'a> = &'a mut dyn FnMut(&dyn Repos) -> Result<(), Stop>;

/// Reads, where what is read can also be refused.
pub(crate) fn look(store: &dyn Store, work: Work<'_>) -> Result<(), Stop> {
    let mut went = Ok(());
    store.look(&mut |repos| {
        went = work(repos);
        Ok(())
    })?;
    went
}
