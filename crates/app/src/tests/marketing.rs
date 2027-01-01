//! Channels, plans, ideas and posts, with an owner who approves and a marketer who writes.

use openmind_contract::marketing::{
    ApprovePost, ArchiveChannel, ArchiveIdea, ArchiveMarketingPlan, AskApproval, CancelPost,
    ChangeChannel, ChangeIdea, ChangeMarketingPlan, ChangePost, ChannelCreated, Channels,
    CreateChannel, CreateIdea, CreateMarketingPlan, CreatePosts, IdeaCreated, Ideas, MarkPosted,
    MarketingCalendar, MarketingPlanCreated, MarketingPlans, MovePost, PostBody, PostInfo,
    PostWhen, Posts, PostsCreated, SendPostBack, SetPostingTimes,
};
use openmind_core::id::{Channel, SocialPost};
use openmind_core::posting::PostState;
use openmind_core::social::{Network, PostKind, PostProblem};

use futures_util::FutureExt as _;
use openmind_ports::service::FaultKind;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{no_apps, no_cards};
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::effects::{Outside, run_due};
use crate::marketing::calendar::{GetMarketingCalendar, ListPosts};
use crate::marketing::channels::ListChannels;
use crate::marketing::ideas::ListIdeas;
use crate::marketing::plans::ListMarketingPlans;

/// The office with Bo as a marketer of the whole company.
pub fn hub() -> Office {
    let office = Office::open();
    assert!(office.give(ANA, BO, Role::Marketer, None).is_ok());
    office
}

pub fn at(text: &str) -> PostWhen {
    PostWhen::At {
        at: text.parse().unwrap(),
    }
}

/// Tuesday, 5 January 2027, 9:00 in New York, is now.
const THURSDAY: &str = "2027-01-07T15:00:00Z";

impl Office {
    pub fn channel(&self, network: Network, studio: Option<u8>) -> Id<Channel> {
        let create = CreateChannel {
            network,
            studio_id: studio.map(id),
            ..CreateChannel::example()
        };
        read::<ChannelCreated>(self.act(ANA, &create)).channel_id
    }

    pub fn draft(&self, channel: &Id<Channel>) -> PostInfo {
        let create = CreatePosts {
            channel_ids: vec![channel.clone()],
            ..CreatePosts::example()
        };
        let made: PostsCreated = read(self.act(BO, &create));
        made.items.into_iter().next().unwrap()
    }

    pub fn ask_for(&self, post: &PostInfo, when: Option<PostWhen>) -> Outcome {
        let ask = AskApproval {
            post_id: post.post_id.clone(),
            when,
            version: post.version,
        };
        self.act(BO, &ask)
    }

    pub fn approve(&self, by: u8, post: &PostInfo, when: Option<PostWhen>) -> Outcome {
        let approve = ApprovePost {
            post_id: post.post_id.clone(),
            when,
            version: post.version,
        };
        self.act(by, &approve)
    }

    fn planned(&self, channel: &Id<Channel>, when: &str) -> PostInfo {
        read(self.approve(ANA, &self.draft(channel), Some(at(when))))
    }

    pub fn reword(&self, post: &PostInfo, text: &str) -> PostInfo {
        let change = ChangePost {
            post_id: post.post_id.clone(),
            body: PostBody {
                text: text.to_owned().into(),
                ..PostBody::default()
            },
            version: post.version,
            ..ChangePost::example()
        };
        read(self.act(BO, &change))
    }

    fn posts(&self, by: u8, state: Option<PostState>) -> Vec<Id<SocialPost>> {
        let query = ListPosts {
            state,
            plan_id: None,
            idea_id: None,
            after: None,
        };
        let sent = serde_json::to_string(&query).unwrap();
        let sent = Sent {
            input: Input::Json(&sent),
            idempotency_key: None,
        };
        let posts: Posts = read(self.ask::<ListPosts>(by, sent));
        posts.items.into_iter().map(|post| post.post_id).collect()
    }

