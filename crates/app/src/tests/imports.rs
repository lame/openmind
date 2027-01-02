//! A studio is brought over from made-up files, over the real SQL.

use std::collections::BTreeMap;
use std::rc::Rc;

use futures_util::FutureExt as _;
use openmind_adapters::old_systems::AllOldSystems;
use openmind_contract::gift_cards::UseGiftCardForClient;
use openmind_contract::imports::{
    CutOver, DecideImportNames, DecidedName, GetImport, ImportFileInfo, ImportFileStarted,
    ImportInfo, ImportRows, ImportStarted, ImportView, ImportWork, ListImportRows, ListPastVisits,
    PastVisits, RunImport, SetImportFile, StartImport, StartImportFile,
};
use openmind_contract::sign_in::Token;
use openmind_core::access::OwnWork;
use openmind_core::backup::Line;
use openmind_core::gift_card::code_from_elsewhere;
use openmind_core::id::{Import, Person, StoredFile, Studio};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::{ImportState, Layout, Measure};
use openmind_core::import::record::Record;
use openmind_core::import::{
    ImportPart, ImportSource, NameDecision, NameKind, PastOutcome, TroubleKind,
};
use openmind_core::keys::{Purpose, token_hash};
use openmind_ports::backups::Copier as _;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::repos::Store;
use openmind_ports::service::{FaultKind, Written};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::{MemoryFiles, faults_in};
use openmind_testkit::mindbody::FakeMindbody;

