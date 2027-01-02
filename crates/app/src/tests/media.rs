//! Pictures: taken in, described, used in posts and removed.

use async_trait::async_trait;
use futures_util::FutureExt as _;
use openmind_contract::marketing::{CancelPost, ChangePost, PostBody, PostInfo};
use openmind_contract::media::{ChangeMedia, MediaInfo, MediaList, RemoveMedia};
use openmind_core::id::MediaItem;
use openmind_core::social::{Network, PeopleShown, PostKind, PostProblem};
use openmind_ports::files::{FilePart, Files};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::{MemoryFiles, faults_in};
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{no_apps, no_cards};
use super::marketing::{at, hub};
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::effects::{Outside, run_due};
use crate::marketing::media::{ListMedia, find_file, piece, upload};

const SOON: &str = "2027-01-07T15:00:00Z";

/// A PNG of two by two, with a note in it. `shade` makes it another picture.
pub fn picture(shade: u8) -> Vec<u8> {
    sized(2, 2, shade)
}

pub fn sized(width: u16, height: u16, shade: u8) -> Vec<u8> {
    let ([w1, w2], [h1, h2]) = (width.to_be_bytes(), height.to_be_bytes());
    let chunk = |name: &[u8], body: &[u8]| {
        let length = u32::try_from(body.len()).unwrap().to_be_bytes();
        [&length[..], name, body, &[0; 4]].concat()
    };
    [
        b"\x89PNG\r\n\x1a\n".to_vec(),
        chunk(b"IHDR", &[0, 0, w1, w2, 0, 0, h1, h2, 8, 0, 0, 0, 0]),
        chunk(b"tEXt", b"Comment\0a secret"),
        chunk(b"IDAT", &[shade]),
        chunk(b"IEND", b""),
    ]
    .concat()
}

impl Office {
    pub fn send(&self, files: &MemoryFiles, by: u8, title: &str, bytes: &[u8]) -> Outcome {
        let actor = self.person(by);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        let sent = upload((&self.studio.store, files), &ask, title, bytes);
        sent.now_or_never().unwrap()
    }

    pub fn see(&self, files: &MemoryFiles, by: u8, media: &str) -> Result<Vec<u8>, ProblemCode> {
        let actor = self.person(by);
        let ask = self.studio.ask(&actor);
        let file = find_file(&self.studio.store, &ask, media);
        let file = file.map_err(|failed| failed.problem.code)?;
        let all = 0..=u64::from(file.bytes);
        let piece = piece(files, &file, all).now_or_never().unwrap()?;
        assert_eq!((piece.first, file.parts()), (0, 1));
        Ok(piece.bytes)
    }

    pub fn describe(&self, media: &MediaInfo, alt_text: &str, people: PeopleShown) -> Outcome {
        let change = ChangeMedia {
            media_id: media.media_id.clone(),
            alt_text: alt_text.to_owned().into(),
            people,
            version: media.version,
            ..ChangeMedia::example()
        };
        self.act(BO, &change)
    }

    fn remove(&self, media: &Id<MediaItem>) -> Outcome {
        let media_id = media.clone();
        self.act(BO, &RemoveMedia { media_id })
    }

