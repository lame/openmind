//! Forms signed on paper: who scans them, who opens them, and that the pages stay as long as the client.

use futures_util::FutureExt as _;
use openmind_contract::bookings::{AtDesk, FindAtDesk};
use openmind_contract::erasing::ErasePerson;
use openmind_contract::forms::{
    AskedFor, ClientForms, CreateForm, FilledForm, FormCreated, FormPage, FormScanned, FormSigned,
    GetClientForm, GetMyForm, ListClientForms, NotePaperForm, PublishForm, RemoveFormScan,
    SetFormServices, SignAgain,
};
use openmind_contract::joining::JoinRecords;
use openmind_contract::people::{GetPerson, PersonRecord, SetGuardian};
use openmind_core::id::{ClientForm, FormAnswer, Person, Studio as StudioKind};
use openmind_core::media::MediaKind;
use openmind_core::picture::Picture;
use openmind_core::sign_in::after;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::Store;
use openmind_ports::service::Written;
use openmind_testkit::files::MemoryFiles;

use super::booking::{Desk, EVE, FLO};
use super::media::picture;
use super::office::{ANA, BO, CY, wrong};
use super::photos::Meanwhile;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::forms::scans::{self, ADDRESS, MY_ADDRESS, Said};
use crate::photos::UNTIL_KEPT;

const PDF: &[u8] = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n";

/// Ana owns the studio, Bo teaches, and Cy works at the desk. Eve has booked, and a form is asked.
struct Counter {
    desk: Desk,
    files: MemoryFiles,
    form: Id<ClientForm>,
    client: u8,
}

/// What an address of a page says.
fn part<'a>(address: &'a str, name: &str) -> &'a str {
    let (_, pairs) = address.split_once('?').unwrap();
    let mut pairs = pairs.split('&').map(|pair| pair.split_once('=').unwrap());
    pairs
        .find(|(key, _)| *key == name)
        .map_or("", |pair| pair.1)
}

impl Counter {
    fn open(is_about_health: bool) -> Self {
        let desk = Desk::open();
        desk.give_pass(EVE, 5);
        let mut content = CreateForm::example().content;
        content.questions[0].sensitive = is_about_health;
        let create = CreateForm {
            content: content.clone(),
            ..CreateForm::example()
        };
        let form = read::<FormCreated>(desk.act(ANA, &create)).form_id;
        let publish = PublishForm {
            form_id: form.clone(),
            content,
            sign_again: SignAgain::Everyone,
            ..PublishForm::example()
        };
        assert!(desk.act(ANA, &publish).is_ok());
        let ask_for = SetFormServices {
            form_id: form.clone(),
            asked_for: AskedFor::Everything,
            version: 2,
        };
        assert!(desk.act(ANA, &ask_for).is_ok());
        let class = desk.class("2027-01-08", 3);
        assert!(desk.book(EVE, &class).is_ok());
        Self {
            desk,
            files: MemoryFiles::default(),
            form,
            client: EVE,
        }
    }