use super::cards::world;
use super::office::{ANA, BO, Office, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::imports::files::take_part;
use crate::imports::job;
use crate::sealed::Sealed;

/// The clock of the office says 2027-01-05, 09:00 in New York.
const PEOPLE: &str = "Client ID,First Name,Last Name,Email,Mobile Phone,Birth Date,Tags\n\
    100,Eve,Hill,eve@example.com,(305) 555-0101,3/14/1990,Regular\n\
    101,Flo,Ives,flo@example.com,,,\n\
    102,Gus,Jay,gus@example.com,,1/31/1985,\"Regular, VIP\"\n";
const PASSES: &str = "Client ID,Pricing Option,Remaining,Count,Purchase Date,Expiration Date,Amount Paid\n\
    100,Ten classes,7,10,12/1/2026,3/1/2027,$200.00\n\
    101,Ten classes,0,10,6/1/2026,3/1/2027,$200.00\n\
    102,Ten classes,5,10,6/1/2026,12/1/2026,$200.00\n";
const MEMBERS: &str = "Client ID,Membership,Price,Next Billing Date,Billing Cycle,Status\n\
    101,Unlimited,$155.00,1/20/2027,Monthly,Active\n";
const CREDIT: &str = "Client ID,Account Balance\n100,25.50\n102,-10.00\n";
const GIFTS: &str = "Gift Card Number,Remaining Balance\nABC-123,50.00\n";
const CLASSES: &str = "Class Name,Class Date,Start Time,End Time,Staff,Capacity\n\
    Flow,1/6/2027,6:00 PM,7:00 PM,Ana Diaz,12\n\
    Flow,1/13/2027,6:00 PM,7:00 PM,Ana Diaz,12\n";
const BOOKINGS: &str = "Client ID,Class Name,Class Date,Start Time,Status\n\
    100,Flow,1/6/2027,6:00 PM,Booked\n\
    101,Flow,1/6/2027,6:00 PM,Booked\n";
const VISITS: &str = "Client ID,Class Name,Visit Date,Visit Time,Visit Status\n\
    100,Flow,12/2/2026,6:00 PM,Attended\n";
const SALES: &str = "Client ID,Item Name,Sale Date,Total,Payment Method\n\
    100,Ten classes,12/1/2026,200.00,Visa\n100,Ten classes,12/1/2026,200.00,Visa\n";

const ALL: &[(ImportPart, &str)] = &[
    (ImportPart::People, PEOPLE),
    (ImportPart::Passes, PASSES),
    (ImportPart::Memberships, MEMBERS),
    (ImportPart::Credit, CREDIT),
    (ImportPart::GiftCards, GIFTS),
    (ImportPart::Sessions, CLASSES),
    (ImportPart::Bookings, BOOKINGS),
    (ImportPart::PastVisits, VISITS),
    (ImportPart::PastSales, SALES),
];

mod across;
mod answers;
mod direct;
mod edges;
mod heard;
mod joined;
mod lines;
mod practice;
mod saved_cards;
mod soon;

pub(super) use direct::connected as direct_connected;
pub(super) use heard::{
    connection as notice_connection, created as notice_created, deliver as notice_deliver,
    kept_notices as notice_count, put_key as notice_put_key,
};

pub(super) fn brought_moving() -> Moving {
    Moving::brought()
}

pub(super) struct Moving {
    pub office: Office,
    files: MemoryFiles,
    import: Id<Import>,
    /// The studio as it is in the old system.
    old: Rc<FakeMindbody>,
    systems: AllOldSystems,
}

impl Moving {
    pub(super) fn begin() -> Self {
        Self::begin_from(ImportSource::Mindbody)
    }

    pub fn begin_from(source: ImportSource) -> Self {
        Self::begin_in(Office::open(), source)
    }

    fn begin_in(office: Office, source: ImportSource) -> Self {
        Self::begin_at(office, source, Id::example(1))
    }

    pub(super) fn begin_at(office: Office, source: ImportSource, studio: Id<Studio>) -> Self {
        let start = StartImport {
            studio_id: studio,
            source,
        };
        let started: ImportStarted = read(office.act(ANA, &start));
        let clock = Rc::new(SetClock::at(office.now));
        let old = Rc::new(FakeMindbody::new(Rc::clone(&clock)));
        let http = Rc::<FakeMindbody>::clone(&old);
        Self {
            systems: AllOldSystems::new(&world(http, &clock)),
            old,
            office,
            files: MemoryFiles::default(),
            import: started.import_id,
        }
    }

    pub(super) fn kept(&self) -> (&dyn Store, &dyn Files) {
        (&self.office.studio.store, &self.files)
    }

    fn part(&self, file: &Id<StoredFile>, number: u32, bytes: &[u8]) -> Outcome {
        let actor = self.office.person(ANA);
        let ask = Ask {
            now: self.office.now,
            ..self.office.studio.ask(&actor)
        };
        let to = (file.as_str(), &*number.to_string());
        let kept = self.kept();
        let taken = take_part(kept, &ask, to, bytes.to_vec()).now_or_never();
        taken.unwrap()
    }

    fn sends(&self, text: &str) -> Id<StoredFile> {
        let start = StartImportFile {
            import_id: self.import.clone(),
            name: "made-up.csv".into(),
            bytes: u32::try_from(text.len()).unwrap().into(),
        };
        let started: ImportFileStarted = read(self.office.act(ANA, &start));
        assert_eq!(started.parts, 1);
        self.part(&started.file_id, 0, text.as_bytes()).unwrap();
        started.file_id
    }

    /// Sends a file and says that it is what it seems to be.
    pub fn brings(&self, part: ImportPart, text: &str) {
        let file_id = self.sends(text);
        let file = self.file(&file_id);
        let mut layout = file.likely.unwrap();
        if layout.part != part {
            layout.part = part;
            layout.columns = file.fits[&part].clone();
        }
        layout.writing.country_code = Some("1".to_owned());
        let layout = Some(layout);
        let set = self.office.act(ANA, &SetImportFile { file_id, layout });
        assert!(set.is_ok(), "{part:?}: {set:?}");
    }

    fn file(&self, id: &Id<StoredFile>) -> ImportFileInfo {
        let mut files = self.view().files.into_iter();
        files.find(|file| file.file_id == *id).unwrap()
    }

    pub(super) fn view(&self) -> ImportInfo {
        let view: ImportView = read(self.office.look::<GetImport>(ANA));
        view.import.unwrap()
    }

    fn runs(&self, work: ImportWork) -> Outcome {
        let run = RunImport {
            import_id: self.import.clone(),
            work,
            visits_taken_when_booked: None,
        };
        self.office.act(ANA, &run)
    }

    /// All that waits in the background.
    fn works(&self) {
        let actor = Actor::Job(OwnWork::TimedJobs);
        let ask = Ask {
            now: self.office.now,
            ..self.office.studio.ask(&actor)
        };
        for _ in 0..500 {
            let kept = self.kept();
            let next = job::run_due(kept, &self.systems, &ask)
                .now_or_never()
                .unwrap()
                .unwrap();
            if next > ask.now {
                return;
            }
        }
        panic!("it never ends: {:?}", self.view().busy);
    }

    pub fn does(&self, work: ImportWork) -> ImportInfo {
        let started = self.runs(work);
        assert!(started.is_ok(), "{started:?}");
        self.works();
        let view = self.view();
        assert_eq!((view.busy, &view.fault), (None, &None));
        view
    }

    /// Makes what can be made, and takes the first of ours for the rest.
    pub fn decides(&self) -> ImportInfo {
        let names = self.view().names.into_iter();
        let names = names.filter(|name| name.decision == NameDecision::Open);
        let names = names.map(|name| DecidedName {
            decision: match &name.our_id {
                Some(_) => NameDecision::Ours,
                None => NameDecision::Create,
            },
            kind: name.kind,
            plain: name.plain,
            our_id: name.our_id,
        });
        let decide = DecideImportNames {
            import_id: self.import.clone(),
            names: names.collect(),
        };
        let decided = self.office.act(ANA, &decide);
        assert!(decided.is_ok(), "{decided:?}");
        self.works();
        self.view()
    }

    pub(super) fn rows(&self, part: ImportPart) -> ImportRows {
        let part = serde_json::to_string(&part).unwrap();
        let part = part.trim_matches('"').to_owned();
        let asked = format!("import_id={}&part={part}", self.import);
        read(self.office.ask::<ListImportRows>(ANA, pairs(&asked)))
    }

    fn does_undo(&self) -> bool {
        self.runs(ImportWork::Undo).unwrap();
        self.works();
        let view: ImportView = read(self.office.look::<GetImport>(ANA));
        view.import.is_none()
    }

    /// All that the studio knows, by table.
    pub(super) fn all(&self) -> BTreeMap<String, Vec<String>> {
        everything(&self.office)
    }

    fn all_read() -> (Self, ImportInfo) {
        let moving = Self::begin();
        for (part, text) in ALL {
            moving.brings(*part, text);
        }
        moving.does(ImportWork::Read);
        let view = moving.decides();
        (moving, view)
    }
}

/// All that the studio knows, by table.
fn everything(office: &Office) -> BTreeMap<String, Vec<String>> {
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut table = String::new();
    let copied = office.studio.store.copy_out(&mut |line| {
        match line {
            Line::Table { name, .. } => name.clone_into(&mut table),
            Line::Row(row) => all.entry(table.clone()).or_default().push(row.to_owned()),
            Line::Stock { .. } => {}
            Line::Change { .. } => panic!("nothing changes meanwhile"),
        }
        Ok(())
    });
    copied.unwrap();
    all
}

/// Counts by thing and by what becomes of it, in one line.
pub(super) fn counted(view: &ImportInfo) -> String {
    let counts = view.counts.iter();
    let counts = counts.map(|one| format!("{:?} {:?} {}", one.part, one.verdict, one.rows));
    counts.collect::<Vec<_>>().join(", ")
}

pub(super) fn off(view: &ImportInfo) -> Vec<(Measure, i64, i64)> {
    let off = view.compared.iter().filter(|one| one.is_off());
    off.map(|one| (one.measure, one.theirs, one.ours)).collect()
}

fn found(rows: &ImportRows) -> Vec<(TroubleKind, Field)> {
    let troubles = rows.items.iter().flat_map(|row| &row.troubles);
    troubles.map(|one| (one.kind, one.field)).collect()
}

/// Our own notes about the import, and not what it made of the studio.
const ABOUT_IT: &[&str] = &[
    "command_receipts",
    "effects",
    "events",
    "import_files",
    "import_names",
    "practice_readings",
    "import_rows",
    "imports",
    "jobs",
    "own_address",
];

fn of_the_studio(mut all: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    all.retain(|table, _| !ABOUT_IT.contains(&table.as_str()));
    all
}

/// Passes of memberships are laid again each time, so they get other ids.
fn without_new_ids(all: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    let mask = |row: &String| {
        let words = row.split('"').map(|word| {
            let is_laid = word.starts_with("pas_") || word.starts_with("use_");
            if is_laid { "laid" } else { word }
        });
        words.collect::<Vec<_>>().join("\"")
    };
    let mut all = all;
    for (table, rows) in &mut all {
        for row in rows.iter_mut() {
            *row = mask(row);
            if table == "memberships" {
                // Its version.
                row.truncate(row.rfind(',').unwrap());
            }
        }
        rows.sort();
    }
    all
}

#[test]
fn what_will_come_over_is_known_before_anything_changes() {
    let office = Office::open();
    let before = of_the_studio(everything(&office));
    let (moving, view) = Moving::all_read();
    assert_eq!(of_the_studio(moving.all()), before);
    assert_eq!(view.state, ImportState::Open);
    assert_eq!(
        counted(&view),
        "People Create 3, Credit Create 1, Credit Problem 1, GiftCards Create 1, \
         Passes Create 2, Passes Over 1, Memberships Create 1, Sessions Create 2, \
         Bookings Create 2, PastVisits Create 1, PastSales Create 2"
    );
    let owes = moving.rows(ImportPart::Credit);
    assert_eq!(found(&owes), [(TroubleKind::NotSupported, Field::Amount)]);
}

#[test]
fn both_systems_say_the_same_afterwards_and_a_second_run_changes_nothing() {
    let (moving, _) = Moving::all_read();
    let view = moving.does(ImportWork::Apply);
    assert_eq!(view.state, ImportState::Applied);
    // The client who owes ten dollars has to be looked at.
    assert_eq!(off(&view), [(Measure::Credit, 1550, 2550)]);
    assert_eq!(view.compared.len(), 7);
    let once = moving.all();
    for (part, text) in ALL {
        moving.brings(*part, text);
    }
    let again = moving.does(ImportWork::Read);
    assert_eq!(counted(&again), counted(&view));
    assert_eq!(again.files.len(), ALL.len() + 2);
    let again = moving.does(ImportWork::Apply);
    assert_eq!(again.compared, view.compared);
    assert_eq!(
        without_new_ids(of_the_studio(moving.all())),
        without_new_ids(of_the_studio(once))
    );
}

#[test]
fn all_of_it_can_be_undone() {
    let before = of_the_studio(everything(&Office::open()));
    let (moving, _) = Moving::all_read();
    moving.does(ImportWork::Apply);
    assert!(of_the_studio(moving.all()).len() > before.len());
    assert!(moving.does_undo());
    let mut after = of_the_studio(moving.all());
    // Staff may use them by now, and they say nothing about anyone.
    assert_eq!(after.remove("tags").map(|tags| tags.len()), Some(2));
    assert_eq!(after, before);
    let kept = moving.all();
    assert!(!kept.contains_key("import_rows") && !kept.contains_key("import_files"));
    // And begun again.
    assert!(moving.office.act(ANA, &StartImport::example()).is_ok());
}

impl Moving {
    pub fn applied() -> Self {
        let (moving, _) = Self::all_read();
        moving.does(ImportWork::Apply);
        moving
    }

    fn cuts_over(&self, note: Option<&str>, off: Option<&str>) -> Outcome {
        let cut_over = CutOver {
            import_id: self.import.clone(),
            autopay_off_on: off.map(|day| day.parse().unwrap()),
            note: note.map(Into::into),
            lines: None,
        };
        self.office.act(ANA, &cut_over)
    }

    pub fn moves(&self, note: &str) {
        let moved = self.cuts_over(Some(note), Some("2027-01-05"));
        assert!(moved.is_ok(), "{moved:?}");
        self.works();
        assert_eq!(self.view().state, ImportState::Moved);
    }

    fn holds(&self, account: &str) -> i64 {
        self.office.studio.holds(account)
    }

    pub(super) fn counts(&self, sql: &'static str) -> i64 {
        self.office.studio.count(sql)
    }

    pub(super) fn at(&mut self, now: &str) {
        self.office.now = now.parse().unwrap();
        self.office.run_jobs();
        self.works();
    }

    /// Reads this instead of what was there, and brings it over.
    fn catches_up(&self, part: ImportPart, text: &str) -> ImportInfo {
        self.brings(part, text);
        self.does(ImportWork::Read);
        self.does(ImportWork::Apply)
    }
}

#[test]
fn the_move_needs_a_reason_for_what_differs_and_the_end_of_the_old_bills() {
    let moving = Moving::applied();
    let missing = |field: &str| (field.to_owned(), FieldCode::WrongForm);
    let both = [missing("note"), missing("autopay_off_on")];
    assert_eq!(wrong(moving.cuts_over(None, None)), both);
    // Tomorrow is right when the old system charged this morning, and later it still charges.
    let early = moving.cuts_over(Some("Gus pays."), Some("2027-01-07"));
    assert_eq!(wrong(early), [missing("autopay_off_on")]);
    assert_eq!(moving.holds("client_credit"), 0);
}

#[test]
fn the_books_begin_with_what_clients_still_have_to_get() {
    let moving = Moving::applied();
    moving.moves("Gus pays the ten dollars in cash.");
    let accounts = [
        "deferred_revenue",
        "gift_card_liability",
        "client_credit",
        "opening_equity",
    ];
    // 160 for eight visits, and 75 for half a month.
    let held = accounts.map(|account| moving.holds(account));
    assert_eq!(held, [-23_500, -5_000, -2_550, 31_050]);
    let refused = moving.runs(ImportWork::Undo);
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
}

#[test]
fn nobody_is_billed_before_a_person_says_so() {
    let mut moving = Moving::applied();
    moving.moves("Gus pays.");
    // The member is due on the 20th.
    moving.at("2027-01-21T14:00:00Z");
    let billed = "SELECT count(*) AS n FROM billing_periods WHERE number > 1";
    assert_eq!((moving.counts(billed), moving.view().bills_wait), (0, true));
    assert!(moving.runs(ImportWork::StartBilling).is_ok());
    moving.office.run_jobs();
    assert_eq!(
        (moving.counts(billed), moving.view().bills_wait),
        (1, false)
    );
    assert!(moving.runs(ImportWork::StartBilling).is_err());
}

#[test]
fn a_later_reading_brings_what_changed() {
    let moving = Moving::applied();
    let people = PEOPLE.replace("eve@example.com", "eve.hill@example.com");
    moving.brings(ImportPart::People, &people);
    let bookings = BOOKINGS.replace("101,Flow,1/6", "102,Flow,1/13");
    moving.brings(ImportPart::Bookings, &bookings);
    moving.brings(
        ImportPart::Passes,
        &PASSES.replace("classes,7", "classes,6"),
    );
    moving.brings(
        ImportPart::GiftCards,
        "Gift Card Number,Balance\nXYZ-9,20.00\n",
    );
    let view = moving.does(ImportWork::Read);
    assert_eq!(
        counted(&view),
        "People Update 1, People Same 2, Credit Same 1, Credit Problem 1, GiftCards Create 1, \
         GiftCards Gone 1, Passes Update 1, Passes Gone 1, Passes Over 1, Memberships Same 1, \
         Sessions Same 2, Bookings Create 1, Bookings Same 1, Bookings Gone 1, PastVisits Same 1, \
         PastSales Same 2"
    );
    // Nothing is gone yet, because nobody said to go on.
    let cards = "SELECT count(*) AS n FROM gift_cards";
    assert_eq!(moving.counts(cards), 1);
    let view = moving.does(ImportWork::Apply);
    assert_eq!(off(&view), [(Measure::Credit, 1550, 2550)]);
    assert_eq!(moving.counts(cards), 1);
    // Gus has no pass that pays for the class.
    let booked = moving.rows(ImportPart::Bookings);
    assert!(found(&booked).contains(&(TroubleKind::Missing, Field::PassId)));
    let addresses = "SELECT count(*) AS n FROM contact_points WHERE value LIKE 'eve%'";
    assert_eq!(moving.counts(addresses), 1);
}

impl Moving {
    /// Only these files, with what can be made made.
    fn with(files: &[(ImportPart, &str)]) -> (Self, ImportInfo) {
        let moving = Self::begin();
        for (part, text) in files {
            moving.brings(*part, text);
        }
        let view = moving.does(ImportWork::Read);
        let has_names = !view.names.is_empty();
        let view = if has_names { moving.decides() } else { view };
        (moving, view)
    }

    fn eve(&self) -> Id<Person> {
        let eve = "SELECT person_id AS id FROM people WHERE given_name = 'Eve'";
        let mut found = Vec::new();
        let read: Result<_, DbFault> = self.office.studio.store.0.transact(|tx| {
            found = tx.rows(eve, &[], |row| row.text("id"))?;
            Ok(())
        });
        read.unwrap();
        found.remove(0).parse().unwrap()
    }

    fn words(&self, table: &str) -> String {
        self.all().remove(table).unwrap_or_default().join("\n")
    }
}

#[test]
fn a_file_comes_in_parts_in_their_order() {
    let moving = Moving::begin();
    let start = StartImportFile {
        import_id: moving.import.clone(),
        name: "people.csv".into(),
        bytes: (1_048_576 + 5).into(),
    };
    let refused = moving.office.act(BO, &start);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let started: ImportFileStarted = read(moving.office.act(ANA, &start));
    assert_eq!((started.part_bytes, started.parts), (1_048_576, 2));
    let file = &started.file_id;
    let sends = |number, bytes: &[u8]| moving.part(file, number, bytes);
    let mut first = b"Email,First Name\n".to_vec();
    first.resize(1_048_576, b'\n');
    let wrong_form = [("part".to_owned(), FieldCode::WrongForm)];
    assert_eq!(wrong(sends(1, b"a@b,c")), wrong_form);
    assert_eq!(wrong(sends(0, b"short")), wrong_form);
    // The second time, because the answer was lost.
    let twice = [sends(0, &first), sends(0, &first)];
    assert!(twice.iter().all(Result::is_ok), "{twice:?}");
    assert!(!moving.file(file).complete);
    assert_eq!(wrong(moving.runs(ImportWork::Read)).len(), 1);
    assert!(sends(1, b"a@b,c").is_ok());
    let now = moving.file(file);
    assert_eq!((now.complete, now.headers.len()), (true, 2));
}

impl Moving {
    fn sets(&self, file_id: &Id<StoredFile>, layout: Option<&Layout>) -> Outcome {
        let set = SetImportFile {
            file_id: file_id.clone(),
            layout: layout.cloned(),
        };
        self.office.act(ANA, &set)
    }
}

/// Whether these bytes hold a word of a made-up client.
fn tells(bytes: &[u8]) -> bool {
    [b"example.com".as_slice(), b"Client ID", b"Eve,Hill"]
        .iter()
        .any(|word| bytes.windows(word.len()).any(|piece| piece == *word))
}

#[test]
fn the_bucket_alone_tells_nothing_about_the_clients() {
    let moving = Moving::begin();
    assert!(tells(PEOPLE.as_bytes()));
    moving.brings(ImportPart::People, PEOPLE);
    let kept = moving.files.0.borrow();
    assert_eq!(kept.len(), 1);
    assert!(!kept.values().any(|bytes| tells(bytes)));
}

#[test]
fn a_file_that_was_changed_in_the_bucket_stops_the_reading_and_says_so() {
    let moving = Moving::begin();
    moving.brings(ImportPart::People, PEOPLE);
    for bytes in moving.files.0.borrow_mut().values_mut() {
        *bytes.last_mut().unwrap() ^= 1;
    }
    assert!(moving.runs(ImportWork::Read).is_ok());
    moving.works();
    let view = moving.view();
    assert_eq!(
        (view.busy, view.fault.as_deref()),
        (None, Some("unreadable_file"))
    );
    assert_eq!(moving.rows(ImportPart::People).items.len(), 0);
}

#[test]
fn a_part_opens_only_as_it_was_kept_and_in_its_place() {
    let moving = Moving::begin();
    let actor = moving.office.person(ANA);
    let ask = &moving.office.studio.ask(&actor);
    let files = &moving.files;
    let sealed = Sealed::new(files, ask, Purpose::ImportFile);
    assert_eq!(faults_in(&sealed).now_or_never(), Some(String::new()));

    let part = |file, number| FilePart {
        file: Id::example(file),
        number,
    };
    let text = PEOPLE.as_bytes().to_vec();
    let put = sealed.put(&part(1, 0), text.clone()).now_or_never();
    assert_eq!(put, Some(Written::Done(())));
    let [whole] = &files.0.borrow().values().cloned().collect::<Vec<_>>()[..] else {
        panic!("one part");
    };
    let mut changed = whole.clone();
    *changed.last_mut().unwrap() ^= 1;
    // Moved elsewhere, changed, cut short, or written by someone without the key.
    for (place, bytes) in [
        (part(1, 1), whole.clone()),
        (part(2, 0), whole.clone()),
        (part(1, 0), changed),
        (part(1, 0), whole[..20].to_vec()),
        (part(1, 0), text),
    ] {
        let _ = files.put(&place, bytes).now_or_never();
        let read = sealed.get(&place).now_or_never().unwrap();
        assert_eq!(read.unwrap_err().kind, FaultKind::ChangedFormat);
    }
}

#[test]
fn a_person_says_what_a_file_is_about() {
    let moving = Moving::begin();
    let file = moving.sends("Client ID,Pricing Option,Remaining\n100,Ten,7\n");
    let known = moving.file(&file);
    let likely = known.likely.unwrap();
    assert_eq!((likely.part, known.layout), (ImportPart::Passes, None));
    let mut beyond = likely.clone();
    beyond.columns.insert(Field::Price, 3);
    let mut lacks = likely.clone();
    lacks.columns.remove(&Field::VisitsLeft);
    for (layout, field, code) in [
        (beyond, "layout", FieldCode::WrongForm),
        (lacks, "visits_left", FieldCode::Missing),
    ] {
        let refused = [(field.to_owned(), code)];
        assert_eq!(wrong(moving.sets(&file, Some(&layout))), refused);
    }
    assert_eq!(wrong(moving.runs(ImportWork::Read)).len(), 1);
    assert!(moving.sets(&file, Some(&likely)).is_ok());
    assert!(moving.runs(ImportWork::Read).is_ok());
    // While it is read, everything stays.
    let refused = moving.sets(&file, None);
    assert_eq!(code(refused), Some(ProblemCode::WrongMoment));
    moving.works();
    let refused = moving.sets(&file, Some(&likely));
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
}

#[test]
fn a_file_that_is_no_table_can_only_be_taken_away() {
    let moving = Moving::begin();
    let file = moving.sends("not a table");
    assert!(moving.file(&file).likely.is_none());
    assert!(moving.sets(&file, None).is_ok());
    assert_eq!(moving.view().files.len(), 0);
}

#[test]
fn a_row_that_cannot_be_read_is_named_and_the_others_come() {
    let people = "Client ID,First Name,Email,Birth Date\n\
        1,Eve,eve@example.com,yesterday\n2,Flo,not an address,\n2,Flora,flo@example.com,\n\
        3,Gus,gus@example.com,\n3,Gus,gus@example.com,\n";
    let passes = "Client ID,Pricing Option,Remaining,Expiration Date\n\
        1,Ten,seven,\n3,Ten,7,sometime\n9,Ten,7,\n3,Ten,7,\n";
    let (moving, view) =
        Moving::with(&[(ImportPart::People, people), (ImportPart::Passes, passes)]);
    assert_eq!(
        counted(&view),
        "People Create 2, People Problem 1, Passes Create 1, Passes Problem 3"
    );
    let people = moving.rows(ImportPart::People);
    assert_eq!(
        found(&people),
        [
            (TroubleKind::Unreadable, Field::BornOn),
            (TroubleKind::Unreadable, Field::Email),
            (TroubleKind::Repeated, Field::PersonId),
        ]
    );
    let passes = found(&moving.rows(ImportPart::Passes));
    for expected in [
        (TroubleKind::Unreadable, Field::VisitsLeft),
        (TroubleKind::Unreadable, Field::ExpiresOn),
        (TroubleKind::Unknown, Field::PersonId),
        // It comes over, but is worth nothing in the books.
        (TroubleKind::Missing, Field::ValueLeft),
    ] {
        assert!(passes.contains(&expected), "{expected:?} in {passes:?}");
    }
    let view = moving.does(ImportWork::Apply);
    assert_eq!(moving.counts("SELECT count(*) AS n FROM entitlements"), 1);
    assert!(off(&view).contains(&(Measure::People, 3, 2)));
}

#[test]
fn a_client_we_know_is_linked_and_stays_after_an_undo() {
    let moving = Moving::begin();
    moving.office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary, verified_at)
         VALUES ('cnt_00000000090000000000000000',
           'per_00000000020000000000000000', 'email', 'bo@example.com', 1, 1, 0);",
    );
    let text = "Client ID,First Name,Last Name,Email,Birth Date\n\
        7,Bo,Eng,BO@example.com,2/3/1980\n8,Al,Eng,bo@example.com,\n";
    moving.brings(ImportPart::People, text);
    assert_eq!(
        counted(&moving.does(ImportWork::Read)),
        "People Create 1, People Link 1"
    );
    moving.does(ImportWork::Apply);
    // Someone else of the family has the same address.
    assert_eq!(moving.counts("SELECT count(*) AS n FROM people"), 5);
    assert!(moving.words("people").contains("1980-02-03"));
    assert!(moving.does_undo());
    assert!(moving.words("people").contains("\"Bo\",\"Eng\""));
}