    fn calendar(&self, by: u8, days: &str) -> Outcome {
        let sent = Sent {
            input: Input::Pairs(days),
            idempotency_key: None,
        };
        self.ask::<GetMarketingCalendar>(by, sent)
    }
}

#[test]
fn a_post_is_written_asked_for_approved_and_posted() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    let draft = office.draft(&channel);
    assert_eq!((draft.state, draft.problems.len()), (PostState::Draft, 0));
    let asked: PostInfo = read(office.ask_for(&draft, Some(at(THURSDAY))));
    assert_eq!(asked.state, PostState::WaitingApproval);
    assert_eq!(
        code(office.approve(BO, &asked, None)),
        Some(ProblemCode::NotAllowed),
        "a marketer does not approve"
    );
    let approved: PostInfo = read(office.approve(ANA, &asked, None));
    assert_eq!(approved.state, PostState::Scheduled);
    assert_eq!(approved.publish_at, Some(THURSDAY.parse().unwrap()));
    assert_eq!(approved.approved_by, Some(id(ANA)));
    let posted = MarkPosted {
        post_id: approved.post_id.clone(),
        link: Some("https://www.facebook.com/example/posts/1".into()),
        version: approved.version,
    };
    let posted: PostInfo = read(office.act(BO, &posted));
    assert_eq!(posted.state, PostState::Published);
    assert_eq!(posted.published_at, Some(office.now));
    let steps = "SELECT count(*) AS n FROM events WHERE kind = 'PostChanged'";
    assert_eq!(office.studio.count(steps), 4);
}

#[test]
fn new_words_ask_for_approval_again_and_keep_the_time() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    let planned = office.planned(&channel, THURSDAY);
    let same = office.reword(&planned, planned.body.text.as_typed());
    assert_eq!(same.state, PostState::Scheduled, "nothing new was said");
    let changed = office.reword(&same, "Four new classes!");
    assert_eq!(changed.state, PostState::WaitingApproval);
    assert_eq!(
        (changed.approved_by, changed.publish_at),
        (None, planned.publish_at)
    );
}

#[test]
fn a_post_that_the_network_would_refuse_is_saved_but_not_planned() {
    let office = hub();
    let channel = office.channel(Network::Instagram, None);
    let draft = office.draft(&channel);
    assert_eq!(draft.problems, [PostProblem::KindNotPossible]);
    let asked = office.ask_for(&draft, None);
    assert_eq!(code(asked), Some(ProblemCode::PostNotReady));
    let approved = office.approve(ANA, &draft, Some(at(THURSDAY)));
    assert_eq!(code(approved), Some(ProblemCode::PostNotReady));
    // The refused step left it as it was.
    assert_eq!(office.posts(BO, Some(PostState::Draft)), [draft.post_id]);
}

