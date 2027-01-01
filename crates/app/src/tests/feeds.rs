//! What was posted, on the studio's own website.

use futures_util::FutureExt as _;
use openmind_contract::feeds::{
    ChangeFeed, CreateFeed, FeedChoices, FeedCreated, FeedInfo, FeedShown, Feeds, HideFeedPost,
    RemoveFeed,
};
use openmind_contract::marketing::{ArchiveChannel, ChangePost, MarkPosted, PostBody, PostInfo};
use openmind_contract::media::{ChangeMedia, MediaInfo, RemoveMedia};
use openmind_core::access::ApiScope;
use openmind_core::id::{Channel, MediaItem, SocialFeed, SocialPost};
use openmind_core::social::{Network, PeopleShown, PostKind};
use openmind_ports::files::Files;
use openmind_ports::repos::Store;
use openmind_testkit::files::{CLIP, MemoryFiles};

use super::marketing::{at, hub};
use super::media::{picture, sized};
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::marketing::feeds::{ListFeedPosts, ListFeeds, ShowFeed, find_picture};
use crate::marketing::small;

const VISITOR: Actor = Actor::Visitor;

struct Site {
    office: Office,
    files: MemoryFiles,
    channel: Id<Channel>,
}

impl Site {
    fn open() -> Self {
        let office = hub();
        let channel = office.channel(Network::Instagram, None);
        let files = MemoryFiles::default();
        Self {
            office,
            files,
            channel,
        }
    }

    fn picture(&self, shade: u8) -> MediaInfo {
        let made = self.office.send(&self.files, BO, "Shade", &picture(shade));
        let made: MediaInfo = read(made);
        let described = self.office.describe(&made, "A room", PeopleShown::Agreed);
        assert!(described.is_ok());
        made
    }

    /// Posts by hand, a minute after the one before.
    fn post(&mut self, text: &str, media: &[&MediaInfo], link: Option<&str>) -> Id<SocialPost> {
        self.office.now = self
            .office
            .now
            .checked_add(jiff::SignedDuration::from_mins(1))
            .unwrap();
        let draft = self.office.draft(&self.channel);
        let change = ChangePost {
            post_id: draft.post_id,
            kind: PostKind::Image,
            body: PostBody {
                text: text.to_owned().into(),
                media: media.iter().map(|one| one.media_id.clone()).collect(),
                ..PostBody::default()
            },
            version: draft.version,
            ..ChangePost::example()
        };
        let post: PostInfo = read(self.office.act(BO, &change));
        let when = "2027-01-07T15:00:00Z";
        let post: PostInfo = read(self.office.approve(ANA, &post, Some(at(when))));
        let posted = MarkPosted {
            post_id: post.post_id.clone(),
            link: link.map(Into::into),
            version: post.version,
        };
        assert!(self.office.act(BO, &posted).is_ok());
        post.post_id
    }

    fn feed(&self, most: u8, hashtag: Option<&str>) -> Id<SocialFeed> {
        let create = CreateFeed {
            channel_id: self.channel.clone(),
            most: most.into(),
            hashtag: hashtag.map(Into::into),
            ..CreateFeed::example()
        };
        read::<FeedCreated>(self.office.act(BO, &create)).feed_id
    }

    fn ask<Q: Query>(&self, actor: &Actor, feed: &Id<SocialFeed>) -> Outcome {
        let input = format!("feed_id={feed}");
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        let store = &self.office.studio.store;
        answer::<Q>(store, &self.office.studio.ask(actor), sent)
    }

    fn shown(&self, feed: &Id<SocialFeed>) -> Vec<Id<SocialPost>> {
        let shown: FeedShown = read(self.ask::<ShowFeed>(&VISITOR, feed));
        shown.items.into_iter().map(|post| post.post_id).collect()
    }

    fn loads(&self, feed: &Id<SocialFeed>, media: &Id<MediaItem>) -> bool {
        let ask = self.office.studio.ask(&VISITOR);
        let which = (feed.as_str(), media.as_str());
        find_picture(&self.office.studio.store, &ask, which).is_ok()
    }

    fn small(&self, media: &MediaInfo, bytes: &[u8]) -> Outcome {
        self.small_by(&self.office.person(BO), media, bytes)
    }

    fn small_by(&self, actor: &Actor, media: &MediaInfo, bytes: &[u8]) -> Outcome {
        let ask = self.office.studio.ask(actor);
        let kept: (&dyn Store, &dyn Files) = (&self.office.studio.store, &self.files);
        let sent = small::upload(kept, &ask, media.media_id.as_str(), bytes);
        sent.now_or_never().unwrap()
    }