#[test]
fn what_staff_changed_here_is_not_overwritten() {
    let moving = Moving::applied();
    moving
        .office
        .studio
        .script("UPDATE people SET given_name = 'Evelyn' WHERE given_name = 'Eve'");
    let text = PEOPLE.replace("Eve,", "Eva,").replace("Flo,", "Flora,");
    let view = moving.catches_up(ImportPart::People, &text);
    assert_eq!(view.state, ImportState::Applied);
    let people = moving.words("people");
    assert!(people.contains("Evelyn") && people.contains("Flora") && !people.contains("Eva"));
    let changed_here = (TroubleKind::ChangedHere, Field::GivenName);
    assert_eq!(found(&moving.rows(ImportPart::People)), [changed_here]);
}

/// An import does not say how someone who works here is reached, and so who signs in as them.
#[test]
fn an_import_leaves_the_addresses_of_the_team_alone() {
    let moving = Moving::applied();
    let addresses = "SELECT count(*) AS n FROM contact_points WHERE value = 'eva@new.example'";
    moving.office.studio.script(
        "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         SELECT 'rol_00000000090000000000000000', person_id, 'manager', 0 FROM people
         WHERE given_name = 'Eve'",
    );
    let text = PEOPLE.replace("eve@example.com", "eva@new.example");
    assert_ne!(text, PEOPLE);
    moving.catches_up(ImportPart::People, &text);
    assert_eq!(moving.counts(addresses), 0);
    let changed_here = (TroubleKind::ChangedHere, Field::Email);
    assert_eq!(found(&moving.rows(ImportPart::People)), [changed_here]);
}

