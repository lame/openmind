//! Clips: sent in parts, cleaned, shown in pieces, and given up when they never came whole.

use futures_util::FutureExt as _;
use openmind_contract::marketing::PostInfo;
use openmind_contract::media::{ClipStarted, MediaInfo, StartClip};
use openmind_core::social::{Network, PeopleShown, PostProblem};
use openmind_ports::files::Files;
use openmind_testkit::files::{CLIP, MemoryFiles};

use super::marketing::hub;
use super::media::Full;
use super::office::{BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::marketing::clips::{finish, take_part};
use crate::marketing::media::{find_file, piece};

const PLACE: &[u8] = b"+48.8584+002.2945/";

fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

impl Office {
    /// In parts of 1,000 bytes, so that the index lies across two of them.
    fn start(&self, length: usize) -> String {
        let start = StartClip {
            title: "Stretching".into(),
            bytes: u32::try_from(length).unwrap().into(),
        };
        let started: ClipStarted = read(self.act(BO, &start));
        assert_eq!(started.parts, 1);
        self.studio
            .script("UPDATE clip_uploads SET part_bytes = 1000");
        started.upload_id.to_string()
    }

    fn part(&self, files: &dyn Files, upload: &str, number: usize, bytes: &[u8]) -> Outcome {
        self.part_by(BO, files, (upload, &number.to_string()), bytes)
    }

    fn part_by(&self, by: u8, files: &dyn Files, to: (&str, &str), bytes: &[u8]) -> Outcome {
        let actor = self.person(by);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        let sent = take_part((&self.studio.store, files), &ask, to, bytes.to_vec());
        sent.now_or_never().unwrap()
    }

    fn finish(&self, files: &dyn Files, by: u8, upload: &str) -> Outcome {
        let actor = self.person(by);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        let finished = finish((&self.studio.store, files), &ask, upload);
        finished.now_or_never().unwrap()
    }

    pub fn send_clip(&self, files: &dyn Files, bytes: &[u8]) -> (String, Outcome) {
        let upload = self.start(bytes.len());
        for (number, part) in bytes.chunks(1_000).enumerate() {
            assert!(self.part(files, &upload, number, part).is_ok());
        }
        let finished = self.finish(files, BO, &upload);
        (upload, finished)
    }

    fn whole(&self, files: &dyn Files, media: &MediaInfo) -> Vec<u8> {
        let actor = self.person(BO);
        let ask = self.studio.ask(&actor);
        let file = find_file(&self.studio.store, &ask, media.media_id.as_str()).unwrap();
        let mut bytes = Vec::new();
        while bytes.len() < CLIP.len() {
            let from = u64::try_from(bytes.len()).unwrap();
            let next = piece(files, &file, from..=u64::MAX);
            let next = next.now_or_never().unwrap().unwrap();
            assert_eq!(next.first, from);
            bytes.extend(next.bytes);
        }
        bytes
    }
}

fn code(outcome: Outcome) -> ProblemCode {
    outcome.unwrap_err().problem.code
}

#[test]
fn a_clip_comes_in_parts_and_forgets_where_it_was_filmed() {
    let (office, files) = (hub(), MemoryFiles::default());
    assert!(holds(CLIP, PLACE));
    let (_, finished) = office.send_clip(&files, CLIP);
    let clip: MediaInfo = read(finished);
    assert_eq!((clip.width, clip.height, clip.seconds), (64, 36, Some(2)));
    assert_eq!(
        (clip.media_type.as_str(), clip.title.as_str()),
        ("video/mp4", "Stretching")
    );

    let kept = office.whole(&files, &clip);
    assert_eq!(kept.len(), CLIP.len());
    assert!(!holds(&kept, PLACE));
    // The images are as they were.
    assert_eq!(kept.get(..889), CLIP.get(..889));
}

#[test]
fn a_finished_clip_stays_as_it_is() {
    let (office, files) = (hub(), MemoryFiles::default());
    let (upload, finished) = office.send_clip(&files, CLIP);
    let clip: MediaInfo = read(finished);
    let kept = office.whole(&files, &clip);
    // To finish twice gives the same clip, and a late part can no longer change it.
    assert_eq!(read::<MediaInfo>(office.finish(&files, BO, &upload)), clip);
    let late = office.part(&files, &upload, 2, CLIP.get(2_000..).unwrap());
    assert_eq!(code(late), ProblemCode::NotFound);
    assert_eq!(office.pictures().len(), 1);
    office.works_at("2027-01-07T00:00:00Z".parse().unwrap(), &files);
    assert_eq!(office.whole(&files, &clip), kept);
}

#[test]
fn a_piece_of_a_clip_ends_where_it_was_asked_to() {
    let (office, files) = (hub(), MemoryFiles::default());
    let clip: MediaInfo = read(office.send_clip(&files, CLIP).1);
    let actor = office.person(BO);
    let ask = office.studio.ask(&actor);
    let file = find_file(&office.studio.store, &ask, clip.media_id.as_str()).unwrap();
    let cut = |asked| piece(&files, &file, asked).now_or_never().unwrap();
    assert_eq!(cut(4..=7).unwrap().bytes, b"ftyp");
    assert_eq!(cut(990..=1_500).unwrap().bytes.len(), 10);
    assert_eq!(cut(9_999..=10_000), Err(ProblemCode::NotFound));
}

#[test]
fn a_clip_is_finished_only_when_every_part_is_here_and_as_long_as_it_should_be() {
    let (office, files) = (hub(), MemoryFiles::default());
    let upload = office.start(CLIP.len());
    let first = CLIP.get(..1_000).unwrap();
    assert!(office.part(&files, &upload, 0, first).is_ok());
    assert_eq!(
        code(office.finish(&files, BO, &upload)),
        ProblemCode::WrongMoment
    );
    for (number, length) in [(1, 999), (2, 1_000), (3, 0)] {
        let refused = wrong(office.part(&files, &upload, number, &vec![0; length]));
        assert_eq!(refused, [("part".to_owned(), FieldCode::WrongForm)]);
    }
    // Sent again, the first one stays.
    assert!(office.part(&files, &upload, 0, &[7; 1_000]).is_ok());
    assert!(files.0.borrow().values().all(|part| part == first));
}

#[test]
fn a_part_that_failed_can_be_sent_again_at_once() {
    let (office, files) = (hub(), MemoryFiles::default());
    let upload = office.start(CLIP.len());
    let first = CLIP.get(..1_000).unwrap();
    let failed = office.part(&Full, &upload, 0, first);
    assert_eq!(code(failed), ProblemCode::ServiceUnavailable);
    assert!(office.part(&files, &upload, 0, first).is_ok());
}

#[test]
fn two_of_the_same_part_are_never_on_their_way_at_once() {
    let (mut office, files) = (hub(), MemoryFiles::default());
    let upload = office.start(CLIP.len());
    let first = CLIP.get(..1_000).unwrap();
    assert!(office.part(&files, &upload, 0, first).is_ok());
    office
        .studio
        .script("UPDATE clip_upload_parts SET state = 'coming'");
    let second = office.part(&files, &upload, 0, first);
    assert_eq!(code(second), ProblemCode::WrongMoment);
    office.now = "2027-01-05T14:10:00Z".parse().unwrap();
    assert!(office.part(&files, &upload, 0, first).is_ok());
}

#[test]
fn what_is_no_clip_is_refused_and_deleted_after_a_day() {
    let (office, files) = (hub(), MemoryFiles::default());
    let odd = [
        b"<script>alert(1)</script>".to_vec(),
        CLIP.get(..2_000).unwrap().to_vec(),
        [CLIP, b"\0\0\0\0"].concat(),
    ];
    for bytes in &odd {
        let refused = wrong(office.send_clip(&files, bytes).1);
        assert_eq!(refused, [("clip".to_owned(), FieldCode::WrongForm)]);
    }
    assert_eq!(office.pictures(), []);
    office.works_at("2027-01-06T13:59:00Z".parse().unwrap(), &files);
    assert!(!files.0.borrow().is_empty());
    office.works_at("2027-01-06T14:00:00Z".parse().unwrap(), &files);
    assert!(files.0.borrow().is_empty());
}

#[test]
fn the_same_clip_again_is_one_clip() {
    let (office, files) = (hub(), MemoryFiles::default());
    let first: MediaInfo = read(office.send_clip(&files, CLIP).1);
    let again: MediaInfo = read(office.send_clip(&files, CLIP).1);
    assert_eq!(again, first);
    office.works_at("2027-01-07T00:00:00Z".parse().unwrap(), &files);
    assert_eq!(files.0.borrow().len(), 3);
    assert_eq!(office.whole(&files, &first).len(), CLIP.len());
}

#[test]
fn only_marketing_sends_clips_and_none_is_too_long() {
    let (office, files) = (hub(), MemoryFiles::default());
    let start = |bytes| StartClip {
        bytes,
        ..StartClip::example()
    };
    assert_eq!(
        code(office.act(CY, &start(1.into()))),
        ProblemCode::NotAllowed
    );
    for bytes in [0, 500_000_001] {
        let refused = wrong(office.act(BO, &start(bytes.into())));
        assert_eq!(refused.first().unwrap().0, "bytes");
    }
    let upload = office.start(CLIP.len());
    let part = office.part_by(CY, &files, (&upload, "0"), &[0; 1_000]);
    assert_eq!(code(part), ProblemCode::NotAllowed);
    assert_eq!(
        code(office.finish(&files, CY, &upload)),
        ProblemCode::NotAllowed
    );
    for (upload, number) in [("", "0"), (upload.as_str(), "x"), ("fil_1", "0")] {
        let part = office.part_by(BO, &files, (upload, number), &[0; 1_000]);
        assert_eq!(code(part), ProblemCode::NotFound);
    }
}

#[test]
fn the_length_of_a_clip_counts_for_the_network() {
    let (office, files) = (hub(), MemoryFiles::default());
    let clip: MediaInfo = read(office.send_clip(&files, CLIP).1);
    assert!(office.describe(&clip, "", PeopleShown::Nobody).is_ok());
    let post = office.draft(&office.channel(Network::Instagram, None));
    let post: PostInfo = read(office.illustrate(&post, vec![clip.media_id]));
    // It was written for a picture.
    assert!(post.problems.iter().all(|one| !matches!(
        one,
        PostProblem::AltTextMissing { .. } | PostProblem::PeopleNotAsked { .. }
    )));
    assert_ne!(post.problems, []);
}
