//! Photos of people: who may see and change one, and that it goes when it has to.

use async_trait::async_trait;
use futures_util::FutureExt as _;
use openmind_contract::bookings::{GetRoster, Roster};
use openmind_contract::erasing::ErasePerson;
use openmind_contract::joining::JoinRecords;
use openmind_contract::people::{GetPerson, ListPeople, People, PersonRecord, SetGuardian};
use openmind_contract::photos::{ListMyPhotos, MyPhotos, PhotoKept, RemoveMyPhoto, RemovePhoto};
use openmind_core::id::{Person, Session, Studio as StudioKind};
use openmind_core::sign_in::after;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::Store;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_testkit::files::MemoryFiles;

use super::booking::{Desk, EVE, FLO, GUS};
use super::media::{picture, sized};
use super::office::{ANA, BO, CY, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::photos::{Side, UNTIL_KEPT, find_file, upload};

/// Ana owns the studio, Bo teaches, and Cy works at the desk. The others are clients.
struct Album {
    desk: Desk,
    files: MemoryFiles,
}

/// What an address of a photo says, such as whose it is.
fn said(address: &str, name: &str) -> String {
    let (_, pairs) = address.split_once('?').unwrap();
    let mut pairs = pairs.split('&').map(|pair| pair.split_once('=').unwrap());
    pairs.find(|(key, _)| *key == name).unwrap().1.to_owned()
}

impl Album {
    fn open() -> Self {
        Self {
            desk: Desk::open(),
            files: MemoryFiles::default(),
        }
    }

    fn send(&self, by: u8, side: Side, of: &str, bytes: &[u8]) -> Outcome {
        self.send_to(&self.files, by, (side, of), bytes)
    }

    fn send_to(
        &self,
        files: &dyn Files,
        by: u8,
        (side, of): (Side, &str),
        bytes: &[u8],
    ) -> Outcome {
        let office = &self.desk.classes.office;
        let actor = office.person(by);
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        let store: &dyn Store = &office.studio.store;
        let kept = (store, files);
        let sent = upload(kept, &ask, (side, of), bytes);
        sent.now_or_never().unwrap()
    }

    /// Cy takes a photo of someone.
    fn take(&self, of: u8, shade: u8) -> String {
        let of = id::<Person>(of);
        read::<PhotoKept>(self.send(CY, Side::Staff, of.as_str(), &picture(shade))).photo
    }

    fn load(&self, by: u8, address: &str) -> Option<ProblemCode> {
        let office = &self.desk.classes.office;
        let actor = office.person(by);
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        let side = Side::at(address.split_once('?').unwrap().0);
        let (person, photo) = (said(address, "person_id"), said(address, "photo_id"));
        let found = find_file(&office.studio.store, &ask, (side, &person, &photo));
        found.err().map(|failed| failed.problem.code)
    }

    fn mine(&self, by: u8) -> Vec<Option<String>> {
        let photos: MyPhotos = read(self.desk.classes.office.look::<ListMyPhotos>(by));
        photos.items.into_iter().map(|one| one.photo).collect()
    }

    fn record(&self, of: u8) -> PersonRecord {
        let asked = format!("person_id={}", id::<Person>(of));
        let office = &self.desk.classes.office;
        read(office.ask::<GetPerson>(CY, pairs(&asked)))
    }

    fn on_record(&self, of: u8) -> Option<String> {
        self.record(of).photo
    }

    fn on_roster(&self, by: u8, class: &Id<Session>) -> Vec<Option<String>> {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&session_id={class}");
        let office = &self.desk.classes.office;
        let roster: Roster = read(office.ask::<GetRoster>(by, pairs(&asked)));
        roster.items.into_iter().map(|line| line.photo).collect()
    }

    fn count(&self, sql: &'static str) -> i64 {
        self.desk.classes.office.studio.count(sql)
    }

    fn erase(&self, of: u8) {
        let called = self.record(of).details;
        let (given, family) = (called.given_name.as_typed(), called.family_name.as_typed());
        let erase = ErasePerson {
            person_id: id(of),
            typed_name: format!("{given} {family}").trim().into(),
        };
        let erased = self.desk.act(ANA, &erase);
        assert!(erased.is_ok(), "{erased:?}");
    }

    /// Of two records, the first stays.
    fn join(&self, keep: u8, other: u8) {
        let join = JoinRecords {
            keep_id: id(keep),
            other_id: id(other),
        };
        let joined = self.desk.act(ANA, &join);
        assert!(joined.is_ok(), "{joined:?}");
    }

    /// How many photos the database knows, of how many files, and how many wait to be deleted.
    fn kept(&self) -> [i64; 3] {
        [
            self.count("SELECT count(*) AS n FROM person_photos"),
            self.count("SELECT count(*) AS n FROM files"),
            self.count("SELECT count(*) AS n FROM effects WHERE kind = 'DeleteFile'"),
        ]
    }
}

/// A bucket where something happens while the bytes arrive, and which may not say that they did.
pub(super) struct Meanwhile<'a> {
    pub files: &'a MemoryFiles,
    pub happens: &'a dyn Fn(),
    pub says: Written<()>,
}

