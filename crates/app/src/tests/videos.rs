//! The studio's videos, with a made-up service that keeps the files.

use std::collections::BTreeMap;

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::sign_in::Token;
use openmind_contract::variables::{SaveVariable, VariablePlace};
use openmind_contract::videos::{
    BringInVideos, ChangeVideo, CheckVideos, OfficeVideos, RemoveVideo, SetUsualAccess, StartVideo,
    VideoAddress, VideoCopy, VideoInfo, VideoShown, VideoStarted, Videos, VideosBroughtIn,
};
use openmind_core::id::{Product, Video};
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_core::video::{Access, VideoAccess, VideoState};
use openmind_ports::service::FaultKind;
use openmind_ports::videos::{HostedState, HostedVideo};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::booking::{Desk, EVE, FLO, GUS};
use super::cards::{Nobody, no_apps, no_cards, no_old_systems};
use super::office::{ANA, BO, wrong};
use super::second_factor::read;
use super::*;
use crate::before::{Services, before};
use crate::effects::{self, Outside};
use crate::variables::live_values;
use crate::videos::{ListOfficeVideos, ListVideos, WatchVideo};

type Runs = fn(&dyn openmind_ports::repos::Store, &Ask<'_>, Sent<'_>) -> Outcome;

const TEN_CLASSES: u8 = 1;

/// A live studio that keeps videos.
struct Studio {
    desk: Desk,
    shelf: VideoShelf,
}

fn copy(title: &str) -> BTreeMap<String, VideoCopy> {
    let copy = VideoCopy {
        title: title.to_owned().into(),
        description: "On the floor.\nBring a blanket.".into(),
    };
    BTreeMap::from([("en".to_owned(), copy)])
}

fn for_products(products: &[u8]) -> VideoAccess {
    VideoAccess {
        product_ids: products.iter().map(|one| id::<Product>(*one)).collect(),
        ..VideoAccess::nobody()
    }
}

fn for_person(person: u8) -> VideoAccess {
    VideoAccess {
        person_ids: vec![id(person)],
        ..VideoAccess::nobody()
    }
}

fn everyone() -> VideoAccess {
    VideoAccess {
        access: Access::Everyone,
        ..VideoAccess::nobody()
    }
}

fn watch(video: &Id<Video>) -> String {
    format!("video_id={video}")
}

impl Studio {
    fn without_account() -> Self {
        let mut desk = Desk::open();
        desk.at("2027-01-05T14:00:00Z");
        Self {
            desk,
            shelf: VideoShelf::default(),
        }
    }

    fn open() -> Self {
        let mut studio = Self::without_account();
        for (name, value) in [
            (
                Variable::CloudflareAccountId,
                "0123456789abcdef0123456789abcdef",
            ),
            (Variable::StreamToken, "a-token-for-the-videos"),
        ] {
            let saved = SaveVariable {
                name,
                place: VariablePlace::Live,
                value: Token(Secret::new(value.to_owned())),
            };
            assert!(studio.desk.act(ANA, &saved).is_ok());
        }
        let inner = &mut studio.desk.classes.office.studio;
        inner.secrets.variables = live_values(&inner.store, &inner.secrets.root).unwrap();
        studio
    }

    fn now(&self) -> Timestamp {
        self.desk.classes.office.now
    }