const HELD: &str = "Client ID,Membership,Price,Next Billing Date,Billing Cycle,Status,Suspended Until,End Date\n\
    100,Unlimited,$100.00,1/20/2027,Monthly,Suspended,2/1/2027,\n\
    101,Unlimited,$100.00,1/20/2027,Monthly,Cancelled,,1/20/2027\n\
    102,Unlimited,$100.00,12/20/2026,Monthly,Past due,,\n\
    102,Barre,$50.00,12/20/2026,Monthly,Cancelled,,\n";

#[test]
fn members_on_a_break_ending_or_behind_come_as_what_they_are() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Memberships, HELD),
    ];
    let (moving, view) = Moving::with(&files);
    assert_eq!(
        counted(&view),
        "People Create 3, Memberships Create 3, Memberships Over 1"
    );
    let behind = moving.rows(ImportPart::Memberships);
    let owed = (TroubleKind::Owed, Field::MembershipState);
    assert_eq!(found(&behind), [owed]);
    let view = moving.does(ImportWork::Apply);
    assert_eq!(off(&view), []);
    let laid = |sql| moving.counts(sql);
    // On a break until February, and then billed for whole months from its first day.
    let frozen = "SELECT count(*) AS n FROM memberships
                  WHERE state = 'frozen' AND next_bill_on = '2027-02-01' AND anchor_day = 1";
    assert_eq!(laid(frozen), 1);
    let ending = "SELECT count(*) AS n FROM memberships
                  WHERE state = 'ending' AND end_on = '2027-01-20'";
    assert_eq!(laid(ending), 1);
    // Half of the month is left to be earned of the one that ends. Who is behind paid nothing.
    assert_eq!(
        laid("SELECT sum(amount_cents) AS n FROM billing_periods"),
        4_839
    );
}