    fn hide(&self, feed: &Id<SocialFeed>, post: &Id<SocialPost>, hidden: bool) -> Outcome {
        let hide = HideFeedPost {
            feed_id: feed.clone(),
            post_id: post.clone(),
            hidden,
        };
        self.office.act(BO, &hide)
    }
}

#[test]
fn a_visitor_sees_the_newest_posts_and_their_pictures() {
    let mut site = Site::open();
    let [one, two] = [1, 2].map(|shade| site.picture(shade));
    let first = site.post("First", &[&one], Some("https://www.instagram.com/p/1"));
    let second = site.post("Second", &[&two], None);
    let feed = site.feed(9, None);
    let shown: FeedShown = read(site.ask::<ShowFeed>(&VISITOR, &feed));
    let ids: Vec<_> = shown
        .items
        .iter()
        .map(|post| post.post_id.clone())
        .collect();
    assert_eq!(ids, [second, first.clone()]);
    let [newest, oldest] = &shown.items[..] else {
        panic!("two posts");
    };
    assert_eq!(
        oldest.link.as_deref(),
        Some("https://www.instagram.com/p/1")
    );
    assert_eq!(newest.link, shown.link, "without its own, the page's");
    assert_eq!((oldest.alt_text.as_str(), oldest.media), ("A room", 1));
    let ending = format!("/picture?feed_id={feed}&media_id={}", one.media_id);
    assert!(oldest.picture.ends_with(&ending), "{}", oldest.picture);
    assert!(site.loads(&feed, &one.media_id));
    let small = site.feed(1, None);
    assert_eq!(site.shown(&small).len(), 1);
    assert!(!site.loads(&small, &one.media_id), "it is not shown there");
}

#[test]
fn a_website_gets_the_small_copy_which_goes_with_the_picture() {
    let mut site = Site::open();
    let one = site.picture(1);
    site.post("First", &[&one], None);
    let feed = site.feed(9, None);
    let given = |site: &Site| {
        let ask = site.office.studio.ask(&VISITOR);
        let which = (feed.as_str(), one.media_id.as_str());
        find_picture(&site.office.studio.store, &ask, which).map(|file| file.mark)
    };
    let large = given(&site).unwrap();
    let first: MediaInfo = read(site.small(&one, &picture(2)));
    assert!(first.small_address.is_some());
    let small = given(&site).unwrap();
    assert_ne!(small, large);
    let again: MediaInfo = read(site.small(&one, &picture(3)));
    assert_eq!(again, first, "the first one stays");
    assert_eq!(given(&site).unwrap(), small);
    assert_eq!(site.files.0.borrow().len(), 2);

    let media_id = one.media_id.clone();
    assert!(site.office.act(BO, &RemoveMedia { media_id }).is_ok());
    let later = "2027-01-06T14:00:00Z".parse().unwrap();
    site.office.works_at(later, &site.files);
    assert_eq!(site.files.0.borrow().len(), 0);
    assert_eq!(
        code(site.small(&one, &picture(2))),
        Some(ProblemCode::NotFound)
    );
}

#[test]
fn a_small_copy_has_the_shape_of_its_picture() {
    let site = Site::open();
    let one = site.picture(1);
    for other in [b"no picture".to_vec(), sized(2, 9, 2), sized(4, 4, 2)] {
        assert_eq!(wrong(site.small(&one, &other)).len(), 1);
    }
}

fn webp(width: u8, height: u8) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    let head = [
        0,
        0,
        0,
        0,
        width.saturating_sub(1),
        0,
        0,
        height.saturating_sub(1),
        0,
        0,
    ];
    body.extend_from_slice(b"VP8X");
    body.extend_from_slice(&u32::try_from(head.len()).unwrap().to_le_bytes());
    body.extend_from_slice(&head);
    let length = u32::try_from(body.len()).unwrap();
    [b"RIFF", &length.to_le_bytes()[..], &body].concat()
}

#[test]
fn a_webp_is_no_small_copy() {
    let site = Site::open();
    let one = site.picture(1);
    let refused = wrong(site.small(&one, &webp(2, 2)));
    assert_eq!(refused, wrong(site.small(&one, b"no picture")));
}

