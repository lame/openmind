//! The studio's videos: who sees which, and what staff do with them. The files are at Cloudflare
//! Stream, and go there straight from the browser.

pub mod asking;
pub mod following;
pub mod office;

use std::collections::BTreeSet;

use openmind_contract::problem::ProblemCode;
use openmind_contract::videos::{ComesWith, VideoAddress, VideoShown, Videos};
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, Video};
use openmind_core::pass::PassSource;
use openmind_core::video::{Shown, VideoState, Viewer};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::videos::VideoRow;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Facts, Query, Said, Stop};
pub use office::ListOfficeVideos;

/// Who asks, with what they have today. `None` for someone who has not signed in.
fn viewer(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<Viewer>, DbFault> {
    let Ok(person) = ask.person() else {
        return Ok(None);
    };
    let merchants = repos.books().merchants()?;
    let sold_as = repos.videos().products_of_passes(person)?;
    let mut has = BTreeSet::new();
    for pass in repos.passes().of(person)? {
        let mut sellers = merchants.iter();
        let seller = sellers.find(|one| one.id == pass.merchant);
        let today = seller.map(|one| one.zone.day(ask.now));
        // A member who took all visits of the month is still a member, so theirs are looked at below.
        let counts = pass.facts.source != PassSource::Membership
            && today.is_some_and(|today| pass.facts.is_good_on(today));
        if counts {
            has.extend(sold_as.get(&pass.facts.id).cloned());
        }
    }
    let memberships = repos.memberships().of(person)?.into_iter();
    let theirs = memberships.filter(|one| one.person == *person && one.state.gives());
    has.extend(theirs.map(|one| one.product));
    Ok(Some(Viewer {
        person: person.clone(),
        has,
    }))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListVideos {}

/// What a video can come with: all that is for sale now.
fn for_sale(repos: &dyn Repos) -> Result<Vec<ComesWith>, DbFault> {
    let products = repos.products().all()?.into_iter();
    let products = products.filter(|row| row.on_sale).map(|row| ComesWith {
        product_id: row.id,
        name: row
            .copy
            .into_iter()
            .map(|(tag, copy)| (tag, copy.name.into_typed()))
            .collect(),
    });
    Ok(products.collect())
}

fn shown(row: VideoRow, viewer: Option<&Viewer>, for_sale: &[ComesWith]) -> Option<VideoShown> {
    let may_watch = match row.access.shown_to(viewer) {
        Shown::ToWatch => true,
        Shown::Closed => false,
        Shown::No => return None,
    };
    let opens = |one: &&ComesWith| !may_watch && row.access.product_ids.contains(&one.product_id);
    Some(VideoShown {
        video_id: row.id,
        copy: row.copy,
        seconds: row.seconds,
        access: row.access.access,
        may_watch,
        comes_with: for_sale.iter().filter(opens).cloned().collect(),
    })
}

impl Query for ListVideos {
    type Answer = Videos;
    const FACTS: Facts = Facts {
        name: "list_videos",
        path: "/api/v1/videos",
        title: "Videos to watch",
        description: "The studio's videos that the caller can watch, and those that a membership or a pass would open. Someone who has not signed in sees only those for everyone.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Videos, Stop> {
        let viewer = viewer(repos, ask)?;
        let for_sale = for_sale(repos)?;
        let ready = repos.videos().all()?.into_iter();
        let ready = ready.filter(|row| row.state == VideoState::Ready);
        Ok(Videos {
            items: ready
                .filter_map(|row| shown(row, viewer.as_ref(), &for_sale))
                .collect(),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WatchVideo {
    pub video_id: Id<Video>,
}

impl Query for WatchVideo {
    type Answer = VideoAddress;
    const FACTS: Facts = Facts {
        name: "watch_video",
        path: "/api/v1/videos/watch",
        title: "Watch a video",
        description: "The address of a player that shows this one video to the caller for a while. Ask when they press play, and show it in a frame.",
        from: CalledFrom::StudioSites,
        // The address opens the video for whoever has it.
        scope: None,
    };

    fn example() -> Self {
        Self {
            video_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    /// Whether they may was decided before the address was asked for.
    fn run(&self, _repos: &dyn Repos, ask: &Ask<'_>) -> Result<VideoAddress, Stop> {
        let Some(Said::VideoAddress { url, until }) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        Ok(VideoAddress {
            url: openmind_contract::sign_in::Token(url.clone()),
            until: *until,
        })
    }
}

/// The video, if the caller may watch it now. Staff see each one.
fn to_watch(id: &Id<Video>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<VideoRow, Stop> {
    let row = repos.videos().get(id)?.ok_or(ProblemCode::NotFound)?;
    if row.state == VideoState::Archived {
        return Err(ProblemCode::NotFound.into());
    }
    if ask.actor.meets(&office::manages()).is_err() {
        let viewer = viewer(repos, ask)?;
        match (row.access.shown_to(viewer.as_ref()), &viewer) {
            (Shown::ToWatch, _) => {}
            (Shown::Closed | Shown::No, None) => return Err(ProblemCode::NeedsSignIn.into()),
            (Shown::Closed, Some(_)) => return Err(ProblemCode::NoUsablePass.into()),
            (Shown::No, Some(_)) => return Err(ProblemCode::NotFound.into()),
        }
    }
    if row.state != VideoState::Ready {
        return Err(ProblemCode::WrongMoment.into());
    }
    Ok(row)
}