#[test]
fn a_member_is_billed_when_the_break_is_over() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Memberships, HELD),
    ];
    let (mut moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    moving.moves("Gus pays.");
    assert!(moving.runs(ImportWork::StartBilling).is_ok());
    // The one who is behind waits for a person.
    let held = "SELECT count(*) AS n FROM memberships WHERE billing_hold IS NOT NULL";
    assert_eq!(moving.counts(held), 1);
    for day in ["2027-01-20", "2027-01-21", "2027-02-01", "2027-02-02"] {
        moving.at(&format!("{day}T14:00:00Z"));
    }
    let billed = "SELECT sum(amount_cents) AS n FROM billing_periods WHERE number > 1";
    assert_eq!(moving.counts(billed), 10_000);
}

const PRIVATE: &str = "Client ID,Service,Staff,Date,Start Time\n\
    100,Private,Ana Diaz,1/8/2027,10:00 AM\n101,Private,Ana Diaz,1/8/2027,10:30 AM\n";

#[test]
fn private_sessions_need_a_kind_of_ours() {
    let moving = Moving::begin();
    moving.brings(ImportPart::People, PEOPLE);
    moving.brings(ImportPart::Appointments, PRIVATE);
    moving.does(ImportWork::Read);
    let kinds: Vec<_> = moving
        .view()
        .names
        .into_iter()
        .map(|name| name.kind)
        .collect();
    assert_eq!(kinds, [NameKind::Appointment, NameKind::Staff]);
    let names = moving.view().names.into_iter();
    let made = DecideImportNames {
        import_id: moving.import.clone(),
        names: names
            .map(|name| DecidedName {
                kind: name.kind,
                plain: name.plain,
                decision: NameDecision::Create,
                our_id: None,
            })
            .collect(),
    };
    assert_eq!(wrong(moving.office.act(ANA, &made)).len(), 1);
    moving.has_private_sessions();
    let view = moving.decides();
    assert_eq!(counted(&view), "People Create 3, Appointments Create 2");
    let view = moving.does(ImportWork::Apply);
    // Ana cannot be with two people at once.
    assert_eq!(
        counted(&view),
        "People Same 3, Appointments Same 1, Appointments Problem 1"
    );
    let both = moving.rows(ImportPart::Appointments);
    assert!(found(&both).contains(&(TroubleKind::Conflict, Field::Staff)));
    let private = "SELECT count(*) AS n FROM sessions WHERE appointment_option_id IS NOT NULL";
    assert_eq!(moving.counts(private), 1);
    assert!(moving.does_undo());
    assert_eq!(moving.counts(private), 0);
}

