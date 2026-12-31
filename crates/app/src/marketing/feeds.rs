//! What a channel posted, on the studio's own website. A visitor's browser asks only us, so the
//! network learns nothing about them.

use openmind_contract::feeds::{
    ChangeFeed, CreateFeed, FeedChoice, FeedChoices, FeedCreated, FeedInfo, FeedLayout, FeedPost,
    FeedShown, Feeds, HideFeedPost, RemoveFeed,
};
use openmind_contract::marketing::PostBody;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::feed::{MOST_SHOWN, has_hashtag, read_hashtag};
use openmind_core::id::{Id, MediaItem, SocialFeed};
use openmind_core::social::{PeopleShown, PostKind};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::feeds::FeedRow;
use openmind_ports::repos::marketing::{ChannelRow, Kept, PostRow};
use openmind_ports::repos::media::{FileRow, MediaRow};
use openmind_ports::repos::{DomainEvent, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::media::info;
use super::{about_channel, about_feed, channel, kept, makes, may};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::actions::Failed;
use crate::form::{Form, LONGEST_NAME};
use crate::run::failed;

/// What a website asks for.
pub const ADDRESS: &str = "/api/v1/public/feeds/show";
/// Its pictures. They are no JSON, so this is no action.
pub const PICTURE_ADDRESS: &str = "/api/v1/public/feeds/picture";
/// Among so many of the newest posts it looks for those it shows.
const LOOKS_AT: u16 = 200;
/// Staff also see so many of those that would move up if they hid one.
const SPARE: usize = 12;

fn note(feed: Id<SocialFeed>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::FeedChanged { feed };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// A feed of a channel that is still there.
fn find(id: &Id<SocialFeed>, repos: &dyn Repos) -> Result<(FeedRow, ChannelRow), Stop> {
    let row = repos.feeds().get(id)?.ok_or(ProblemCode::NotFound)?;
    let mut channels = repos.marketing().channels()?.into_iter();
    let channel = channels
        .find(|channel| channel.id == row.channel && channel.kept == Kept::Yes)
        .ok_or(ProblemCode::NotFound)?;
    Ok((row, channel))
}

/// The same, for someone who may change it.
fn own(id: &Id<SocialFeed>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FeedRow, Stop> {
    let (row, _) = find(id, repos)?;
    channel(&row.channel, Permission::MarketingEdit, repos, ask)?;
    Ok(row)
}

struct Settings {
    name: String,
    hashtag: Option<String>,
}

fn read(name: &str, hashtag: Option<&str>, most: u8) -> Result<Settings, Stop> {
    let mut form = Form::default();
    let name = form.text("name", name, LONGEST_NAME);
    let typed = hashtag.filter(|typed| !typed.trim().is_empty());
    let hashtag = typed.and_then(read_hashtag);
    form.check("hashtag", typed.is_some() == hashtag.is_some());
    form.check("most", (1..=MOST_SHOWN).contains(&most));
    form.finish()?;
    Ok(Settings { name, hashtag })
}

/// A post with the picture that stands for it.
struct Shown {
    post: PostRow,
    picture: MediaRow,
}

impl Shown {
    fn info(self, feed: &FeedRow, channel: &ChannelRow, ask: &Ask<'_>) -> FeedPost {
        let Self { post, picture } = self;
        let (origin, media) = (ask.origin, &picture.id);
        FeedPost {
            picture: format!(
                "{origin}{PICTURE_ADDRESS}?feed_id={}&media_id={media}",
                feed.id
            ),
            media: u32::try_from(post.body.media.len()).unwrap_or(u32::MAX),
            text: post.body.text,
            link: post.link.or_else(|| channel.link.clone()),
            posted_at: post.published_at.unwrap_or(ask.now),
            post_id: post.id,
            alt_text: picture.alt_text,
        }
    }
}

/// The first picture that may be shown. Its bytes are gone once it was removed, and someone in it
/// may have changed their mind since.
fn picture(post: &PostRow, repos: &dyn Repos) -> Result<Option<MediaRow>, DbFault> {
    for id in &post.body.media {
        let row = repos.media().get(id)?;
        let fits = |row: &MediaRow| {
            row.kept == Kept::Yes
                && row.file.clip.is_none()
                && row.people != PeopleShown::NotAskedYet
        };
        if let Some(row) = row.filter(fits) {
            return Ok(Some(row));
        }
    }
    Ok(None)
}

fn belongs(post: &PostRow, feed: &FeedRow) -> bool {
    // A story is gone from the network after a day.
    post.kind != PostKind::Story
        && feed.hashtag.as_deref().is_none_or(|hashtag| {
            let PostBody {
                text,
                first_comment,
                ..
            } = &post.body;
            has_hashtag(text, hashtag) || has_hashtag(first_comment, hashtag)
        })
}

/// The newest posts of a feed, each with whether it is hidden, until `room` are not.
fn posts(feed: &FeedRow, room: usize, repos: &dyn Repos) -> Result<Vec<(Shown, bool)>, DbFault> {
    let hidden = repos.feeds().hidden(&feed.id)?;
    let mut posts = Vec::new();
    let mut left = room;
    for post in repos.posts().published(&feed.channel, LOOKS_AT)? {
        if left == 0 {
            break;
        }
        if !belongs(&post, feed) {
            continue;
        }
        if let Some(picture) = picture(&post, repos)? {
            let is_hidden = hidden.contains(&post.id);
            left = left.saturating_sub(usize::from(!is_hidden));
            posts.push((Shown { post, picture }, is_hidden));
        }
    }
    Ok(posts)
}

/// What visitors see.
fn visible(feed: &FeedRow, repos: &dyn Repos) -> Result<Vec<Shown>, DbFault> {
    let all = posts(feed, usize::from(feed.most), repos)?.into_iter();
    Ok(all
        .filter_map(|(one, is_hidden)| (!is_hidden).then_some(one))
        .collect())
}

/// The file of a picture, if the feed shows it now. The small copy, if there is one.
pub fn find_picture(
    store: &dyn Store,
    ask: &Ask<'_>,
    (feed_id, media_id): (&str, &str),
) -> Result<FileRow, Failed> {
    let found = || {
        let feed = feed_id.parse().map_err(|_| ProblemCode::NotFound)?;
        let media: Id<MediaItem> = media_id.parse().map_err(|_| ProblemCode::NotFound)?;
        let mut found = Err(DbFault::Unavailable.into());
        store.look(&mut |repos| {
            found = shown_file(&feed, &media, repos);
            Ok(())
        })?;
        found
    };
    found().map_err(|stop: Stop| failed(stop, ask))
}

fn shown_file(
    feed: &Id<SocialFeed>,
    media: &Id<MediaItem>,
    repos: &dyn Repos,
) -> Result<FileRow, Stop> {
    let (feed, _) = find(feed, repos)?;
    let mut shown = visible(&feed, repos)?.into_iter();
    let one = shown.find(|one| one.picture.id == *media);
    let picture = one.ok_or(ProblemCode::NotFound)?.picture;
    Ok(repos.media().small(media)?.unwrap_or(picture.file))
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShowFeed {
    pub feed_id: Id<SocialFeed>,
}

impl Query for ShowFeed {
    type Answer = FeedShown;
    const FACTS: Facts = Facts {
        name: "show_feed",
        path: ADDRESS,
        title: "Posts for a website",
        description: "The newest posts of a feed with their pictures, for the studio's own website.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {
            feed_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FeedShown, Stop> {
        let (feed, channel) = find(&self.feed_id, repos)?;
        let shown = visible(&feed, repos)?.into_iter();
        Ok(FeedShown {
            items: shown.map(|one| one.info(&feed, &channel, ask)).collect(),
            network: channel.network,
            layout: feed.layout,
            link: channel.link,
            channel: channel.name,
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFeeds {}

impl Query for ListFeeds {
    type Answer = Feeds;
    const FACTS: Facts = Facts {
        name: "list_feeds",
        path: "/api/v1/marketing/feeds",
        title: "Feeds for websites",
        description: "The feeds that show posts of a channel on the studio's own website.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Feeds, Stop> {
        let channels = repos.marketing().channels()?;
        let is_own = |row: &FeedRow| {
            channels.iter().any(|channel| {
                channel.id == row.channel
                    && channel.kept == Kept::Yes
                    && may(Permission::MarketingEdit, channel, ask)
            })
        };
        let rows = repos.feeds().list()?.into_iter().filter(is_own);
        let items = rows.map(|row| FeedInfo {
            feed_id: row.id,
            channel_id: row.channel,
            name: row.name,
            hashtag: row.hashtag,
            most: row.most,
            layout: row.layout,
            version: row.version,
        });
        Ok(Feeds {
            items: items.collect(),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFeedPosts {
    pub feed_id: Id<SocialFeed>,
}

impl Query for ListFeedPosts {
    type Answer = FeedChoices;
    const FACTS: Facts = Facts {
        name: "list_feed_posts",
        path: "/api/v1/marketing/feeds/posts",
        title: "Posts that a feed can show",
        description: "The posts a feed can show, the newest first, also those that are hidden and some more than it has room for.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            feed_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_feed(&self.feed_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FeedChoices, Stop> {
        let feed = own(&self.feed_id, repos, ask)?;
        let (_, channel) = find(&feed.id, repos)?;
        let room = usize::from(feed.most).saturating_add(SPARE);
        let all = posts(&feed, room, repos)?.into_iter();
        let items = all.map(|(one, hidden)| FeedChoice {
            hidden,
            medium: info(one.picture.clone()),
            post: one.info(&feed, &channel, ask),
        });
        Ok(FeedChoices {
            items: items.collect(),
        })
    }
}

impl Command for CreateFeed {
    type Done = FeedCreated;
    const FACTS: Facts = Facts {
        name: "create_feed",
        path: "/api/v1/marketing/feeds/create",
        title: "Make a feed for a website",
        description: "Makes a feed of what was posted to a channel. Nobody sees it before it is put on a website.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            channel_id: Id::example(1),
            name: "Home page".to_owned(),
            hashtag: Some("prenatalyoga".to_owned()),
            most: 9,
            layout: FeedLayout::Grid,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_channel(&self.channel_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FeedCreated, Stop> {
        let channel = channel(&self.channel_id, Permission::MarketingEdit, repos, ask)?;
        let Settings { name, hashtag } = read(&self.name, self.hashtag.as_deref(), self.most)?;
        let row = FeedRow {
            id: ask.new_id()?,
            channel: channel.id,
            name,
            hashtag,
            most: self.most,
            layout: self.layout,
            version: 1,
        };
        repos.feeds().add(&row)?;
        note(row.id.clone(), repos, ask)?;
        Ok(FeedCreated { feed_id: row.id })
    }
}

impl Command for ChangeFeed {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_feed",
        path: "/api/v1/marketing/feeds/change",
        title: "Change a feed",
        description: "Changes what a feed shows and how. Websites that have it follow within minutes.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            feed_id: Id::example(1),
            name: "Home page".to_owned(),
            hashtag: None,
            most: 6,
            layout: FeedLayout::Row,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_feed(&self.feed_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = own(&self.feed_id, repos, ask)?;
        let Settings { name, hashtag } = read(&self.name, self.hashtag.as_deref(), self.most)?;
        let row = FeedRow {
            name,
            hashtag,
            most: self.most,
            layout: self.layout,
            version: self.version,
            ..row
        };
        kept(repos.feeds().change(&row)?)?;
        note(row.id, repos, ask)
    }
}

impl Command for HideFeedPost {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "hide_feed_post",
        path: "/api/v1/marketing/feeds/hide",
        title: "Hide a post in a feed",
        description: "Leaves one post out of a feed, or shows it again. The post stays at the network.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            feed_id: Id::example(1),
            post_id: Id::example(1),
            hidden: true,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_feed(&self.feed_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let feed = own(&self.feed_id, repos, ask)?;
        let post = repos.posts().get(&self.post_id)?;
        let post = post.filter(|post| post.channel == feed.channel);
        let post = post.ok_or(ProblemCode::NotFound)?;
        if self.hidden {
            repos.feeds().hide(&feed.id, &post.id)?;
        } else {
            repos.feeds().show_again(&feed.id, &post.id)?;
        }
        note(feed.id, repos, ask)
    }
}

impl Command for RemoveFeed {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_feed",
        path: "/api/v1/marketing/feeds/remove",
        title: "Remove a feed",
        description: "Removes a feed for good. A website that still asks for it shows what it has in its place.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            feed_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_feed(&self.feed_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let feed = own(&self.feed_id, repos, ask)?;
        repos.feeds().remove(&feed.id)?;
        note(feed.id, repos, ask)
    }
}