    fn with<T>(&self, by: u8, work: impl FnOnce((&dyn Store, &dyn Files), &Ask<'_>) -> T) -> T {
        let office = &self.desk.classes.office;
        let actor = office.person(by);
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        work((&office.studio.store, &self.files), &ask)
    }

    fn send(&self, by: u8, answer: &str, pages: &[&[u8]]) -> Outcome {
        let sizes: Vec<_> = pages.iter().map(|page| page.len().to_string()).collect();
        self.send_as(by, answer, &sizes.join(","), &pages.concat())
    }

    fn send_as(&self, by: u8, answer: &str, sizes: &str, bytes: &[u8]) -> Outcome {
        let (studio, person) = (id::<StudioKind>(1), id::<Person>(self.client));
        let said = Said {
            studio: studio.as_str(),
            answer,
            person: person.as_str(),
            form: self.form.as_str(),
            edition: "1",
            sizes,
        };
        self.with(by, |kept, ask| {
            scans::upload(kept, ask, said, bytes)
                .now_or_never()
                .unwrap()
        })
    }

    fn note(&self) -> Id<FormAnswer> {
        let note = NotePaperForm {
            studio_id: id(1),
            person_id: id(EVE),
            form_id: self.form.clone(),
            edition: 1,
        };
        read::<FormSigned>(self.desk.act(CY, &note)).form_answer_id
    }

    fn form(&self, by: u8, answer: &Id<FormAnswer>) -> FilledForm {
        let asked = format!("studio_id={}&form_answer_id={answer}", id::<StudioKind>(1));
        let office = &self.desk.classes.office;
        read(office.ask::<GetClientForm>(by, pairs(&asked)))
    }

    fn own_form(&self, by: u8, answer: &Id<FormAnswer>) -> Outcome {
        let asked = format!("form_answer_id={answer}");
        let office = &self.desk.classes.office;
        office.ask::<GetMyForm>(by, pairs(&asked))
    }

    /// The bytes at an address, or why not.
    fn load(&self, by: u8, address: &str) -> Result<(MediaKind, Vec<u8>), ProblemCode> {
        let path = address.split_once('?').unwrap().0;
        let which = (
            path,
            part(address, "studio_id"),
            part(address, "form_answer_id"),
            part(address, "page_id"),
        );
        let found = self.with(by, |kept, ask| {
            scans::show(kept, ask, which).now_or_never().unwrap()
        });
        found.map_err(|failed| failed.problem.code)
    }

    /// How many forms the desk is told to get signed, and how many to scan.
    fn to_do(&self) -> [usize; 2] {
        let asked = format!(
            "studio_id={}&person_id={}",
            id::<StudioKind>(1),
            id::<Person>(EVE)
        );
        let office = &self.desk.classes.office;
        let found: AtDesk = read(office.ask::<FindAtDesk>(CY, pairs(&asked)));
        let [eve] = &found.items[..] else {
            panic!("one person");
        };
        [eve.missing_forms.len(), eve.to_scan.len()]
    }

    /// The desk loads what was sent, and in the bucket it is sealed.
    fn check_page(&self, page: &FormPage, bytes: &[u8]) {
        assert!(page.address.starts_with(ADDRESS));
        // Of a picture only what draws it, and not what else its maker wrote into it.
        let bytes = Picture::read(bytes).map_or_else(|_| bytes.to_vec(), |picture| picture.bytes);
        assert_eq!(self.load(CY, &page.address).unwrap().1, bytes);
        // The bucket alone tells nothing.
        let file = part(&page.address, "page_id").parse().unwrap();
        let whole = FilePart { file, number: 0 };
        let there = self.files.get(&whole);
        let there = there.now_or_never().unwrap().unwrap().unwrap();
        assert!(!there.windows(8).any(|part| part == &bytes[..8]));
    }

    fn remove(&self, by: u8, answer: &Id<FormAnswer>, never_signed: bool) -> Outcome {
        let remove = RemoveFormScan {
            studio_id: id(1),
            form_answer_id: answer.clone(),
            never_signed,
        };
        self.desk.act(by, &remove)
    }

    fn erase_client(&self) {
        let client = id::<Person>(self.client);
        let office = &self.desk.classes.office;
        let asked = format!("person_id={client}");
        let called = read::<PersonRecord>(office.ask::<GetPerson>(CY, pairs(&asked))).details;
        let (given, family) = (called.given_name.as_typed(), called.family_name.as_typed());
        let erase = ErasePerson {
            person_id: client,
            typed_name: format!("{given} {family}").trim().into(),
        };
        let erased = self.desk.act(ANA, &erase);
        assert!(erased.is_ok(), "{erased:?}");
    }

    fn count(&self, sql: &'static str) -> i64 {
        self.desk.classes.office.studio.count(sql)
    }

    /// How many forms are signed, how many pages and files there are, and how many wait to be deleted.
    fn kept(&self) -> [i64; 4] {
        [
            self.count("SELECT count(*) AS n FROM form_answers"),
            self.count("SELECT count(*) AS n FROM form_pages"),
            self.count("SELECT count(*) AS n FROM files"),
            self.count("SELECT count(*) AS n FROM effects WHERE kind = 'DeleteFile'"),
        ]
    }
}

#[test]
fn a_scan_signs_the_form_and_can_be_opened_again() {
    let counter = Counter::open(false);
    assert_eq!(counter.to_do(), [1, 0]);
    let (front, back) = (picture(1), picture(2));
    let sent: FormScanned = read(counter.send(CY, "", &[&front, &back, PDF]));
    assert_eq!(sent.pages, 3);
    assert_eq!(counter.to_do(), [0, 0]);
    assert_eq!(counter.kept(), [1, 3, 3, 0]);

    let form = counter.form(CY, &sent.form_answer_id);
    assert!(form.on_paper && !form.pages_hidden);
    let kinds: Vec<_> = form.pages.iter().map(|page| page.is_pdf).collect();
    assert_eq!(kinds, [false, false, true]);
    for (page, bytes) in form.pages.iter().zip([&front[..], &back, PDF]) {
        counter.check_page(page, bytes);
    }
}

#[test]
fn the_desk_may_go_on_and_scan_later() {
    let counter = Counter::open(false);
    let answer = counter.note();
    assert_eq!(counter.to_do(), [0, 1]);
    let first: FormScanned = read(counter.send(CY, answer.as_str(), &[&picture(1)]));
    assert_eq!((first.form_answer_id, first.pages), (answer.clone(), 1));
    assert_eq!(counter.to_do(), [0, 0]);
    // A page that was forgotten goes after the others.
    let more: FormScanned = read(counter.send(CY, answer.as_str(), &[&picture(2)]));
    assert_eq!(more.pages, 2);
    assert_eq!(counter.kept()[..3], [1, 2, 2]);
}

#[test]
fn what_is_sent_twice_is_kept_once() {
    let counter = Counter::open(false);
    let pages: [&[u8]; 2] = [&picture(1), &picture(2)];
    let first: FormScanned = read(counter.send(CY, "", &pages));
    let again: FormScanned = read(counter.send(CY, "", &pages));
    assert_eq!(first, again);
    // What came first is deleted: after a restore its bytes may be gone.
    assert_eq!(counter.kept(), [1, 2, 2, 2]);
    let form = counter.form(CY, &again.form_answer_id);
    for (page, bytes) in form.pages.iter().zip(pages) {
        counter.check_page(page, bytes);
    }
    // A second try with one page more is the same paper.
    let more: FormScanned = read(counter.send(CY, "", &[&picture(1), &picture(2), &picture(3)]));
    assert_eq!((more.form_answer_id, more.pages), (first.form_answer_id, 3));
}

#[test]
fn what_one_desk_noted_another_scans() {
    let counter = Counter::open(false);
    let answer = counter.note();
    let sent: FormScanned = read(counter.send(CY, "", &[&picture(1)]));
    assert_eq!(sent.form_answer_id, answer);
    assert_eq!(counter.to_do(), [0, 0]);
    // Another paper is another signature.
    let other: FormScanned = read(counter.send(CY, "", &[&picture(2)]));
    assert_ne!(other.form_answer_id, answer);
}

#[test]
fn no_more_pages_than_a_form_can_have() {
    let counter = Counter::open(false);
    let pages: Vec<_> = (0..31)
        .map(|at| [PDF, &[at][..], b"%%EOF"].concat())
        .collect();
    let pages: Vec<_> = pages.iter().map(Vec::as_slice).collect();
    assert_eq!(wrong(counter.send(CY, "", &pages))[0].0, "pages");
    let sent: FormScanned = read(counter.send(CY, "", &pages[..30]));
    let one_more = counter.send(CY, sent.form_answer_id.as_str(), &pages[30..]);
    assert_eq!(wrong(one_more)[0].0, "pages");
    assert_eq!(counter.kept()[..3], [1, 30, 30]);
}

#[test]
fn a_later_address_from_the_desk_does_not_open_the_scans() {
    let counter = Counter::open(true);
    read::<FormScanned>(counter.send(CY, "", &[&picture(1)]));
    let office = &counter.desk.classes.office;
    let shut = |person: u8| {
        let mut shut = None;
        let looked = office.studio.store.look(&mut |repos| {
            shut = Some(repos.people().is_shut(&id(person))?);
            Ok(())
        });
        assert!(looked.is_ok());
        shut.unwrap()
    };
    assert!(shut(EVE));
    assert!(!shut(FLO));
}

#[test]
fn whoever_is_erased_meanwhile_keeps_no_page() {
    let mut counter = Counter::open(false);
    counter.client = FLO;
    let flo = id::<Person>(FLO);
    let studio = id::<StudioKind>(1);
    let page = picture(1);
    let size = page.len().to_string();
    let said = Said {
        studio: studio.as_str(),
        answer: "",
        person: flo.as_str(),
        form: counter.form.as_str(),
        edition: "1",
        sizes: &size,
    };
    let files = Meanwhile {
        files: &counter.files,
        happens: &|| counter.erase_client(),
        says: Written::Done(()),
    };
    let sent = counter.with(CY, |(store, _), ask| {
        let sent = scans::upload((store, &files), ask, said, &page);
        sent.now_or_never().unwrap()
    });
    assert_eq!(code(sent), Some(ProblemCode::NotFound));
    assert_eq!(counter.kept(), [0, 0, 0, 1]);
    let office = &counter.desk.classes.office;
    office.works_at(after(office.now, UNTIL_KEPT), &counter.files);
    assert_eq!(counter.files.0.borrow().len(), 0);
}

#[test]
fn a_guardian_sees_only_scans_without_health_questions() {
    for is_about_health in [false, true] {
        let counter = Counter::open(is_about_health);
        let sent: FormScanned = read(counter.send(CY, "", &[&picture(1)]));
        let guardian = SetGuardian {
            guardian_id: id(FLO),
            dependent_id: id(EVE),
            can_book: true,
            can_pay: false,
        };
        assert!(counter.desk.act(CY, &guardian).is_ok());
        let form: FilledForm = read(counter.own_form(FLO, &sent.form_answer_id));
        assert_eq!(form.pages_hidden, is_about_health);
        assert_eq!(form.pages.is_empty(), is_about_health);
        for page in form.pages {
            assert!(counter.load(FLO, &page.address).is_ok());
        }
    }
}

#[test]
fn a_joined_record_keeps_its_scans() {
    let mut counter = Counter::open(false);
    counter.client = FLO;
    let sent: FormScanned = read(counter.send(CY, "", &[&picture(1)]));
    let join = JoinRecords {
        keep_id: id(EVE),
        other_id: id(FLO),
    };
    assert!(counter.desk.act(ANA, &join).is_ok());
    let form = counter.form(CY, &sent.form_answer_id);
    counter.check_page(&form.pages[0], &picture(1));
    let whose = "SELECT count(*) AS n FROM files JOIN form_answers USING (person_id)";
    assert_eq!(counter.count(whose), 1);
}

#[test]
fn health_answers_on_paper_are_for_few() {
    let counter = Counter::open(true);
    let sent: FormScanned = read(counter.send(CY, "", &[&picture(1)]));
    let answer = sent.form_answer_id;
    let form = counter.form(ANA, &answer);
    let address = &form.pages[0].address;
    for by in [ANA, BO] {
        assert!(counter.load(by, address).is_ok());
    }
    let at_desk = counter.form(CY, &answer);
    assert!(at_desk.pages.is_empty() && at_desk.pages_hidden);
    assert_eq!(counter.load(CY, address), Err(ProblemCode::NotFound));

    let own: FilledForm = read(counter.own_form(EVE, &answer));
    let address = &own.pages[0].address;
    assert!(address.starts_with(MY_ADDRESS));
    assert!(counter.load(EVE, address).is_ok());
    assert!(counter.own_form(FLO, &answer).is_err());
    assert!(counter.load(FLO, address).is_err());
    // Who works here sees no more at the address for clients.
    assert!(counter.load(CY, address).is_err());
}

#[test]
fn only_the_desk_sends_and_only_whole_pages_count() {
    let counter = Counter::open(false);
    let page = picture(1);
    assert_eq!(
        code(counter.send(BO, "", &[&page])),
        Some(ProblemCode::NotAllowed)
    );
    assert_eq!(
        code(counter.send(EVE, "", &[&page])),
        Some(ProblemCode::NotAllowed)
    );
    let wrongs = [
        counter.send(CY, "", &[b"<html>"]),
        counter.send(CY, "", &[&page, b"%PDF-1.7 cut off"]),
        counter.send(CY, "", &[]),
        counter.send_as(CY, "", "5,x", &page),
        counter.send_as(CY, "", "99999999", &page),
        counter.send_as(CY, "", &(page.len() - 1).to_string(), &page),
    ];
    for outcome in wrongs {
        assert_eq!(wrong(outcome)[0].0, "pages");
    }
    assert_eq!(counter.kept(), [0, 0, 0, 0]);
}

#[test]
fn a_manager_removes_the_paper_of_someone_else() {
    let counter = Counter::open(false);
    let sent: FormScanned = read(counter.send(CY, "", &[&picture(1)]));
    let by_desk = counter.remove(CY, &sent.form_answer_id, false);
    assert_eq!(code(by_desk), Some(ProblemCode::NotAllowed));
    assert!(counter.remove(ANA, &sent.form_answer_id, false).is_ok());
    assert_eq!(counter.kept(), [1, 0, 0, 1]);
    assert_eq!(counter.to_do(), [0, 1]);
    let told = "SELECT count(*) AS n FROM events WHERE kind = 'FormScanRemoved'";
    assert_eq!(counter.count(told), 1);

    // Eve never signed: it was somebody else's.
    assert!(counter.remove(ANA, &sent.form_answer_id, true).is_ok());
    assert_eq!(counter.kept()[..3], [0, 0, 0]);
    assert_eq!(counter.to_do(), [1, 0]);
}

#[test]
fn the_pages_go_with_the_client() {
    let mut counter = Counter::open(false);
    // Eve has still booked something.
    counter.client = FLO;
    read::<FormScanned>(counter.send(CY, "", &[&picture(1), &picture(2)]));
    let office = &counter.desk.classes.office;
    let flo = id::<Person>(FLO);
    let asked = format!("studio_id={}&person_id={flo}", id::<StudioKind>(1));
    let forms: ClientForms = read(office.ask::<ListClientForms>(CY, pairs(&asked)));
    assert_eq!(forms.signed[0].pages, 2);
    counter.erase_client();
    assert_eq!(counter.kept()[..3], [0, 0, 0]);
    let errands = "SELECT count(*) AS n FROM erasure_errands WHERE service = 'files'";
    assert_eq!(counter.count(errands), 2);
}