impl Moving {
    pub(super) fn has_private_sessions(&self) {
        self.office.studio.script(
        r#"INSERT INTO services VALUES ('svc_00000000090000000000000000', 'appointment', 'private',
             '{"en":{"name":"Private","summary":"","description":""}}', 60, 1, 'in_person', NULL,
             NULL, 1);
           INSERT INTO products VALUES ('prd_00000000090000000000000000',
             'mer_00000000010000000000000000', 'drop_in', '{"en":{"name":"Private"}}',
             '{"type":"drop_in","valid":{"starts":"purchase","lasts":{"type":"forever"}}}', 'none', NULL, NULL, 1, 1, NULL);
           INSERT INTO appointment_options VALUES ('opt_00000000090000000000000000',
             'svc_00000000090000000000000000', 'prd_00000000090000000000000000',
             '{"en":{"name":"Private"}}', 60, 1, 'studio', 0, 0, 'staff_only', 'after', NULL, 'never',
             1, 1, NULL);"#,
    );
    }
}

#[test]
fn a_visit_that_the_old_system_did_not_take_yet_is_taken_here() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Passes, PASSES),
        (ImportPart::Sessions, CLASSES),
        (ImportPart::Bookings, BOOKINGS),
    ];
    let (moving, _) = Moving::with(&files);
    let left = "SELECT uses_granted - (SELECT sum(uses) FROM entitlement_uses AS u
                  WHERE u.entitlement_id = e.entitlement_id) AS n
                FROM entitlements AS e WHERE value_cents > 0";
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(left), 7);
    let run = RunImport {
        import_id: moving.import.clone(),
        work: ImportWork::Apply,
        visits_taken_when_booked: Some(false),
    };
    assert!(moving.office.act(ANA, &run).is_ok());
    moving.works();
    assert_eq!(off(&moving.view()), []);
    assert_eq!(moving.counts(left), 6);
}