    /// As the web does it: what the service has to say is asked first.
    fn call(&self, actor: &Actor, (path, run): (&str, Runs), input: Input<'_>) -> Outcome {
        let office = &self.desk.classes.office;
        let services = Services {
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &self.shelf,
            rooms: &LiveHouse::default(),
            robots: &MadeUpRobots,
            old_systems: &no_old_systems(),
        };
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(actor)
        };
        let text = match input {
            Input::Json(text) | Input::Pairs(text) => text,
        };
        let store = &office.studio.store;
        let said = before(services, store, &ask, (path, text));
        let said = said.now_or_never().unwrap()?;
        let ask = Ask {
            outside: said.as_ref(),
            ..ask
        };
        let key = office.studio.ids.next("press-of-a-button");
        let sent = Sent {
            input,
            idempotency_key: Some(&key),
        };
        run(store, &ask, sent)
    }

    fn act<C: Command>(&self, person: u8, command: &C) -> Outcome {
        let actor = self.desk.classes.office.person(person);
        let input = serde_json::to_string(command).unwrap();
        self.call(&actor, (C::FACTS.path, execute::<C>), Input::Json(&input))
    }

    fn watches_as(&self, actor: &Actor, video: &Id<Video>) -> Outcome {
        let input = watch(video);
        self.call(
            actor,
            (WatchVideo::FACTS.path, answer::<WatchVideo>),
            Input::Pairs(&input),
        )
    }

    fn watches(&self, person: u8, video: &Id<Video>) -> Outcome {
        self.watches_as(&self.desk.classes.office.person(person), video)
    }

    fn starts(&self, title: &str) -> VideoStarted {
        let start = StartVideo {
            copy: copy(title),
            bytes: 1_000,
            seconds: Some(1_800),
        };
        read(self.act(ANA, &start))
    }

    /// One that is ready, and whose title is this.
    fn has(&mut self, title: &str, access: &VideoAccess) -> Id<Video> {
        let started = self.starts(title);
        let count = self.shelf.0.videos.borrow().len();
        self.shelf.move_to(&format!("v{count}"), HostedState::Ready);
        self.pass_minutes(1);
        assert!(self.opens(&started.video_id, access).is_ok());
        started.video_id
    }

    fn opens(&self, video: &Id<Video>, access: &VideoAccess) -> Outcome {
        let info = self.info(video);
        let change = ChangeVideo {
            video_id: info.video_id,
            copy: info.copy,
            access: access.clone(),
            version: info.version,
        };
        self.act(ANA, &change)
    }

    fn office(&self) -> OfficeVideos {
        read(self.desk.classes.office.look::<ListOfficeVideos>(ANA))
    }

    fn info(&self, video: &Id<Video>) -> VideoInfo {
        let items = self.office().items.into_iter();
        items.last_where(video)
    }

    fn state(&self, video: &Id<Video>) -> VideoState {
        self.info(video).state
    }

    fn list(&self, actor: &Actor) -> Vec<VideoShown> {
        let office = &self.desk.classes.office;
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(actor)
        };
        let videos: Videos = read(answer::<ListVideos>(&office.studio.store, &ask, NOTHING));
        videos.items
    }

    /// As `title: may watch`.
    fn sees(&self, actor: &Actor) -> Vec<String> {
        let items = self.list(actor).into_iter();
        items
            .map(|one| format!("{}: {}", one.copy["en"].title, one.may_watch))
            .collect()
    }

    fn sees_as(&self, person: u8) -> Vec<String> {
        self.sees(&self.desk.classes.office.person(person))
    }

    fn pass_minutes(&mut self, minutes: i64) {
        let office = &mut self.desk.classes.office;
        office.now = after(office.now, SignedDuration::from_mins(minutes));
        let outside = Outside {
            store: &office.studio.store,
            clock: &SetClock::at(office.now),
            pause: &SetClock::at(office.now),
            secrets: &office.studio.secrets,
            ids: &office.studio.ids,
            messages: &Mailbox::default(),
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &self.shelf,
            rooms: &LiveHouse::default(),
            entropy: &CountedBytes::default(),
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        effects::run_due(outside).now_or_never().unwrap().unwrap();
    }
}

trait Find {
    fn last_where(self, video: &Id<Video>) -> VideoInfo;
}

impl<I: Iterator<Item = VideoInfo>> Find for I {
    fn last_where(mut self, video: &Id<Video>) -> VideoInfo {
        self.find(|one| one.video_id == *video).unwrap()
    }
}

fn hosted(name: &str, company: Option<&str>) -> HostedVideo {
    HostedVideo {
        host_ref: format!("old-{name}"),
        state: HostedState::Ready,
        percent: 100,
        seconds: Some(600),
        is_locked: false,
        player: Some("customer-a1.cloudflarestream.com".to_owned()),
        name: name.to_owned(),
        company: company.map(str::to_owned),
        created_at: Timestamp::UNIX_EPOCH,
    }
}