    /// Does what is due then.
    pub fn works_at(&self, now: Timestamp, files: &dyn Files) {
        let outside = Outside {
            store: &self.studio.store,
            clock: &SetClock::at(now),
            pause: &SetClock::at(now),
            secrets: &self.studio.secrets,
            ids: &self.studio.ids,
            messages: &Mailbox::default(),
            files,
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

    pub fn pictures(&self) -> Vec<MediaInfo> {
        read::<MediaList>(self.look::<ListMedia>(BO)).items
    }

    pub fn illustrate(&self, post: &PostInfo, media: Vec<Id<MediaItem>>) -> Outcome {
        let change = ChangePost {
            post_id: post.post_id.clone(),
            kind: PostKind::Image,
            body: PostBody {
                text: "Good morning".into(),
                media,
                ..PostBody::default()
            },
            version: post.version,
            ..ChangePost::example()
        };
        self.act(BO, &change)
    }
}

#[test]
fn files_in_memory_are_kept_as_every_keeper_must() {
    let files = MemoryFiles::default();
    let faults = faults_in(&files);
    assert_eq!(faults.now_or_never().unwrap(), "");
}

#[test]
fn tags_are_kept_and_replaced_with_the_rest() {
    let (office, files) = (hub(), MemoryFiles::default());
    let one: MediaInfo = read(office.send(&files, BO, "Mats", &picture(1)));
    read::<MediaInfo>(office.send(&files, BO, "Door", &picture(2)));
    let tag = |tags: &[&str], version| {
        let change = ChangeMedia {
            media_id: one.media_id.clone(),
            tags: tags.iter().map(|&tag| tag.into()).collect(),
            version,
            ..ChangeMedia::example()
        };
        office.act(BO, &change)
    };
    let tags = || office.pictures().pop().unwrap().tags;
    assert!(tag(&["Studio", "props", "PROPS "], 1).is_ok());
    assert_eq!(tags(), ["props", "studio"]);
    assert_eq!(
        wrong(tag(&["a,b"], 2)),
        [("tags".to_owned(), FieldCode::WrongForm)]
    );
    // Someone else changed it meanwhile.
    assert!(tag(&["late"], 1).is_err());
    assert_eq!(tags(), ["props", "studio"]);
    assert!(tag(&["new"], 2).is_ok());
    assert_eq!(tags(), ["new"]);
    let other = &office.pictures()[0].tags;
    assert_eq!(other, &Vec::<String>::new());
}

#[test]
fn a_picture_is_kept_once_and_without_what_was_hidden_in_it() {
    let (office, files) = (hub(), MemoryFiles::default());
    let first: MediaInfo = read(office.send(&files, BO, " Morning ", &picture(1)));
    assert_eq!((first.title.as_str(), first.width), ("Morning", 2));
    assert_eq!(first.people, PeopleShown::NotAskedYet);
    let again: MediaInfo = read(office.send(&files, BO, "Evening", &picture(1)));
    assert_eq!(again, first);
    assert_eq!(files.0.borrow().len(), 1);

    let bytes = office.see(&files, BO, first.media_id.as_str()).unwrap();
    assert!(!bytes.windows(6).any(|part| part == b"secret"));
    assert_eq!(office.pictures(), [first]);
}

#[test]
fn only_marketing_adds_and_sees_pictures() {
    let (office, files) = (hub(), MemoryFiles::default());
    let refused = office.send(&files, CY, "Morning", &picture(1));
    assert_eq!(refused.unwrap_err().problem.code, ProblemCode::NotAllowed);
    assert!(files.0.borrow().is_empty());
    let made: MediaInfo = read(office.send(&files, BO, "Morning", &picture(1)));
    let seen = office.see(&files, CY, made.media_id.as_str());
    assert_eq!(seen, Err(ProblemCode::NotAllowed));
    for unknown in ["", "med_1", Id::<MediaItem>::example(9).as_str()] {
        let seen = office.see(&files, BO, unknown);
        assert_eq!(seen, Err(ProblemCode::NotFound));
    }
}

#[test]
fn what_is_no_picture_or_has_no_title_is_refused() {
    let (office, files) = (hub(), MemoryFiles::default());
    let page = b"<script>alert(1)</script>";
    let refused = wrong(office.send(&files, BO, " ", page));
    let fields: Vec<_> = refused.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["title", "picture"]);
    assert!(files.0.borrow().is_empty());
}

#[test]
fn a_post_waits_until_its_picture_is_described_and_everyone_agreed() {
    let (office, files) = (hub(), MemoryFiles::default());
    let channel = office.channel(Network::Instagram, None);
    let media: MediaInfo = read(office.send(&files, BO, "Morning", &picture(1)));
    let post = office.draft(&channel);
    let post: PostInfo = read(office.illustrate(&post, vec![media.media_id.clone()]));
    let expected = [
        PostProblem::AltTextMissing { place: 1 },
        PostProblem::PeopleNotAsked { place: 1 },
    ];
    assert!(expected.iter().all(|one| post.problems.contains(one)));
    let refused = office.approve(ANA, &post, Some(at(SOON)));
    assert_eq!(refused.unwrap_err().problem.code, ProblemCode::PostNotReady);

    assert!(
        office
            .describe(&media, "Twelve mats", PeopleShown::Nobody)
            .is_ok()
    );
    let post: PostInfo = read(office.approve(ANA, &post, Some(at(SOON))));
    assert_eq!(post.problems, []);
    // The version he saw is gone.
    let late = office.describe(&media, "Mats", PeopleShown::Agreed);
    assert_eq!(
        late.unwrap_err().problem.code,
        ProblemCode::ChangedMeanwhile
    );
}

#[test]
fn a_picture_goes_for_good_once_no_post_needs_it() {
    let (office, files) = (hub(), MemoryFiles::default());
    let channel = office.channel(Network::Instagram, None);
    let media: MediaInfo = read(office.send(&files, BO, "Morning", &picture(1)));
    let id = &media.media_id;
    let post: PostInfo = read(office.illustrate(&office.draft(&channel), vec![id.clone()]));
    let refused = office.remove(id);
    assert_eq!(refused.unwrap_err().problem.code, ProblemCode::InUse);
    let cancel = CancelPost {
        post_id: post.post_id.clone(),
        version: post.version,
    };
    assert!(office.act(BO, &cancel).is_ok());

    assert!(office.remove(id).is_ok());
    assert_eq!(office.pictures(), []);
    let seen = office.see(&files, BO, id.as_str());
    assert_eq!(seen, Err(ProblemCode::NotFound));
    office.works_at(office.now, &files);
    assert!(files.0.borrow().is_empty());

    let other = office.draft(&channel);
    let gone = office.illustrate(&other, vec![id.clone()]);
    assert_eq!(gone.unwrap_err().problem.code, ProblemCode::NotFound);
    // The same picture can come back.
    assert!(office.send(&files, BO, "Morning", &picture(1)).is_ok());
    assert_eq!(office.pictures().len(), 1);
}

/// Keeps nothing.
#[derive(Debug)]
pub struct Full;

#[async_trait(?Send)]
impl Files for Full {
    async fn put(&self, _: &FilePart, _: Vec<u8>) -> Written<()> {
        Written::Not(fault())
    }
    async fn get(&self, _: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault> {
        Err(fault())
    }
    async fn delete(&self, _: &FilePart) -> Written<()> {
        Written::Not(fault())
    }
}

fn fault() -> ServiceFault {
    ServiceFault {
        service: Service::Files,
        step: Step("files"),
        kind: FaultKind::Down,
        status: None,
        code: None,
        retry_after: None,
    }
}

#[test]
fn a_picture_that_could_not_be_kept_is_in_no_list() {
    let office = hub();
    let actor = office.person(BO);
    let ask = office.studio.ask(&actor);
    let bytes = picture(1);
    let sent = upload((&office.studio.store, &Full), &ask, "Morning", &bytes);
    let refused = sent.now_or_never().unwrap().unwrap_err();
    assert_eq!(refused.problem.code, ProblemCode::ServiceUnavailable);
    assert_eq!(office.pictures(), []);
}