#[test]
fn a_program_neither_chooses_the_small_copy_nor_says_that_people_agreed() {
    let site = Site::open();
    let one = site.picture(1);
    let Actor::Person {
        id: person, roles, ..
    } = site.office.person(BO)
    else {
        panic!("Bo is a person");
    };
    let agent = Actor::Agent {
        person,
        roles,
        held_back: Vec::new(),
        grant: Id::example(1),
        scopes: vec![ApiScope::Draft, ApiScope::Publish],
    };
    let sent = site.small_by(&agent, &one, &picture(2));
    assert_eq!(code(sent), Some(ProblemCode::NeedsPerson));
    let says = |people, version| {
        let change = ChangeMedia {
            media_id: one.media_id.clone(),
            people,
            version,
            ..ChangeMedia::example()
        };
        let input = serde_json::to_string(&change).unwrap();
        let key = format!("press-of-an-agent-{people:?}-{version}");
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        let store = &site.office.studio.store;
        code(execute::<ChangeMedia>(
            store,
            &site.office.studio.ask(&agent),
            sent,
        ))
    };
    let refused = Some(ProblemCode::NeedsPerson);
    assert_eq!(says(PeopleShown::Nobody, 2), refused);
    assert_eq!(
        says(PeopleShown::Agreed, 2),
        None,
        "it stays as a person said"
    );
    assert_eq!(says(PeopleShown::NotAskedYet, 3), None);
    assert_eq!(says(PeopleShown::Agreed, 4), refused);
}

#[test]
fn staff_of_one_studio_have_only_the_feeds_of_its_channels() {
    let mut site = Site::open();
    assert!(site.office.give(ANA, CY, Role::Marketer, Some(1)).is_ok());
    let one = site.picture(1);
    let post_id = site.post("First", &[&one], None);
    let feed_id = site.feed(9, None);
    let create = CreateFeed {
        channel_id: site.channel.clone(),
        ..CreateFeed::example()
    };
    let change = ChangeFeed {
        feed_id: feed_id.clone(),
        ..ChangeFeed::example()
    };
    let hide = HideFeedPost {
        feed_id: feed_id.clone(),
        post_id,
        hidden: true,
    };
    let cy = site.office.person(CY);
    for refused in [
        site.office.act(CY, &create),
        site.office.act(CY, &change),
        site.office.act(CY, &hide),
        site.ask::<ListFeedPosts>(&cy, &feed_id),
        site.office.act(CY, &RemoveFeed { feed_id }),
    ] {
        assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    }
    let own = CreateFeed {
        channel_id: site.office.channel(Network::Instagram, Some(1)),
        ..CreateFeed::example()
    };
    let own = read::<FeedCreated>(site.office.act(CY, &own)).feed_id;
    let feeds: Feeds = read(site.office.look::<ListFeeds>(CY));
    let ids: Vec<_> = feeds.items.into_iter().map(|feed| feed.feed_id).collect();
    assert_eq!(ids, [own]);
}

#[test]
fn staff_see_every_post_that_is_on_the_website_however_many_are_hidden() {
    let mut site = Site::open();
    let one = site.picture(1);
    let feed = site.feed(2, None);
    let oldest = site.post("Oldest", &[&one], None);
    for _ in 0..20 {
        let post = site.post("Hidden", &[&one], None);
        assert!(site.hide(&feed, &post, true).is_ok());
    }
    assert_eq!(site.shown(&feed), std::slice::from_ref(&oldest));
    let bo = site.office.person(BO);
    let choices: FeedChoices = read(site.ask::<ListFeedPosts>(&bo, &feed));
    assert_eq!(choices.items.len(), 21);
    let last = choices.items.last().map(|one| &one.post.post_id);
    assert_eq!(last, Some(&oldest));
}

#[test]
fn a_story_and_a_post_that_is_only_a_clip_stay_out() {
    let mut site = Site::open();
    let one = site.picture(1);
    let clip: MediaInfo = read(site.office.send_clip(&site.files, CLIP).1);
    let described = site
        .office
        .describe(&clip, "A stretch", PeopleShown::Nobody);
    assert!(described.is_ok());
    let feed = site.feed(9, None);
    site.post("A story", &[&one], None);
    site.post("A film", &[&one], None);
    assert_eq!(site.shown(&feed).len(), 2);
    site.office.studio.script(
        "UPDATE social_posts SET kind = 'story' WHERE body_json LIKE '%A story%';
         UPDATE social_posts SET body_json = json_set(body_json, '$.media[0]',
           (SELECT media_item_id FROM media_items JOIN clips USING (file_id)))
         WHERE body_json LIKE '%A film%';",
    );
    assert_eq!(site.shown(&feed), []);
    assert!(!site.loads(&feed, &clip.media_id));
}

#[test]
fn a_draft_and_a_post_without_a_picture_stay_out() {
    let mut site = Site::open();
    let one = site.picture(1);
    let unseen = site.office.draft(&site.channel);
    assert!(
        site.office
            .illustrate(&unseen, vec![one.media_id.clone()])
            .is_ok()
    );
    let feed = site.feed(9, None);
    assert_eq!(site.shown(&feed), []);
    assert!(!site.loads(&feed, &one.media_id));
    let posted = site.post("Out", &[&one], None);
    assert_eq!(site.shown(&feed), [posted]);
}