#[async_trait(?Send)]
impl Files for Meanwhile<'_> {
    async fn put(&self, part: &FilePart, bytes: Vec<u8>) -> Written<()> {
        (self.happens)();
        assert_eq!(self.files.put(part, bytes).await, Written::Done(()));
        self.says.clone()
    }

    async fn get(&self, part: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.files.get(part).await
    }

    async fn delete(&self, part: &FilePart) -> Written<()> {
        self.files.delete(part).await
    }
}

const NOT_FOUND: Option<ProblemCode> = Some(ProblemCode::NotFound);

#[test]
fn the_desk_sees_the_photo_wherever_it_sees_the_client() {
    let album = Album::open();
    let class = album.desk.class("2027-01-08", 3);
    album.desk.give_pass(EVE, 5);
    assert!(album.desk.book(EVE, &class).is_ok());
    assert_eq!(album.on_roster(CY, &class), [None]);
    assert_eq!(album.on_record(EVE), None);

    let photo = album.take(EVE, 1);
    assert_eq!(album.on_roster(CY, &class), [Some(photo.clone())]);
    assert_eq!(album.on_record(EVE), Some(photo.clone()));
    let office = &album.desk.classes.office;
    let found: People = read(office.look::<ListPeople>(CY));
    let eve = found.items.iter().find(|line| line.person_id == id(EVE));
    assert_eq!(eve.unwrap().photo, Some(photo.clone()));
    assert_eq!(album.load(CY, &photo), None);
    assert_eq!(album.load(ANA, &photo), None);
}

#[test]
fn an_instructor_sees_only_whom_they_teach() {
    let mut album = Album::open();
    let class = album.desk.class("2027-01-08", 3);
    album.desk.give_pass(EVE, 5);
    let photo = album.take(EVE, 1);
    assert_eq!(album.load(BO, &photo), NOT_FOUND);
    assert!(album.desk.book(EVE, &class).is_ok());
    assert_eq!(album.load(BO, &photo), None);
    assert_eq!(album.on_roster(BO, &class), [Some(photo.clone())]);
    album.desk.at("2027-01-10T23:00:00Z");
    assert_eq!(album.load(BO, &photo), NOT_FOUND);

    let eve = id::<Person>(EVE);
    let refused = album.send(BO, Side::Staff, eve.as_str(), &picture(2));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn clients_have_a_say_in_their_own_and_see_no_other() {
    let album = Album::open();
    let taken = album.take(EVE, 1);
    // The address for staff is none for a client, also for their own.
    assert_eq!(album.load(EVE, &taken), Some(ProblemCode::NotAllowed));
    let own = album.mine(EVE).remove(0).unwrap();
    assert_eq!(album.load(EVE, &own), None);
    assert_eq!(album.load(FLO, &own), NOT_FOUND);
    let eve = id::<Person>(EVE);
    for (side, expected) in [
        (Side::Staff, ProblemCode::NotAllowed),
        (Side::Themselves, ProblemCode::NotFound),
    ] {
        let sent = album.send(FLO, side, eve.as_str(), &picture(2));
        assert_eq!(code(sent), Some(expected));
    }
}

#[test]
fn clients_take_out_what_the_studio_took_and_send_another() {
    let album = Album::open();
    let taken = album.take(EVE, 1);
    assert!(album.desk.act(EVE, &RemoveMyPhoto::default()).is_ok());
    assert_eq!(album.mine(EVE), [None]);
    assert_eq!(album.load(CY, &taken), NOT_FOUND);
    assert!(album.send(EVE, Side::Themselves, "", &picture(3)).is_ok());
    assert!(album.on_record(EVE).is_some());
}

#[test]
fn whoever_looks_after_someone_does_it_for_them() {
    let album = Album::open();
    let of_gus = RemoveMyPhoto {
        person_id: Some(id(GUS)),
    };
    album.take(GUS, 1);
    assert_eq!(code(album.desk.act(EVE, &of_gus)), NOT_FOUND);
    let guardian = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book: true,
        ..SetGuardian::example()
    };
    assert!(album.desk.act(ANA, &guardian).is_ok());
    let theirs = album.mine(EVE);
    assert_eq!(theirs.len(), 2);
    assert_eq!(album.load(EVE, theirs[1].as_ref().unwrap()), None);
    assert!(album.desk.act(EVE, &of_gus).is_ok());
    assert_eq!(album.mine(EVE), [None, None]);
}