#[test]
fn a_new_video_goes_straight_to_the_service_and_is_for_nobody_yet() {
    let mut studio = Studio::open();
    let started = studio.starts("A slow morning");
    let address = started.upload_url.0.reveal();
    assert_eq!(address, "https://upload.cloudflarestream.com/v1");
    let there = studio.shelf.0.videos.borrow()[0].clone();
    assert_eq!(there.name, "A slow morning");
    assert_eq!(there.company.as_deref(), Some("com_1"));
    let info = studio.info(&started.video_id);
    assert_eq!(info.state, VideoState::Uploading);
    assert_eq!(info.access, VideoAccess::nobody());

    studio.shelf.move_to("v1", HostedState::Working);
    studio.pass_minutes(1);
    assert_eq!(studio.state(&started.video_id), VideoState::Processing);
    assert_eq!(
        code(studio.watches(ANA, &started.video_id)),
        Some(ProblemCode::WrongMoment)
    );
    studio.shelf.move_to("v1", HostedState::Ready);
    studio.pass_minutes(1);
    let info = studio.info(&started.video_id);
    assert_eq!((info.state, info.seconds), (VideoState::Ready, Some(1_800)));
    // Nothing is asked about it any more.
    assert_eq!(studio.desk.classes.office.studio.count(FOLLOWING), 0);
}

const FOLLOWING: &str = "SELECT COUNT(*) AS n FROM effects
    WHERE kind = 'follow_video' AND state IN ('pending', 'retry')";