#[test]
fn only_posts_with_the_hashtag_are_shown() {
    let mut site = Site::open();
    let [one, two] = [1, 2].map(|shade| site.picture(shade));
    let with = site.post("Slowly #PrenatalYoga", &[&one], None);
    site.post("#PrenatalYogaTeachers", &[&two], None);
    let feed = site.feed(9, Some("#prenatalyoga"));
    assert_eq!(site.shown(&feed), [with]);
}

#[test]
fn a_hidden_post_makes_room_and_can_come_back() {
    let mut site = Site::open();
    let [one, two] = [1, 2].map(|shade| site.picture(shade));
    let first = site.post("First", &[&one], None);
    let second = site.post("Second", &[&two], None);
    let feed = site.feed(1, None);
    for _ in 0..2 {
        assert!(site.hide(&feed, &second, true).is_ok());
    }
    assert_eq!(site.shown(&feed), [first]);
    assert!(!site.loads(&feed, &two.media_id), "nobody else can load it");
    let bo = site.office.person(BO);
    let choices: FeedChoices = read(site.ask::<ListFeedPosts>(&bo, &feed));
    let hidden: Vec<_> = choices.items.iter().map(|choice| choice.hidden).collect();
    assert_eq!(hidden, [true, false]);
    assert!(site.hide(&feed, &second, false).is_ok());
    assert_eq!(site.shown(&feed), [second]);
    let missing = site.hide(&feed, &Id::example(9), true);
    assert_eq!(code(missing), Some(ProblemCode::NotFound));
}

#[test]
fn a_picture_that_was_removed_or_is_no_longer_agreed_to_goes_at_once() {
    let mut site = Site::open();
    let [one, two] = [1, 2].map(|shade| site.picture(shade));
    site.post("First", &[&one], None);
    let both = site.post("Second", &[&two], None);
    let feed = site.feed(9, None);
    let media_id = one.media_id.clone();
    assert!(site.office.act(BO, &RemoveMedia { media_id }).is_ok());
    assert_eq!(site.shown(&feed), [both]);
    let mut pictures = site.office.pictures().into_iter();
    let two = pictures.find(|one| one.media_id == two.media_id).unwrap();
    let asked = site
        .office
        .describe(&two, "A room", PeopleShown::NotAskedYet);
    assert!(asked.is_ok());
    assert_eq!(site.shown(&feed), []);
    assert!(!site.loads(&feed, &two.media_id));
}

#[test]
fn a_feed_is_changed_by_one_at_a_time_and_ends_with_its_channel() {
    let site = Site::open();
    let feed = site.feed(9, None);
    let change = ChangeFeed {
        feed_id: feed.clone(),
        hashtag: Some(" ".into()),
        ..ChangeFeed::example()
    };
    assert!(site.office.act(BO, &change).is_ok());
    let late = site.office.act(BO, &change);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    let feeds: Feeds = read(site.office.look::<ListFeeds>(BO));
    let facts: Vec<_> = feeds.items.iter().map(facts_of).collect();
    assert_eq!(facts, [(6, None, 2)]);
    let other = site.feed(3, None);
    assert!(
        site.office
            .act(
                BO,
                &RemoveFeed {
                    feed_id: other.clone()
                }
            )
            .is_ok()
    );
    let gone = site.ask::<ShowFeed>(&VISITOR, &other);
    assert_eq!(code(gone), Some(ProblemCode::NotFound));
    let channel_id = site.channel.clone();
    assert!(site.office.act(BO, &ArchiveChannel { channel_id }).is_ok());
    let gone = site.ask::<ShowFeed>(&VISITOR, &feed);
    assert_eq!(code(gone), Some(ProblemCode::NotFound));
    let feeds: Feeds = read(site.office.look::<ListFeeds>(BO));
    assert_eq!(feeds.items, []);
}

fn facts_of(feed: &FeedInfo) -> (u8, Option<&str>, u32) {
    (feed.most, feed.hashtag.as_deref(), feed.version)
}

#[test]
fn what_makes_no_feed_is_refused_and_so_is_who_does_no_marketing() {
    let site = Site::open();
    let create = |most, hashtag: &str| CreateFeed {
        channel_id: site.channel.clone(),
        name: " ".into(),
        most,
        hashtag: Some(hashtag.into()),
        ..CreateFeed::example()
    };
    for (most, hashtag) in [(0, "two words"), (25, "#")] {
        let fields = wrong(site.office.act(BO, &create(most.into(), hashtag)));
        let fields: Vec<_> = fields.iter().map(|(field, _)| field.as_str()).collect();
        assert_eq!(fields, ["name", "hashtag", "most"]);
    }
    let feed = site.feed(9, None);
    let cy = site.office.act(CY, &RemoveFeed { feed_id: feed });
    assert_eq!(code(cy), Some(ProblemCode::NotAllowed));
}