#[test]
fn the_next_free_time_is_one_that_no_other_post_has_or_asks_for() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    let times = SetPostingTimes {
        channel_id: channel.clone(),
        ..SetPostingTimes::example()
    };
    let no_times = office.approve(ANA, &office.draft(&channel), Some(PostWhen::NextFreeTime));
    assert_eq!(wrong(no_times), [("when".to_owned(), FieldCode::WrongForm)]);
    let mut with_seconds = times.clone();
    with_seconds.posting_times[0].time = "09:30:45".into();
    let refused = wrong(office.act(BO, &with_seconds));
    assert_eq!(refused[0].0, "posting_times", "only minutes are kept");
    assert!(office.act(BO, &times).is_ok());
    // Someone who still sees the channel as it was before.
    assert_eq!(
        code(office.act(BO, &times)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    let next = |post: Outcome| read::<PostInfo>(post).publish_at.unwrap().to_string();
    let free = Some(PostWhen::NextFreeTime);
    let first = office.ask_for(&office.draft(&channel), free);
    assert_eq!(next(first), "2027-01-05T14:30:00Z");
    let second = office.approve(ANA, &office.draft(&channel), free);
    assert_eq!(next(second), "2027-01-08T22:00:00Z");
    let third = office.approve(ANA, &office.draft(&channel), free);
    assert_eq!(next(third), "2027-01-12T14:30:00Z");
}

#[test]
fn a_time_must_be_ahead_and_a_network_has_a_daily_limit() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    for when in [
        "2027-01-05T14:00:00Z",
        "2020-01-01T00:00:00Z",
        "2030-01-01T00:00:00Z",
    ] {
        let refused = office.approve(ANA, &office.draft(&channel), Some(at(when)));
        assert_eq!(
            wrong(refused),
            [("when".to_owned(), FieldCode::WrongForm)],
            "{when}"
        );
    }
    let none = office.approve(ANA, &office.draft(&channel), None);
    assert_eq!(wrong(none), [("when".to_owned(), FieldCode::Missing)]);

    // The limit of Threads is reached with posts that are out already.
    let threads = office.channel(Network::Threads, None);
    office.studio.script(
        "WITH RECURSIVE n(i) AS (SELECT 100 UNION ALL SELECT i + 1 FROM n WHERE i < 349)
         INSERT INTO social_posts (social_post_id, channel_id, kind, body_json, state, publish_at,
           author_id, created_at, version)
         SELECT 'pst_00000000000000000000000' || i, (SELECT max(channel_id) FROM channels), 'text',
           '{}', 'published', 1799157600000, 'per_00000000010000000000000000', 0, 1 FROM n;",
    );
    let refused = office.approve(
        ANA,
        &office.draft(&threads),
        Some(at("2027-01-06T10:00:00Z")),
    );
    assert_eq!(code(refused), Some(ProblemCode::DailyLimit));
    let later = office.approve(ANA, &office.draft(&threads), Some(at(THURSDAY)));
    assert!(later.is_ok());
}

#[test]
fn a_post_moves_without_new_approval_and_can_be_sent_back_or_cancelled() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    let planned = office.planned(&channel, THURSDAY);
    let moved = MovePost {
        post_id: planned.post_id.clone(),
        when: at("2027-01-09T15:00:00Z"),
        version: planned.version,
    };
    let moved: PostInfo = read(office.act(BO, &moved));
    assert_eq!(moved.state, PostState::Scheduled);
    assert_ne!(moved.publish_at, planned.publish_at);
    let cancel = |post: &PostInfo| CancelPost {
        post_id: post.post_id.clone(),
        version: post.version,
    };
    assert_eq!(
        code(office.act(BO, &cancel(&planned))),
        Some(ProblemCode::ChangedMeanwhile)
    );
    let gone: PostInfo = read(office.act(BO, &cancel(&moved)));
    assert_eq!(gone.state, PostState::Cancelled);
    assert_eq!(
        code(office.act(BO, &cancel(&gone))),
        Some(ProblemCode::WrongMoment)
    );
    assert_eq!(office.reword(&gone, "Again").state, PostState::Draft);

    let asked: PostInfo = read(office.ask_for(&office.draft(&channel), None));
    let back = SendPostBack {
        post_id: asked.post_id.clone(),
        note: "Which day?".into(),
        version: asked.version,
    };
    let back: PostInfo = read(office.act(ANA, &back));
    assert_eq!(back.state, PostState::Draft);
    assert_eq!(back.approver_note.as_deref(), Some("Which day?"));
    let again: PostInfo = read(office.ask_for(&back, None));
    assert_eq!(again.approver_note, None);
}

