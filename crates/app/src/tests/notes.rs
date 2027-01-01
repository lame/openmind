//! Staff write down what they know about a client, and each reads only what is for them.

use openmind_contract::bookings::{GetRoster, Roster};
use openmind_contract::notes::{
    ChangeNote, ListNotes, NoteContent, NoteWritten, Notes, RemoveNote, WriteNote,
};
use openmind_core::access::ApiScope;
use openmind_core::id::{Note, Person, Session, Studio as StudioKind};
use openmind_core::note::Audience::{self, AllStaff, Instructors, Managers};

use super::booking::{Desk, EVE, FLO};
use super::office::{ANA, BO, CY, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

/// Ana owns the studio, Bo teaches, and Cy works at the desk.
struct Notebook {
    desk: Desk,
    class: Id<Session>,
}

fn says(text: &str, audience: Audience, sensitive: bool) -> NoteContent {
    NoteContent {
        text: text.into(),
        audience,
        sensitive,
        pinned: false,
    }
}

fn texts(notes: Notes) -> Vec<String> {
    notes
        .items
        .into_iter()
        .map(|note| note.content.text.into_typed())
        .collect()
}

impl Notebook {
    fn open() -> Self {
        let desk = Desk::open();
        desk.give_pass(EVE, 5);
        desk.give_pass(FLO, 5);
        let class = desk.class("2027-01-08", 3);
        Self { desk, class }
    }

    fn write(&self, by: u8, content: NoteContent) -> Outcome {
        let write = WriteNote {
            person_id: id(EVE),
            content,
            ..WriteNote::example()
        };
        self.desk.act(by, &write)
    }

    fn written(&self, by: u8, content: NoteContent) -> Id<Note> {
        read::<NoteWritten>(self.write(by, content)).note_id
    }

    fn look(&self, by: u8) -> Outcome {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&person_id={}", id::<Person>(EVE));
        let office = &self.desk.classes.office;
        office.ask::<ListNotes>(by, pairs(&asked))
    }

    fn change(&self, by: u8, note_id: &Id<Note>, content: NoteContent, version: u32) -> Outcome {
        let change = ChangeNote {
            note_id: note_id.clone(),
            content,
            version,
            ..ChangeNote::example()
        };
        self.desk.act(by, &change)
    }

    fn remove(&self, by: u8, note_id: &Id<Note>) -> Outcome {
        let remove = RemoveNote {
            note_id: note_id.clone(),
            ..RemoveNote::example()
        };
        self.desk.act(by, &remove)
    }

    /// The notes beside each name of the class.
    fn roster(&self, by: u8) -> Vec<Vec<String>> {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&session_id={}", self.class);
        let office = &self.desk.classes.office;
        let roster: Roster = read(office.ask::<GetRoster>(by, pairs(&asked)));
        roster.items.into_iter().map(|line| line.notes).collect()
    }
}

/// One for each audience, and one about health for each. The newest comes first in a list.
fn all_kinds(book: &Notebook) {
    for (text, audience) in [
        ("staff", AllStaff),
        ("teachers", Instructors),
        ("managers", Managers),
    ] {
        book.written(ANA, says(text, audience, false));
        book.written(ANA, says(&format!("{text}, health"), audience, true));
    }
}

#[test]
fn each_reads_what_is_for_them() {
    let mut book = Notebook::open();
    all_kinds(&book);
    let all: Notes = read(book.look(ANA));
    assert_eq!(all.items.len(), 6);
    assert!(!all.some_hidden);
    let desk: Notes = read(book.look(CY));
    assert!(desk.some_hidden);
    assert_eq!(texts(desk), ["staff"]);

    // The client is not Bo's before the booking.
    let not_found = Some(ProblemCode::NotFound);
    assert_eq!(code(book.look(BO)), not_found);
    assert!(book.desk.book(EVE, &book.class).is_ok());
    let mut read_by_bo = texts(read(book.look(BO)));
    read_by_bo.sort();
    let theirs = ["staff", "staff, health", "teachers", "teachers, health"];
    assert_eq!(read_by_bo, theirs);
    book.desk.at("2027-01-10T23:00:00Z");
    assert_eq!(code(book.look(BO)), not_found);
    // Nor does a client read anything.
    assert_eq!(code(book.look(EVE)), Some(ProblemCode::NotAllowed));
}

#[test]
fn pinned_notes_stand_beside_the_name_at_check_in() {
    let mut book = Notebook::open();
    let pinned = |text: &str, audience, sensitive| NoteContent {
        pinned: true,
        ..says(text, audience, sensitive)
    };
    book.written(CY, pinned("Near the door", AllStaff, false));
    book.written(ANA, pinned("Left knee", Instructors, true));
    book.written(ANA, says("Not pinned", AllStaff, false));
    for person in [EVE, FLO] {
        assert!(book.desk.book(person, &book.class).is_ok());
    }
    assert_eq!(book.roster(CY), [vec!["Near the door"], vec![]]);
    // Of one moment, the order is that of the ids.
    let mut by_bo = book.roster(BO).remove(0);
    by_bo.sort();
    assert_eq!(by_bo, ["Left knee", "Near the door"]);
    book.desk.at("2027-01-10T23:00:00Z");
    assert_eq!(book.roster(BO), [vec![""; 0], vec![]]);
}

#[test]
fn whoever_wrote_it_and_managers_change_it() {
    let book = Notebook::open();
    assert!(book.desk.book(EVE, &book.class).is_ok());
    let by_desk = book.written(CY, says("Likes mint tea", AllStaff, false));
    let new = || says("Likes black tea", AllStaff, false);
    assert_eq!(
        code(book.change(BO, &by_desk, new(), 1)),
        Some(ProblemCode::NotAllowed)
    );
    assert!(book.change(CY, &by_desk, new(), 1).is_ok());
    assert_eq!(
        code(book.change(ANA, &by_desk, new(), 1)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    let notes: Notes = read(book.look(BO));
    let [note] = notes.items.as_slice() else {
        panic!("one note")
    };
    assert_eq!(note.content.text, "Likes black tea".into());
    assert_eq!(note.author.as_deref(), Some("Cy Fox"));
    assert!(!note.can_change);

    assert!(book.remove(CY, &by_desk).is_ok());
    assert_eq!(texts(read(book.look(ANA))), [""; 0]);
}

#[test]
fn what_the_desk_wrote_about_health_is_out_of_its_hands() {
    let book = Notebook::open();
    let health = book.written(CY, says("Has a sore knee", AllStaff, true));
    let not_found = Some(ProblemCode::NotFound);
    assert_eq!(
        code(book.change(CY, &health, says("New", AllStaff, false), 1)),
        not_found
    );
    assert_eq!(code(book.remove(CY, &health)), not_found);
    assert!(book.remove(ANA, &health).is_ok());
}

#[test]
fn a_note_needs_words_and_a_client_who_is_here() {
    let book = Notebook::open();
    let field = "content.text".to_owned();
    let empty = book.write(CY, says(" \n ", AllStaff, false));
    assert_eq!(wrong(empty), [(field.clone(), FieldCode::Missing)]);
    let long = book.write(CY, says(&"a".repeat(2001), AllStaff, false));
    assert_eq!(wrong(long), [(field, FieldCode::TooLong)]);
    let write = WriteNote {
        person_id: id(99),
        ..WriteNote::example()
    };
    let nobody = book.desk.act(CY, &write);
    assert_eq!(code(nobody), Some(ProblemCode::NotFound));
}

#[test]
fn a_program_never_reads_about_health() {
    let book = Notebook::open();
    all_kinds(&book);
    let office = &book.desk.classes.office;
    let Actor::Person { roles, .. } = office.person(ANA) else {
        panic!("a person")
    };
    let agent = Actor::Agent {
        person: id(ANA),
        held_back: Vec::new(),
        grant: id(1),
        roles,
        scopes: vec![ApiScope::ReadPeople],
    };
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&agent)
    };
    let asked = format!(
        "studio_id={}&person_id={}",
        id::<StudioKind>(1),
        id::<Person>(EVE)
    );
    let notes: Notes = read(answer::<ListNotes>(
        &office.studio.store,
        &ask,
        pairs(&asked),
    ));
    assert!(!notes.some_hidden);
    assert_eq!(texts(notes), ["managers", "teachers", "staff"]);
}

#[test]
fn notes_about_health_are_taken_along_only_by_whoever_asks_for_them() {
    let book = Notebook::open();
    all_kinds(&book);
    let office = &book.desk.classes.office;
    let bodies = |with_sensitive| {
        let rows = super::exports::table(office, "notes", with_sensitive);
        let bodies = rows.iter().map(|row| row["body"].as_str().unwrap());
        bodies.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(bodies(false), ["staff", "teachers", "managers"]);
    assert_eq!(bodies(true).len(), 6);
}