#[test]
fn a_photo_that_is_replaced_or_removed_is_deleted() {
    let album = Album::open();
    let first = album.take(EVE, 1);
    assert_eq!(album.take(EVE, 1), first);
    // What came the second time goes again.
    assert_eq!(album.kept(), [1, 1, 1]);
    let second = album.take(EVE, 2);
    assert_ne!(first, second);
    assert_eq!(album.load(CY, &first), NOT_FOUND);
    assert_eq!(album.kept(), [1, 1, 2]);
    let remove = RemovePhoto { person_id: id(EVE) };
    assert!(album.desk.act(CY, &remove).is_ok());
    assert!(album.desk.act(CY, &remove).is_ok());
    assert_eq!(album.kept(), [0, 0, 3]);
    let office = &album.desk.classes.office;
    office.works_at(after(office.now, UNTIL_KEPT), &album.files);
    assert_eq!(album.files.0.borrow().len(), 0);
}

#[test]
fn only_a_small_picture_is_taken() {
    let album = Album::open();
    let eve = id::<Person>(EVE);
    for bytes in [
        b"no picture".to_vec(),
        sized(200, 2, 1).split_off(9),
        sized(641, 2, 1),
        sized(2, 641, 1),
    ] {
        let sent = album.send(CY, Side::Staff, eve.as_str(), &bytes);
        let expected = ("picture".to_owned(), FieldCode::WrongForm);
        assert_eq!(wrong(sent), [expected]);
    }
    let nobody = album.send(CY, Side::Staff, id::<Person>(99).as_str(), &picture(1));
    assert_eq!(code(nobody), NOT_FOUND);
    assert_eq!(
        code(album.send(CY, Side::Staff, "", &picture(1))),
        NOT_FOUND
    );
    assert_eq!(album.files.0.borrow().len(), 0);
    album
        .send(CY, Side::Staff, eve.as_str(), &sized(640, 640, 1))
        .unwrap();
}

#[test]
fn a_joined_record_keeps_one_photo() {
    // Only the other has one: it goes along.
    let album = Album::open();
    album.take(FLO, 1);
    album.join(EVE, FLO);
    let photo = album.on_record(EVE).unwrap();
    assert_eq!(album.load(CY, &photo), None);
    assert_eq!(album.kept(), [1, 1, 0]);
    // Both have one: that of the record that stays is kept, and the other deleted.
    let album = Album::open();
    let kept = album.take(EVE, 1);
    album.take(FLO, 2);
    album.join(EVE, FLO);
    assert_eq!(album.on_record(EVE), Some(kept));
    assert_eq!(album.kept(), [1, 1, 1]);
}

/// What came and was not kept is gone as soon as it could no longer be.
fn nothing_is_left(album: &Album) {
    assert_eq!(album.kept(), [0, 0, 1]);
    assert_eq!(album.files.0.borrow().len(), 1);
    let office = &album.desk.classes.office;
    office.works_at(after(office.now, UNTIL_KEPT), &album.files);
    assert_eq!(album.files.0.borrow().len(), 0);
}

#[test]
fn whoever_is_erased_or_joined_meanwhile_keeps_no_photo() {
    let happenings: [fn(&Album); 2] = [|album| album.erase(EVE), |album| album.join(FLO, EVE)];
    for happens in happenings {
        for (by, side) in [(CY, Side::Staff), (EVE, Side::Themselves)] {
            let album = Album::open();
            let files = Meanwhile {
                files: &album.files,
                happens: &|| happens(&album),
                says: Written::Done(()),
            };
            let eve = id::<Person>(EVE);
            let sent = album.send_to(&files, by, (side, eve.as_str()), &picture(1));
            assert_eq!(code(sent), NOT_FOUND);
            nothing_is_left(&album);
        }
    }
}

#[test]
fn a_photo_that_may_have_arrived_is_deleted() {
    let album = Album::open();
    let files = Meanwhile {
        files: &album.files,
        happens: &|| (),
        says: Written::Maybe(ServiceFault {
            service: Service::Files,
            step: Step("files.put"),
            kind: FaultKind::Down,
            status: None,
            code: None,
            retry_after: None,
        }),
    };
    let eve = id::<Person>(EVE);
    let sent = album.send_to(&files, CY, (Side::Staff, eve.as_str()), &picture(1));
    assert_eq!(code(sent), Some(ProblemCode::ServiceUnavailable));
    nothing_is_left(&album);
}

#[test]
fn a_client_who_is_erased_has_no_photo() {
    let album = Album::open();
    album.take(EVE, 1);
    album.erase(EVE);
    assert_eq!(album.kept(), [0, 0, 0]);
    let errands = "SELECT count(*) AS n FROM erasure_errands WHERE service = 'files'";
    assert_eq!(album.count(errands), 1);
}