#[test]
fn whoever_works_for_one_studio_sees_and_changes_only_its_channels() {
    let office = Office::open();
    assert!(office.give(ANA, BO, Role::Marketer, None).is_ok());
    assert!(office.give(ANA, CY, Role::Manager, Some(1)).is_ok());
    let (all, own) = (
        office.channel(Network::Facebook, None),
        office.channel(Network::Facebook, Some(1)),
    );
    let (everywhere, here) = (office.draft(&all), office.draft(&own));
    let names = |by| {
        let channels: Channels = read(office.look::<ListChannels>(by));
        channels
            .items
            .into_iter()
            .map(|one| one.channel_id)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(BO), [all.clone(), own.clone()]);
    assert_eq!(names(CY), [own]);
    assert_eq!(office.posts(CY, None), std::slice::from_ref(&here.post_id));
    let when = Some(at(THURSDAY));
    assert_eq!(
        code(office.approve(CY, &everywhere, when)),
        Some(ProblemCode::NotAllowed)
    );
    assert!(office.approve(CY, &here, when).is_ok());
    let company_wide = CreateChannel::example();
    assert_eq!(
        code(office.act(CY, &company_wide)),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn a_channel_goes_only_when_nothing_waits_for_it() {
    let office = hub();
    let channel_id = office.channel(Network::Facebook, None);
    let change = ChangeChannel {
        channel_id: channel_id.clone(),
        name: "Harbour".into(),
        link: Some("javascript:alert(1)".into()),
        version: 1,
    };
    assert_eq!(
        wrong(office.act(BO, &change)),
        [("link".to_owned(), FieldCode::WrongForm)]
    );
    let change = ChangeChannel {
        link: None,
        ..change
    };
    assert!(office.act(BO, &change).is_ok());
    let planned = office.planned(&channel_id, THURSDAY);
    let archive = ArchiveChannel { channel_id };
    assert_eq!(code(office.act(BO, &archive)), Some(ProblemCode::InUse));
    let cancel = CancelPost {
        post_id: planned.post_id,
        version: planned.version,
    };
    assert!(office.act(BO, &cancel).is_ok());
    assert!(office.act(BO, &archive).is_ok());
    assert_eq!(code(office.act(BO, &archive)), Some(ProblemCode::NotFound));
}

#[test]
fn what_is_left_over_goes_with_its_channel() {
    let office = hub();
    let channel_id = office.channel(Network::Facebook, None);
    let elsewhere = office.channel(Network::Facebook, None);
    let kept = office.draft(&elsewhere);
    for _ in 0..3 {
        office.draft(&channel_id);
    }
    // One did not go out, and one is out already.
    office.studio.script(
        "UPDATE social_posts SET state = 'failed' WHERE social_post_id =
           (SELECT max(social_post_id) FROM social_posts);
         UPDATE social_posts SET state = 'published' WHERE social_post_id =
           (SELECT max(social_post_id) FROM social_posts WHERE state = 'draft')",
    );
    assert!(office.act(BO, &ArchiveChannel { channel_id }).is_ok());
    assert_eq!(office.posts(BO, Some(PostState::Draft)), [kept.post_id]);
    let told = "SELECT count(*) AS n FROM events
                WHERE kind = 'PostChanged' AND event_json LIKE '%cancelled%'";
    assert_eq!(office.studio.count(told), 2);
    let out = "SELECT count(*) AS n FROM social_posts WHERE state = 'published'";
    assert_eq!(office.studio.count(out), 1);
}

#[test]
fn a_plan_keeps_its_tag_and_a_tag_is_never_used_twice() {
    let office = hub();
    let made: MarketingPlanCreated = read(office.act(BO, &CreateMarketingPlan::example()));
    let change = ChangeMarketingPlan {
        plan_id: made.plan_id.clone(),
        name: "Winter".into(),
        ..ChangeMarketingPlan::example()
    };
    assert!(office.act(BO, &change).is_ok());
    assert_eq!(
        code(office.act(BO, &change)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    let turned = CreateMarketingPlan {
        last_day: "2027-01-03".into(),
        ..CreateMarketingPlan::example()
    };
    assert_eq!(
        wrong(office.act(BO, &turned)),
        [("last_day".to_owned(), FieldCode::WrongForm)]
    );
    let archive = ArchiveMarketingPlan {
        plan_id: made.plan_id,
    };
    assert!(office.act(BO, &archive).is_ok());
    assert!(office.act(BO, &CreateMarketingPlan::example()).is_ok());
    let plans: MarketingPlans = read(office.look::<ListMarketingPlans>(BO));
    let tags: Vec<_> = plans.items.iter().map(|plan| plan.tag.as_str()).collect();
    assert_eq!(tags, ["january-launch-2"]);
}

#[test]
fn an_idea_counts_the_posts_made_from_it() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    let made: IdeaCreated = read(office.act(BO, &CreateIdea::example()));
    let posts = CreatePosts {
        channel_ids: vec![channel.clone(), channel],
        idea_id: Some(made.idea_id.clone()),
        ..CreatePosts::example()
    };
    assert!(office.act(BO, &posts).is_ok());
    let change = ChangeIdea {
        idea_id: made.idea_id.clone(),
        plan_id: Some(id(9)),
        ..ChangeIdea::example()
    };
    assert_eq!(
        code(office.act(BO, &change)),
        Some(ProblemCode::NotFound),
        "a plan that is not there"
    );
    let ideas: Ideas = read(office.look::<ListIdeas>(ANA));
    assert_eq!((ideas.items.len(), ideas.items[0].posts), (1, 2));
    let archive = ArchiveIdea {
        idea_id: made.idea_id,
    };
    assert!(office.act(BO, &archive).is_ok());
    assert_eq!(code(office.act(BO, &posts)), Some(ProblemCode::NotFound));
}

#[test]
fn the_calendar_shows_whole_days_of_the_companys_clock() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    assert!(office.act(BO, &CreateMarketingPlan::example()).is_ok());
    // 23:30 on the 7th in New York, and the first instant of the 8th.
    let late = office.planned(&channel, "2027-01-08T04:30:00Z");
    office.planned(&channel, "2027-01-08T05:00:00Z");
    office.draft(&channel);
    let days = |days| read::<MarketingCalendar>(office.calendar(BO, days));
    let seventh = days("first_day=2027-01-07&last_day=2027-01-07");
    assert_eq!(seventh.time_zone, "America/New_York");
    assert_eq!(seventh.plans.len(), 1);
    let found: Vec<_> = seventh.posts.iter().map(|post| &post.post_id).collect();
    assert_eq!(found, [&late.post_id]);
    assert_eq!(days("first_day=2027-02-01&last_day=2027-02-28").plans, []);
    for days in [
        "first_day=2027-01-08&last_day=2027-01-07",
        "first_day=2027-01-01&last_day=2027-05-01",
    ] {
        let refused = office.calendar(BO, days);
        assert_eq!(
            wrong(refused),
            [("last_day".to_owned(), FieldCode::WrongForm)]
        );
    }
    assert_eq!(
        code(office.calendar(CY, "first_day=2027-01-07&last_day=2027-01-07")),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn a_post_for_a_kind_without_media_says_what_is_missing() {
    let office = hub();
    let channel = office.channel(Network::Facebook, None);
    let picture = CreatePosts {
        channel_ids: vec![channel],
        kind: PostKind::Image,
        ..CreatePosts::example()
    };
    let made: PostsCreated = read(office.act(BO, &picture));
    assert_eq!(
        made.items[0].problems,
        [PostProblem::TooFewMedia { least: 1, now: 0 }]
    );
}

/// Sends what is due at that time.
pub fn runs_at(office: &Office, now: &str, mail: &Mailbox) {
    let outside = Outside {
        store: &office.studio.store,
        clock: &SetClock::at(now.parse().unwrap()),
        pause: &SetClock::at(now.parse().unwrap()),
        secrets: &office.studio.secrets,
        ids: &office.studio.ids,
        messages: mail,
        files: &MemoryFiles::default(),
        accounts: &no_cards(),
        apps: &no_apps(),
        texting: &Phones::default(),
        videos: &VideoShelf::default(),
        rooms: &LiveHouse::default(),
        entropy: &CountedBytes::default(),
        websites: &SomeWebsites::default(),
        old_sides: &openmind_ports::moving::NoOldInstances,
        copy: None,
    };
    run_due(outside).now_or_never().unwrap().unwrap();
}

fn give_addresses(office: &Office) {
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cpt_bo', 'per_00000000020000000000000000', 'email', 'bo@example.com', 1),
           ('cpt_ana', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1);",
    );
}

const AFTER_THURSDAY: &str = "2027-01-07T15:00:01Z";

#[test]
fn the_author_is_reminded_once_when_the_time_comes() {
    let office = hub();
    give_addresses(&office);
    let channel = office.channel(Network::Facebook, None);
    let post = office.planned(&channel, THURSDAY);
    let mail = Mailbox::default();
    runs_at(&office, "2027-01-07T14:59:59Z", &mail);
    assert!(mail.sent.borrow().is_empty(), "not yet");
    mail.faults.borrow_mut().push(FaultKind::Down);
    runs_at(&office, AFTER_THURSDAY, &mail);
    assert_eq!(
        office.posts(BO, Some(PostState::Reminded)),
        [post.post_id],
        "it is due, whether the email arrives or not"
    );
    for _ in 0..2 {
        runs_at(&office, "2027-01-07T15:05:00Z", &mail);
    }
    let sent = mail.sent.borrow();
    let [letter] = sent.as_slice() else {
        panic!("one email");
    };
    assert_eq!(letter.to.as_str(), "bo@example.com");
    assert!(letter.subject.starts_with("Time to post on Facebook: "));
    assert!(letter.text.contains(post.body.text.as_typed()));
    let steps = "SELECT count(*) AS n FROM events WHERE actor_kind = 'job'";
    assert_eq!(office.studio.count(steps), 1);
}

#[test]
fn a_moved_reworded_or_cancelled_post_reminds_of_nothing_at_its_old_time() {
    let office = hub();
    give_addresses(&office);
    let channel = office.channel(Network::Facebook, None);
    let moved = office.planned(&channel, THURSDAY);
    let friday = "2027-01-08T15:00:00Z";
    let to_friday = MovePost {
        post_id: moved.post_id.clone(),
        when: at(friday),
        version: moved.version,
    };
    assert!(office.act(BO, &to_friday).is_ok());
    office.reword(&office.planned(&channel, THURSDAY), "Other words");
    let cancelled = office.planned(&channel, THURSDAY);
    let cancel = CancelPost {
        post_id: cancelled.post_id,
        version: cancelled.version,
    };
    assert!(office.act(BO, &cancel).is_ok());
    let mail = Mailbox::default();
    runs_at(&office, AFTER_THURSDAY, &mail);
    assert!(mail.sent.borrow().is_empty());
    assert_eq!(office.posts(BO, Some(PostState::Reminded)), []);
    runs_at(&office, "2027-01-08T15:00:01Z", &mail);
    assert_eq!(mail.sent.borrow().len(), 1);
    assert_eq!(office.posts(BO, Some(PostState::Reminded)), [moved.post_id]);
}

#[test]
fn someone_who_no_longer_works_there_gets_no_words_of_the_studio() {
    let office = hub();
    give_addresses(&office);
    let channel = office.channel(Network::Facebook, None);
    office.planned(&channel, THURSDAY);
    office.studio.script(
        "UPDATE role_grants SET revoked_at = 1 WHERE person_id = 'per_00000000020000000000000000';
         UPDATE people SET locale = 'es' WHERE person_id = 'per_00000000010000000000000000';",
    );
    let mail = Mailbox::default();
    runs_at(&office, AFTER_THURSDAY, &mail);
    let sent = mail.sent.borrow();
    let to: Vec<_> = sent.iter().map(|letter| letter.to.as_str()).collect();
    assert_eq!(to, ["ana@example.com"], "the one who approved it");
    let subject = &sent.first().unwrap().subject;
    assert!(subject.starts_with("Es hora de publicar en Facebook: "));
}