#[test]
fn the_page_can_ask_how_it_is_doing() {
    let studio = Studio::open();
    let started = studio.starts("A slow morning");
    studio.shelf.move_to("v1", HostedState::Ready);
    assert!(studio.act(ANA, &CheckVideos {}).is_ok());
    assert_eq!(studio.state(&started.video_id), VideoState::Ready);
    assert_eq!(
        code(studio.act(EVE, &CheckVideos {})),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn a_video_that_never_comes_is_given_up() {
    let mut studio = Studio::open();
    let started = studio.starts("A slow morning");
    for _ in 0..100 {
        studio.pass_minutes(15);
    }
    assert_eq!(studio.state(&started.video_id), VideoState::Failed);
    let started = studio.starts("Another");
    studio.shelf.0.videos.borrow_mut().clear();
    studio.pass_minutes(1);
    assert_eq!(studio.state(&started.video_id), VideoState::Failed);
}

#[test]
fn a_file_that_does_not_fit_is_refused_before_it_is_sent() {
    let studio = Studio::open();
    studio.shelf.0.minutes_left.set(Some(29));
    let start = StartVideo {
        copy: copy("A slow morning"),
        bytes: 1_000,
        seconds: Some(1_800),
    };
    let problem = studio.act(ANA, &start).unwrap_err().problem;
    assert_eq!(problem.code, ProblemCode::NoRoomForVideo);
    assert_eq!(
        problem.params["minutes"],
        openmind_contract::problem::Param::Number(29)
    );
    studio.shelf.0.minutes_left.set(Some(30));
    assert!(studio.act(ANA, &start).is_ok());
    let too_big = StartVideo {
        bytes: 30_000_000_001,
        ..start.clone()
    };
    assert_eq!(wrong(studio.act(ANA, &too_big))[0].0, "bytes");
    let nameless = StartVideo {
        copy: copy(" "),
        ..start.clone()
    };
    assert_eq!(wrong(studio.act(ANA, &nameless))[0].0, "copy.title");
    assert_eq!(studio.shelf.0.videos.borrow().len(), 1);
    assert_eq!(code(studio.act(EVE, &start)), Some(ProblemCode::NotAllowed));
    studio.shelf.0.closed.set(Some(FaultKind::Down));
    assert_eq!(
        code(studio.act(ANA, &start)),
        Some(ProblemCode::ServiceUnavailable)
    );
}

#[test]
fn without_an_account_the_page_says_so() {
    let studio = Studio::without_account();
    assert!(!studio.office().is_set_up);
    let refused = studio.act(ANA, &StartVideo::example());
    assert_eq!(code(refused), Some(ProblemCode::NotSetUpHere));
    assert!(Studio::open().office().is_set_up);
}

#[test]
fn each_one_sees_what_was_opened_to_them() {
    let mut studio = Studio::open();
    studio.desk.give_pass(EVE, 1);
    studio.has("For all", &everyone());
    studio.has("Ten classes", &for_products(&[TEN_CLASSES]));
    studio.has("Private", &for_person(FLO));
    studio.has("Nobody", &VideoAccess::nobody());
    studio.starts("On its way");
    assert_eq!(studio.sees(&Actor::Visitor), ["For all: true"]);
    assert_eq!(studio.sees_as(EVE), ["Ten classes: true", "For all: true"]);
    assert_eq!(
        studio.sees_as(FLO),
        ["Private: true", "Ten classes: false", "For all: true"]
    );
    let flo = studio.desk.classes.office.person(FLO);
    let mut closed = studio.list(&flo).remove(1);
    let opens = closed.comes_with.remove(0);
    assert_eq!(opens.product_id, id::<Product>(TEN_CLASSES));
    assert!(opens.name.contains_key("en") && closed.comes_with.is_empty());
}

#[test]
fn a_pass_opens_a_video_only_for_whoever_may_watch() {
    let mut studio = Studio::open();
    studio.desk.give_pass(EVE, 1);
    let video = studio.has("Ten classes", &for_products(&[TEN_CLASSES]));
    let address: VideoAddress = read(studio.watches(EVE, &video));
    assert_eq!(
        address.url.0.reveal(),
        "https://customer-a1.cloudflarestream.com/pass-v1/iframe"
    );
    // The half hour that it takes, and an hour to spare.
    let until = after(studio.now(), SignedDuration::from_mins(90));
    assert_eq!(address.until, until);
    assert_eq!(
        code(studio.watches(FLO, &video)),
        Some(ProblemCode::NoUsablePass)
    );
    assert_eq!(
        code(studio.watches_as(&Actor::Visitor, &video)),
        Some(ProblemCode::NeedsSignIn)
    );
    let secret = studio.has("Private", &for_person(GUS));
    assert_eq!(
        code(studio.watches(FLO, &secret)),
        Some(ProblemCode::NotFound)
    );
    // Staff look at each one.
    assert!(studio.watches(ANA, &secret).is_ok());
    assert_eq!(studio.shelf.0.passes.borrow().len(), 2);
}

#[test]
fn what_ran_out_opens_nothing_any_more() {
    let mut studio = Studio::open();
    studio.desk.give_pass(EVE, 1);
    studio.has("Ten classes", &for_products(&[TEN_CLASSES]));
    // The pass is good for all of January, by the studio's clock.
    studio.desk.at("2027-02-01T04:59:00Z");
    assert_eq!(studio.sees_as(EVE), ["Ten classes: true"]);
    studio.desk.at("2027-02-01T05:00:00Z");
    assert_eq!(studio.sees_as(EVE), ["Ten classes: false"]);

    studio.desk.at("2027-01-06T14:00:00Z");
    let class = studio.desk.class("2027-01-08", 5);
    assert!(studio.desk.book(EVE, &class).is_ok());
    assert_eq!(studio.sees_as(EVE), ["Ten classes: false"], "no visit left");
}

#[test]
fn a_member_watches_as_long_as_the_membership_gives_something() {
    let mut studio = Studio::open();
    studio.has("Members", &for_products(&[TEN_CLASSES]));
    let inner = &studio.desk.classes.office.studio;
    // Eve pays for Flo.
    inner.script(
        r#"INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id,
           studio_id, state, terms_json, anchor_day, started_on, next_bill_on, created_at, version)
         VALUES ('mbr_00000000010000000000000000', 'per_00000000060000000000000000',
           'per_00000000050000000000000000', 'prd_00000000010000000000000000',
           'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'active', '{"terms":{"every":{"type":"months","count":1},"uses":{"type":"unlimited"},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null},"price":9900}', 1,
           '2027-01-01', '2027-02-01', 0, 1);"#,
    );
    assert_eq!(studio.sees_as(FLO), ["Members: true"]);
    assert_eq!(studio.sees_as(EVE), ["Members: false"]);
    inner.script("UPDATE memberships SET state = 'frozen'");
    assert_eq!(studio.sees_as(FLO), ["Members: false"]);
}

#[test]
fn staff_say_who_may_watch_and_what_a_new_one_begins_with() {
    let studio = Studio::open();
    let usual = SetUsualAccess {
        access: Access::Chosen,
        product_ids: vec![id(TEN_CLASSES)],
    };
    assert!(studio.act(ANA, &usual).is_ok());
    let video = studio.starts("A slow morning").video_id;
    let info = studio.info(&video);
    assert_eq!(info.access, for_products(&[TEN_CLASSES]));

    assert!(studio.opens(&video, &for_person(EVE)).is_ok());
    let changed = studio.info(&video);
    assert_eq!(changed.people[0].name, "Eve Hill");
    let old = ChangeVideo {
        video_id: video.clone(),
        copy: copy("Too late"),
        access: everyone(),
        version: info.version,
    };
    assert_eq!(
        code(studio.act(ANA, &old)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    // Dee is archived, and there is no such product.
    assert_eq!(
        wrong(studio.opens(&video, &for_person(4)))[0].0,
        "person_ids"
    );
    assert_eq!(
        wrong(studio.opens(&video, &for_products(&[9])))[0].0,
        "product_ids"
    );
    assert_eq!(code(studio.act(BO, &old)), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_video_that_is_deleted_goes_away_at_the_service_too() {
    let mut studio = Studio::open();
    let video = studio.has("For all", &everyone());
    let remove = RemoveVideo {
        video_id: video.clone(),
    };
    assert_eq!(
        code(studio.act(EVE, &remove)),
        Some(ProblemCode::NotAllowed)
    );
    assert!(studio.act(ANA, &remove).is_ok());
    assert_eq!(studio.sees(&Actor::Visitor), [""; 0]);
    assert_eq!(
        code(studio.watches(ANA, &video)),
        Some(ProblemCode::NotFound)
    );
    studio.pass_minutes(1);
    assert!(studio.shelf.0.videos.borrow().is_empty());
}

#[test]
fn old_videos_are_taken_over_once_and_locked() {
    let mut studio = Studio::open();
    studio.starts("Ours");
    let old = [
        hosted("Stretch", None),
        hosted("", None),
        hosted("Of another studio", Some("com_2")),
    ];
    studio.shelf.0.videos.borrow_mut().extend(old);
    let brought: VideosBroughtIn = read(studio.act(ANA, &BringInVideos {}));
    assert_eq!(brought.count, 2);
    let again: VideosBroughtIn = read(studio.act(ANA, &BringInVideos {}));
    assert_eq!(again.count, 0);
    let office = studio.office();
    let mut titles: Vec<_> = office
        .items
        .iter()
        .map(|one| one.copy["en"].title.as_typed())
        .collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Ours", "Stretch", "old-"]);
    assert!(
        office
            .items
            .iter()
            .all(|one| one.access == VideoAccess::nobody())
    );
    studio.pass_minutes(1);
    let locked: Vec<bool> = studio
        .shelf
        .0
        .videos
        .borrow()
        .iter()
        .map(|one| one.is_locked)
        .collect();
    assert_eq!(locked, [true, true, true, false]);
    // After a restore one of our own can be missing here. It is found again.
    let inner = &studio.desk.classes.office.studio;
    inner.script("DELETE FROM videos WHERE copy_json LIKE '%Ours%'");
    studio.shelf.move_to("v1", HostedState::Working);
    let found: VideosBroughtIn = read(studio.act(ANA, &BringInVideos {}));
    assert_eq!(found.count, 1);
}
