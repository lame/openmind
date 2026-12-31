//! What staff do with the studio's videos.

use std::collections::{BTreeMap, BTreeSet};

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_contract::videos::{
    BringInVideos, ChangeVideo, CheckVideos, NamedPerson, OfficeVideos, RemoveVideo,
    SetUsualAccess, StartVideo, VideoCopy, VideoInfo, VideoStarted, VideosBroughtIn,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::cloud::CloudAccess;
use openmind_core::id::{Id, Product, Video};
use openmind_core::product::ProductKind;
use openmind_core::sign_in::after;
use openmind_core::video::{
    Access, MOST_PEOPLE, MOST_PRODUCTS, UPLOAD_LASTS, VideoAccess, VideoState,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Effect;
use openmind_ports::repos::videos::VideoRow;
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use openmind_ports::videos::{HostedState, HostedVideo};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::following::{as_seen, follow_at, lane, note};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Said, Stop};
use crate::checkout::follow::plan;
use crate::form::Form;

const LONGEST_TITLE: usize = 120;
const LONGEST_DESCRIPTION: usize = 2_000;

/// One list for the whole company, as with all that it sells.
pub(super) fn manages() -> Need {
    Need::Can(Permission::OfferEdit, Scope::Company)
}

pub(super) fn checked_copy(
    typed: &BTreeMap<String, VideoCopy>,
    repos: &dyn Repos,
) -> Result<BTreeMap<String, VideoCopy>, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    form.languages("copy", typed, &company.default_locale);
    let mut copy = BTreeMap::new();
    for (language, words) in typed {
        let words = VideoCopy {
            title: form.text("copy.title", &words.title, LONGEST_TITLE),
            description: form.lines("copy.description", &words.description, LONGEST_DESCRIPTION),
        };
        copy.insert(language.clone(), words);
    }
    form.finish()?;
    Ok(copy)
}

/// Whether having it can mean that someone comes here now.
fn opens_videos(kind: ProductKind) -> bool {
    kind.has_coverage() || kind == ProductKind::Course
}

fn checked_access(
    access: &VideoAccess,
    before: &VideoAccess,
    repos: &dyn Repos,
) -> Result<VideoAccess, Stop> {
    let mut form = Form::default();
    let sold: BTreeSet<Id<Product>> = repos
        .products()
        .all()?
        .into_iter()
        .filter(|row| opens_videos(row.terms.kind()))
        .map(|row| row.id)
        .collect();
    let is_known = |one: &Id<Product>| sold.contains(one) || before.product_ids.contains(one);
    let few = access.product_ids.len() <= MOST_PRODUCTS;
    form.check(
        "product_ids",
        few && access.product_ids.iter().all(is_known),
    );
    form.check("person_ids", access.person_ids.len() <= MOST_PEOPLE);
    for person in access.person_ids.iter().take(MOST_PEOPLE) {
        let kept = before.person_ids.contains(person);
        form.check("person_ids", kept || repos.people().is_active(person)?);
    }
    form.finish()?;
    if access.access == Access::Everyone {
        // Nobody is left who would have to be chosen.
        return Ok(VideoAccess {
            access: Access::Everyone,
            ..VideoAccess::nobody()
        });
    }
    Ok(access.clone())
}

