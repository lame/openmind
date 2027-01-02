//! What staff wrote down about a client, and what a client signed.

use openmind_contract::forms::{
    FormSigned, GetClientForm, ListClientForms, NotePaperForm, RemoveFormScan, SignForm,
};
use openmind_contract::notes::{ChangeNote, ListNotes, NoteContent, RemoveNote, WriteNote};
use openmind_core::id::{FormAnswer, Note};
use openmind_core::note::Audience;

use super::super::booking::{Desk, EVE, FLO};
use super::super::office::{ANA, BO};
use super::super::second_factor::read;
use super::super::*;
use super::{Case, EVERYONE, Scene, clients, staff_command, staff_query};

/// Eve is in a class of Bo and signed a form. Flo has nothing booked.
pub fn scene() -> Scene {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-08", 3);
    assert!(desk.book(EVE, &class).is_ok());
    let form_id = clients::form(&desk);
    let sign = SignForm {
        form_id: form_id.clone(),
        edition: 1,
        ..SignForm::example()
    };
    let signed: FormSigned = read(desk.act(EVE, &sign));
    let mut cases = of_clients(&signed.form_answer_id);
    let paper = NotePaperForm {
        studio_id: id(1),
        person_id: id(EVE),
        form_id,
        edition: 1,
    };
    let noted: FormSigned = read(desk.act(ANA, &paper));
    cases.push(staff_command(&RemoveFormScan {
        studio_id: id(1),
        form_answer_id: noted.form_answer_id,
        never_signed: true,
    }));
    cases.extend(notes(&desk));
    Scene {
        office: desk.classes.office,
        cases,
        who: EVERYONE,
    }
}

fn of_clients(signed: &Id<FormAnswer>) -> Vec<Case> {
    let mut cases = vec![staff_query(&GetClientForm {
        studio_id: id(1),
        form_answer_id: signed.clone(),
    })];
    for client in [EVE, FLO] {
        cases.push(staff_query(&ListClientForms {
            studio_id: id(1),
            person_id: id(client),
        }));
        cases.push(staff_query(&ListNotes {
            studio_id: id(1),
            person_id: id(client),
        }));
        cases.push(staff_command(&WriteNote {
            studio_id: id(1),
            person_id: id(client),
            ..WriteNote::example()
        }));
    }
    cases
}

/// For each audience, by Bo and by Flo, as if she had worked here.
fn notes(desk: &Desk) -> Vec<Case> {
    let mut cases = Vec::new();
    let all = [
        (BO, Audience::AllStaff, false),
        (BO, Audience::AllStaff, true),
        (BO, Audience::Instructors, false),
        (BO, Audience::Managers, false),
        (FLO, Audience::AllStaff, false),
        (FLO, Audience::AllStaff, true),
        (FLO, Audience::Instructors, true),
    ];
    for (author, audience, sensitive) in all {
        let content = NoteContent {
            audience,
            sensitive,
            ..WriteNote::example().content
        };
        let write = WriteNote {
            studio_id: id(1),
            person_id: id(EVE),
            content: content.clone(),
        };
        let written: openmind_contract::notes::NoteWritten = read(desk.act(ANA, &write));
        let note_id: Id<Note> = written.note_id;
        let changed = desk.classes.office.studio.store.0.transact(|tx| {
            let author = id::<openmind_core::id::Person>(author);
            let set = "UPDATE notes SET author_id = ? WHERE note_id = ?";
            tx.run(set, &[author.as_str().into(), note_id.as_str().into()])
        });
        assert_eq!(changed, Ok(1));
        cases.push(staff_command(&ChangeNote {
            studio_id: id(1),
            note_id: note_id.clone(),
            content,
            version: 1,
        }));
        cases.push(staff_command(&RemoveNote {
            studio_id: id(1),
            note_id,
        }));
    }
    cases
}