#[test]
fn a_gift_card_of_the_old_system_works_at_the_desk() {
    let files = [(ImportPart::People, PEOPLE), (ImportPart::GiftCards, GIFTS)];
    let (moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    let uses = UseGiftCardForClient {
        person_id: moving.eve(),
        code: Token(Secret::new("abc 123".to_owned())),
        ..UseGiftCardForClient::example()
    };
    // Before the move it counts there.
    assert!(moving.office.act(ANA, &uses).is_err());
    assert!(moving.cuts_over(None, None).is_ok());
    moving.works();
    assert!(moving.office.act(ANA, &uses).is_ok());
    assert_eq!(moving.holds("client_credit"), -5_000);
}

#[test]
fn what_the_old_system_said_is_forgotten_two_months_after_the_move() {
    let files = [(ImportPart::People, PEOPLE), (ImportPart::GiftCards, GIFTS)];
    let (mut moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    assert!(moving.cuts_over(None, None).is_ok());
    moving.works();
    moving.at("2027-03-05T14:00:00Z");
    assert!(moving.words("import_rows").contains("eve@example.com"));
    moving.at("2027-03-07T14:00:00Z");
    let rows = moving.words("import_rows");
    // Which client was which stays known.
    assert!(rows.contains("\"100\"") && !rows.contains("eve@example.com"));
    // The code of a gift card is as good as money.
    assert!(!rows.contains("ABC"));
    // It can be short, so no plain sum of it stays either: anyone could try all codes.
    let mut card = Record::default();
    card.set(Field::GiftCode, "ABC-123".to_owned());
    let plain = card.outside_id(ImportPart::GiftCards);
    assert!(rows.contains("gift_cards") && !rows.contains(&plain));
    card.set(Field::Amount, "5000".to_owned());
    assert!(!rows.contains(&card.hash()));
    let cards = moving.words("gift_cards");
    let sum = token_hash(code_from_elsewhere(&id(1), "ABC-123").reveal());
    assert!(cards.contains("mer_") && !cards.contains(&sum));
    assert_eq!(moving.words("import_files"), "");
}

#[test]
fn who_came_before_the_move_is_no_new_client() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::PastVisits, VISITS),
    ];
    let (moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    let eve = moving.eve();
    let store = &moving.office.studio.store;
    let known = store.look(&mut |repos| {
        assert!(repos.orders().is_known(&eve)?);
        assert!(!repos.orders().is_known(&id(BO))?);
        Ok(())
    });
    known.unwrap();
    let asked = format!("person_id={eve}");
    let past: PastVisits = read(moving.office.ask::<ListPastVisits>(ANA, pairs(&asked)));
    let [visit] = &past.items[..] else {
        panic!("{past:?}");
    };
    assert_eq!(visit.service, "Flow");
    assert_eq!(
        (visit.day.to_string(), visit.outcome),
        ("2026-12-02".to_owned(), PastOutcome::Attended)
    );
}