fn kept(id: &Id<Video>, repos: &dyn Repos) -> Result<VideoRow, Stop> {
    let row = repos.videos().get(id)?;
    let row = row.filter(|row| row.state != VideoState::Archived);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

fn usual(repos: &dyn Repos) -> Result<VideoAccess, DbFault> {
    Ok(repos.videos().usual()?.unwrap_or_else(VideoAccess::nobody))
}

fn happened(id: &Id<Video>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::VideoChanged { video: id.clone() };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOfficeVideos {}

fn info(row: VideoRow, repos: &dyn Repos) -> Result<VideoInfo, DbFault> {
    let mut people = Vec::new();
    for person in &row.access.person_ids {
        if let Some(name) = repos.people().name(person)? {
            people.push(NamedPerson {
                person_id: person.clone(),
                name: format!("{} {}", name.given, name.family).trim().to_owned(),
            });
        }
    }
    Ok(VideoInfo {
        video_id: row.id,
        copy: row.copy,
        state: row.state,
        percent: row.percent,
        seconds: row.seconds,
        access: row.access,
        people,
        created_at: row.created_at,
        version: row.version,
    })
}

impl Query for ListOfficeVideos {
    type Answer = OfficeVideos;
    const FACTS: Facts = Facts {
        name: "list_office_videos",
        path: "/api/v1/videos/office",
        title: "All videos of the studio",
        description: "Every video with who may watch it and how far it has got, also those that are not ready, and what a new one begins with.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OfficeVideos, Stop> {
        let rows = repos.videos().all()?.into_iter();
        let items: Result<_, DbFault> = rows.map(|row| info(row, repos)).collect();
        Ok(OfficeVideos {
            is_set_up: CloudAccess::for_videos(&ask.secrets.variables).is_some(),
            items: items?,
            usual: usual(repos)?,
        })
    }
}

fn example_copy() -> BTreeMap<String, VideoCopy> {
    let copy = VideoCopy {
        title: "A slow morning".to_owned(),
        description: "Twenty minutes on the floor. Bring a blanket.".to_owned(),
    };
    BTreeMap::from([("en".to_owned(), copy)])
}

impl Command for StartVideo {
    type Done = VideoStarted;
    const FACTS: Facts = Facts {
        name: "start_video",
        path: "/api/v1/videos/start",
        title: "Add a video",
        description: "Makes a place for one file, and answers where to send it in pieces, by the tus protocol. It can be watched once it is ready, by those who may watch any new video.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            copy: example_copy(),
            bytes: 400_000_000,
            seconds: Some(1_200),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<VideoStarted, Stop> {
        let copy = checked_copy(&self.copy, repos)?;
        let Some(Said::VideoPlace(place)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        let row = VideoRow {
            id: ask.new_id()?,
            host_ref: place.host_ref.clone(),
            player: None,
            copy,
            state: VideoState::Uploading,
            percent: 0,
            seconds: None,
            access: usual(repos)?,
            created_at: ask.now,
            version: 1,
        };
        repos.videos().add(&row)?;
        follow_at(&row.id, (0, ask.now), repos, ask)?;
        happened(&row.id, repos, ask)?;
        Ok(VideoStarted {
            video_id: row.id,
            upload_url: Token(place.address.clone()),
            until: after(ask.now, UPLOAD_LASTS),
        })
    }
}

fn hosted<'a>(ask: &Ask<'a>) -> Result<&'a [HostedVideo], Stop> {
    match ask.outside {
        Some(Said::HostedVideos(all)) => Ok(all),
        _ => Err(ProblemCode::ServiceUnavailable.into()),
    }
}

impl Command for CheckVideos {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "check_videos",
        path: "/api/v1/videos/check",
        title: "See how new videos are doing",
        description: "Asks the service that keeps the videos how far those have got that are not ready yet. Without it, they are looked at every few minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let hosted = hosted(ask)?;
        for row in repos.videos().all()? {
            let mut all = hosted.iter();
            let seen = all.find(|one| one.host_ref == row.host_ref);
            // Whether one is locked is looked at in its own time, and only then is it said to be ready.
            let seen = seen.filter(|seen| row.state.is_on_its_way() && seen.is_locked);
            if let Some(seen) = seen {
                note(&row, &as_seen(&row, seen), repos, ask)?;
            }
        }
        Ok(Done {})
    }
}

impl Command for ChangeVideo {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_video",
        path: "/api/v1/videos/change",
        title: "Change a video",
        description: "Replaces its title and description in each language, and who may watch it. Someone who is watching now can finish.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            video_id: Id::example(1),
            copy: example_copy(),
            access: VideoAccess::nobody(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let before = kept(&self.video_id, repos)?;
        let row = VideoRow {
            copy: checked_copy(&self.copy, repos)?,
            access: checked_access(&self.access, &before.access, repos)?,
            version: self.version,
            ..before
        };
        if repos.videos().change(&row)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        happened(&row.id, repos, ask)
    }
}

impl Command for SetUsualAccess {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_usual_video_access",
        path: "/api/v1/videos/usual",
        title: "Choose who may watch new videos",
        description: "What each new video begins with. Videos that are there stay as they are.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            access: Access::Chosen,
            product_ids: Vec::new(),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let access = VideoAccess {
            access: self.access,
            product_ids: self.product_ids.clone(),
            person_ids: Vec::new(),
        };
        let access = checked_access(&access, &usual(repos)?, repos)?;
        repos.videos().set_usual(&access)?;
        repos
            .events()
            .add(&DomainEvent::VideosChanged, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// A title for a video that came without one that fits.
fn title_of(seen: &HostedVideo) -> String {
    let plain = seen.name.chars().filter(|letter| !letter.is_control());
    let title: String = plain.take(LONGEST_TITLE).collect();
    match title.trim() {
        "" => seen.host_ref.clone(),
        title => title.to_owned(),
    }
}

impl Command for BringInVideos {
    type Done = VideosBroughtIn;
    const FACTS: Facts = Facts {
        name: "bring_in_videos",
        path: "/api/v1/videos/bring-in",
        title: "Take over the videos at Cloudflare",
        description: "Adds the videos that the account had before Openmind, each for nobody until someone says who may watch. From then on they play only through Openmind, so a page that showed one with a plain address shows it no longer.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<VideosBroughtIn, Stop> {
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let known: BTreeSet<_> = repos.videos().host_refs()?.into_iter().collect();
        let mut count = 0_u32;
        let ours = repos.company().id()?;
        // One that names a company is of an Openmind, and that may be another one than this. One of
        // ours can be missing here after a backup was restored.
        let new = hosted(ask)?.iter().filter(|one| {
            let may = one.company.as_ref().is_none_or(|company| *company == ours);
            may && one.state != HostedState::Waiting && !known.contains(&one.host_ref)
        });
        for seen in new {
            let copy = VideoCopy {
                title: title_of(seen),
                description: String::new(),
            };
            let row = VideoRow {
                id: ask.new_id()?,
                host_ref: seen.host_ref.clone(),
                player: None,
                copy: BTreeMap::from([(company.default_locale.as_str().to_owned(), copy)]),
                state: VideoState::Processing,
                percent: 0,
                seconds: None,
                access: VideoAccess::nobody(),
                created_at: seen.created_at.min(ask.now),
                version: 1,
            };
            repos.videos().add(&as_seen(&row, seen))?;
            follow_at(&row.id, (0, ask.now), repos, ask)?;
            count = count.saturating_add(1);
        }
        repos
            .events()
            .add(&DomainEvent::VideosChanged, ask.actor, ask.now)?;
        Ok(VideosBroughtIn { count })
    }
}

impl Command for RemoveVideo {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_video",
        path: "/api/v1/videos/remove",
        title: "Delete a video",
        description: "Takes a video away for everyone, and deletes the file at Cloudflare for good.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            video_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = VideoRow {
            state: VideoState::Archived,
            ..kept(&self.video_id, repos)?
        };
        repos.videos().note_state(&row)?;
        let effect = Effect::RemoveVideo(row.id.clone());
        let once = format!("remove_video:{}", row.id);
        plan(effect, (once, lane(&row.id)), ask.now, (repos, ask))?;
        happened(&row.id, repos, ask)
    }
}
