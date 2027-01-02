//! Clients are asked for what is missing before a visit, and few people read what they said.

use std::collections::BTreeMap;

use openmind_contract::bookings::{BookSession, BookingMade, CheckIn, GetRoster, Roster};
use openmind_contract::forms::{
    ArchiveForm, AskedFor, ChangeForm, ClientForms, CreateForm, FilledForm, FormCreated, FormInfo,
    FormSigned, Forms, GetClientForm, GetMyForm, ListClientForms, ListMyForms, MyForms,
    NotePaperForm, PublishForm, SetFormServices, SignAgain, SignForm,
};
use openmind_contract::joining::JoinRecords;
use openmind_contract::notes::{ListNotes, WriteNote};
use openmind_contract::people::{AddContact, ContactAddress, LetClientIn, SetGuardian};
use openmind_core::form::{Answer, Answers, FormKind};
use openmind_core::id::{ClientForm, FormAnswer, Person, Session, Studio as StudioKind};

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, CY, wrong};
use super::schedule::{cancel, pairs};
use super::second_factor::read;
use super::*;
use crate::forms::ListForms;
use crate::jobs::run_at_once;

const SECRET: &str = "A sore marked knee";

/// A live studio that asks for health questions before every visit.
pub struct Asking {
    pub desk: Desk,
    form: Id<ClientForm>,
    pub class: Id<Session>,
}

fn answers() -> Answers {
    let text = SECRET.to_owned();
    Answers(BTreeMap::from([(
        "injuries".to_owned(),
        Answer::Text { text },
    )]))
}

impl Asking {
    pub fn open() -> Self {
        let desk = Desk::open();
        desk.give_pass(EVE, 5);
        desk.give_pass(GUS, 5);
        let made: FormCreated = read(desk.act(ANA, &CreateForm::example()));
        let class = desk.class("2027-01-08", 3);
        let asking = Self {
            desk,
            form: made.form_id,
            class,
        };
        assert!(asking.publish(SignAgain::Everyone, 1).is_ok());
        assert!(asking.ask_for(AskedFor::Everything, 2).is_ok());
        asking
    }

    fn publish(&self, sign_again: SignAgain, version: u32) -> Outcome {
        let draft = self.info().draft;
        let example = PublishForm::example();
        let publish = PublishForm {
            form_id: self.form.clone(),
            sign_again,
            version,
            content: draft.clone().map_or(example.content, |one| one.content),
            valid_days: draft.and_then(|one| one.valid_days).map(Into::into),
        };
        self.desk.act(ANA, &publish)
    }

    fn ask_for(&self, asked_for: AskedFor, version: u32) -> Outcome {
        let set = SetFormServices {
            form_id: self.form.clone(),
            asked_for,
            version,
        };
        self.desk.act(ANA, &set)
    }

    fn change(&self, name: &str, version: u32) -> Outcome {
        let change = ChangeForm {
            form_id: self.form.clone(),
            name: name.to_owned().into(),
            version,
            ..ChangeForm::example()
        };
        self.desk.act(ANA, &change)
    }

    fn info(&self) -> FormInfo {
        let forms: Forms = read(self.desk.classes.office.look::<ListForms>(ANA));
        forms.items[0].clone()
    }

    fn signs(&self, edition: u32) -> SignForm {
        SignForm {
            form_id: self.form.clone(),
            edition,
            answers: answers(),
            ..SignForm::example()
        }
    }

    fn sign(&self, person: u8, edition: u32) -> Id<FormAnswer> {
        let signed: FormSigned = read(self.desk.act(person, &self.signs(edition)));
        signed.form_answer_id
    }

    fn mine(&self, person: u8) -> MyForms {
        read(self.desk.classes.office.look::<ListMyForms>(person))
    }

    fn is_asked(&self, person: u8) -> bool {
        !self.mine(person).to_sign.is_empty()
    }

    fn of_client(&self, by: u8, person: u8) -> Outcome {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&person_id={}", id::<Person>(person));
        let office = &self.desk.classes.office;
        office.ask::<ListClientForms>(by, pairs(&asked))
    }

    fn opens(&self, by: u8, answer: &Id<FormAnswer>) -> Outcome {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&form_answer_id={answer}");
        let office = &self.desk.classes.office;
        office.ask::<GetClientForm>(by, pairs(&asked))
    }

    /// Who of the class is said to miss a form.
    fn missing(&self) -> Vec<String> {
        let studio = id::<StudioKind>(1);
        let asked = format!("studio_id={studio}&session_id={}", self.class);
        let office = &self.desk.classes.office;
        let roster: Roster = read(office.ask::<GetRoster>(BO, pairs(&asked)));
        let lines = roster.items.into_iter().filter(|line| line.form_missing);
        lines.map(|line| line.given_name).collect()
    }
}

#[test]
fn a_form_is_asked_once_there_is_a_booking_until_it_is_signed() {
    let asking = Asking::open();
    assert!(!asking.is_asked(EVE));
    // A missing form is no reason to turn someone away.
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let mine = asking.mine(EVE);
    assert_eq!(mine.to_sign[0].before.to_string(), "2027-01-08T23:00:00Z");
    assert_eq!(asking.missing(), ["Eve"]);
    let of_eve: ClientForms = read(asking.of_client(CY, EVE));
    assert_eq!(of_eve.missing[0].form_id, asking.form);

    asking.sign(EVE, 1);
    let mine = asking.mine(EVE);
    assert_eq!(mine.to_sign, []);
    assert!(mine.signed[0].counts && !mine.signed[0].on_paper);
    assert_eq!(asking.missing(), [""; 0]);
}

#[test]
fn the_email_about_a_booking_says_that_a_form_is_still_to_be_filled_in() {
    const SAID: &str = "There is still a form to fill in before you come.";
    let mut asking = Asking::open();
    super::telling::give_addresses(&asking.desk.classes.office);
    super::telling::mail(&mut asking.desk.classes.office);
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let mail = super::telling::mail(&mut asking.desk.classes.office);
    assert!(mail[0].text.contains(SAID), "{}", mail[0].text);
    asking.sign(EVE, 1);
    let other = asking.desk.class("2027-01-09", 3);
    assert!(asking.desk.book(EVE, &other).is_ok());
    let mail = super::telling::mail(&mut asking.desk.classes.office);
    assert!(!mail[0].text.contains(SAID), "{}", mail[0].text);
}

#[test]
fn a_draft_changes_nothing_until_it_is_published() {
    let asking = Asking::open();
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    asking.sign(EVE, 1);
    let stale = asking.change("Health", 1);
    assert_eq!(code(stale), Some(ProblemCode::ChangedMeanwhile));
    assert!(asking.change("Health", 3).is_ok());
    assert!(asking.change("Your health", 4).is_ok());
    let info = asking.info();
    assert_eq!(info.name, "Your health");
    let editions = [info.published, info.draft].map(|one| one.map(|one| one.edition));
    assert_eq!(editions, [Some(1), Some(2)]);
    assert!(!asking.is_asked(EVE));
}

#[test]
fn a_new_edition_is_signed_again_if_it_means_something_new() {
    let asking = Asking::open();
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    asking.sign(EVE, 1);
    // A corrected word: what was signed still counts.
    assert!(asking.change("Health", 3).is_ok());
    assert!(asking.publish(SignAgain::Nobody, 4).is_ok());
    assert!(!asking.is_asked(EVE));
    let again = asking.publish(SignAgain::Nobody, 5);
    let old = asking.desk.act(EVE, &asking.signs(1));
    let expected = [ProblemCode::WrongMoment, ProblemCode::ChangedMeanwhile];
    assert_eq!([again, old].map(code), expected.map(Some));

    // Something new: it does not.
    assert!(asking.change("Health", 5).is_ok());
    assert!(asking.publish(SignAgain::Everyone, 6).is_ok());
    assert!(asking.is_asked(EVE) && !asking.mine(EVE).signed[0].counts);
    asking.sign(EVE, 3);
    assert_eq!(asking.missing(), [""; 0]);
}

#[test]
fn a_form_can_be_for_some_services() {
    let asking = Asking::open();
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let service_ids = Vec::new();
    let nobody = AskedFor::Services { service_ids };
    assert!(asking.ask_for(nobody, 3).is_ok());
    assert!(!asking.is_asked(EVE));
    let service_ids = vec![asking.desk.classes.service.clone()];
    let ours = AskedFor::Services { service_ids };
    assert!(asking.ask_for(ours.clone(), 4).is_ok());
    assert!(asking.is_asked(EVE));
    assert_eq!(asking.info().asked_for, ours);
    let service_ids = vec![id(9)];
    let unknown = asking.ask_for(AskedFor::Services { service_ids }, 5);
    assert_eq!(wrong(unknown)[0].0, "asked_for.service_ids");
}

#[test]
fn a_form_that_is_removed_is_asked_of_nobody() {
    let asking = Asking::open();
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let form_id = asking.form.clone();
    assert!(asking.desk.act(ANA, &ArchiveForm { form_id }).is_ok());
    assert!(!asking.is_asked(EVE));
    let late = asking.desk.act(EVE, &asking.signs(1));
    assert_eq!(code(late), Some(ProblemCode::NotFound));
}

#[test]
fn a_form_runs_out_and_a_cancelled_class_asks_for_nothing() {
    let mut asking = Asking::open();
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    asking.sign(EVE, 1);
    let expires = "UPDATE form_answers SET expires_at = 1799449199000";
    asking.desk.classes.office.studio.script(expires);
    // It is over a second before the class begins.
    assert!(asking.is_asked(EVE));
    asking.sign(EVE, 1);
    assert!(!asking.is_asked(EVE));
    asking.desk.classes.office.studio.script(expires);
    let class = asking.class.clone();
    assert!(asking.desk.act(ANA, &cancel(class)).is_ok());
    assert!(!asking.is_asked(EVE));
    asking.desk.at("2027-01-09T14:00:00Z");
    assert!(asking.mine(EVE).signed.iter().all(|one| !one.counts));
}

#[test]
fn sensitive_answers_are_not_for_the_desk() {
    let asking = Asking::open();
    let signed = asking.sign(EVE, 1);
    let read_by = |asking: &Asking, by| read::<FilledForm>(asking.opens(by, &signed));
    assert_eq!(read_by(&asking, ANA).answers, Some(answers()));
    // The desk sees that something was said, not what.
    let desk = read_by(&asking, CY);
    assert_eq!(desk.answers, Some(Answers::default()));
    assert_eq!(desk.hidden, ["injuries"]);
    // Of the clients, only Eve.
    let asked = format!("form_answer_id={signed}");
    let office = &asking.desk.classes.office;
    let hers: FilledForm = read(office.ask::<GetMyForm>(EVE, pairs(&asked)));
    assert_eq!(hers.answers, Some(answers()));
    let other = office.ask::<GetMyForm>(FLO, pairs(&asked));
    assert_eq!(code(other), Some(ProblemCode::NotFound));
}

#[test]
fn an_instructor_reads_the_answers_from_the_booking_to_a_day_after() {
    let mut asking = Asking::open();
    let signed = asking.sign(EVE, 1);
    let not_found = Some(ProblemCode::NotFound);
    assert_eq!(code(asking.opens(BO, &signed)), not_found);
    assert_eq!(code(asking.of_client(BO, EVE)), not_found);
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let form: FilledForm = read(asking.opens(BO, &signed));
    assert_eq!(form.answers, Some(answers()));
    assert!(asking.of_client(BO, EVE).is_ok());
    asking.desk.at("2027-01-09T23:59:00Z");
    assert!(asking.opens(BO, &signed).is_ok());
    asking.desk.at("2027-01-10T00:01:00Z");
    assert_eq!(code(asking.opens(BO, &signed)), not_found);
}

#[test]
fn answers_are_taken_along_only_by_whoever_asks_for_them() {
    let asking = Asking::open();
    asking.sign(EVE, 1);
    let office = &asking.desk.classes.office;
    let [without] = &super::exports::table(office, "form_answers", false)[..] else {
        panic!("one answer");
    };
    assert!(!without.to_string().contains("answers"));
    let [with] = &super::exports::table(office, "form_answers", true)[..] else {
        panic!("one answer");
    };
    assert!(with["answers"].as_str().unwrap().contains(SECRET));
}

#[test]
fn what_was_said_is_nowhere_in_plain_text() {
    let asking = Asking::open();
    asking.sign(EVE, 1);
    let studio = &asking.desk.classes.office.studio;
    let kept = "SELECT count(*) AS n FROM form_answers WHERE answers_sealed IS NOT NULL
        AND answers_sealed NOT LIKE '%knee%'";
    assert_eq!(studio.count(kept), 1);
    let told = "SELECT count(*) AS n FROM events WHERE event_json LIKE '%knee%'";
    assert_eq!(studio.count(told), 0);
    let receipts = "SELECT count(*) AS n FROM command_receipts WHERE request_hash LIKE '%knee%'
        OR answer_json LIKE '%knee%'";
    assert_eq!(studio.count(receipts), 0);
    assert!(!format!("{:?}", asking.signs(1)).contains("knee"));
}

#[test]
fn a_guardian_signs_for_a_child() {
    let asking = Asking::open();
    let for_gus = SignForm {
        person_id: Some(id(GUS)),
        ..asking.signs(1)
    };
    let not_found = Some(ProblemCode::NotFound);
    assert_eq!(code(asking.desk.act(EVE, &for_gus)), not_found);
    let set = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book: true,
        can_pay: false,
    };
    assert!(asking.desk.act(ANA, &set).is_ok());
    let book = BookSession {
        person_id: Some(id(GUS)),
        session_id: asking.class.clone(),
        ..BookSession::example()
    };
    assert!(asking.desk.act(EVE, &book).is_ok());
    assert_eq!(asking.missing(), ["Gus"]);
    let signed: FormSigned = read(asking.desk.act(EVE, &for_gus));
    assert_eq!(asking.missing(), [""; 0]);
    let form: FilledForm = read(asking.opens(CY, &signed.form_answer_id));
    assert!(form.by_guardian);
    assert_eq!(form.signed_name.as_deref(), Some("Alex Example"));
}

#[test]
fn a_waiver_needs_a_text_and_a_name_and_can_be_on_paper() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    let mut waiver = CreateForm {
        kind: FormKind::Waiver,
        name: "Waiver".into(),
        valid_days: None,
        ..CreateForm::example()
    };
    waiver.content.questions.clear();
    let mut empty = waiver.clone();
    empty.content.copy.get_mut("en").unwrap().text = String::new();
    assert_eq!(wrong(desk.act(ANA, &empty))[0].0, "content.copy.text");
    let made: FormCreated = read(desk.act(ANA, &waiver));
    let class = desk.class("2027-01-08", 3);
    let asking = Asking {
        desk,
        form: made.form_id,
        class,
    };
    // Not yet published.
    let sign = SignForm {
        answers: Answers::default(),
        ..asking.signs(1)
    };
    let early = asking.desk.act(EVE, &sign);
    assert_eq!(code(early), Some(ProblemCode::NotFound));
    assert!(asking.publish(SignAgain::Nobody, 1).is_ok());
    assert!(asking.ask_for(AskedFor::Everything, 2).is_ok());
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let nameless = SignForm {
        signed_name: " ".into(),
        ..sign
    };
    assert_eq!(wrong(asking.desk.act(EVE, &nameless))[0].0, "signed_name");

    let paper = NotePaperForm {
        studio_id: id(1),
        person_id: id(EVE),
        form_id: asking.form.clone(),
        edition: 1,
    };
    let by_bo = asking.desk.act(BO, &paper);
    assert_eq!(code(by_bo), Some(ProblemCode::NotAllowed));
    let noted: FormSigned = read(asking.desk.act(CY, &paper));
    assert_eq!(asking.missing(), [""; 0]);
    let form: FilledForm = read(asking.opens(CY, &noted.form_answer_id));
    assert!(form.on_paper && form.answers.is_none() && !form.by_guardian);
}

#[test]
fn wrong_forms_and_answers_are_refused() {
    let asking = Asking::open();
    let taken = asking.desk.act(ANA, &CreateForm::example());
    assert_eq!(wrong(taken), [("name".to_owned(), FieldCode::Taken)]);
    let mut form = CreateForm {
        name: "Other".into(),
        valid_days: Some(0.into()),
        ..CreateForm::example()
    };
    let fields = |outcome| -> Vec<_> { wrong(outcome).into_iter().map(|one| one.0).collect() };
    let refused = fields(asking.desk.act(ANA, &form));
    assert_eq!(refused, ["valid_days"]);
    form.valid_days = None;
    form.content.questions.clear();
    let refused = fields(asking.desk.act(ANA, &form));
    assert_eq!(refused, ["content.questions"]);
    let unasked = Answer::YesNo { yes: true };
    let sign = SignForm {
        answers: Answers(BTreeMap::from([("smokes".to_owned(), unasked)])),
        ..asking.signs(1)
    };
    let refused = fields(asking.desk.act(EVE, &sign));
    assert_eq!(refused, ["answers"]);
    let by_desk = asking.desk.act(CY, &CreateForm::example());
    assert_eq!(code(by_desk), Some(ProblemCode::NotAllowed));
    for _ in 0..20 {
        asking.sign(EVE, 1);
    }
    let too_many = asking.desk.act(EVE, &asking.signs(1));
    assert_eq!(code(too_many), Some(ProblemCode::TooManyRequests));
}

#[test]
fn answers_are_forgotten_two_years_after_the_last_visit() {
    let mut asking = Asking::open();
    let booked: BookingMade = read(asking.desk.book(EVE, &asking.class));
    asking.sign(EVE, 1);
    let flo = asking.sign(FLO, 1);
    let kept = "SELECT count(*) AS n FROM form_answers WHERE answers_sealed IS NOT NULL";
    let run = |asking: &Asking| {
        let office = &asking.desk.classes.office;
        let actor = office.person(ANA);
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        run_at_once(&office.studio.store, &ask).unwrap();
        office.studio.count(kept)
    };
    let came = CheckIn {
        studio_id: id(1),
        booking_id: booked.booking_id,
    };
    asking.desk.at("2027-01-08T23:00:00Z");
    assert!(asking.desk.act(CY, &came).is_ok());
    asking.desk.at("2029-01-04T13:00:00Z");
    assert_eq!(run(&asking), 2);
    // Eve came three days later than Flo signed, and Flo never did.
    asking.desk.at("2029-01-05T15:00:00Z");
    assert_eq!(run(&asking), 1);
    let form: FilledForm = read(asking.opens(ANA, &flo));
    assert_eq!(form.answers, None);
    assert!(!form.on_paper);
    // If she comes back she is asked again.
    assert!(!asking.mine(FLO).signed[0].counts);
    asking.desk.at("2029-01-09T00:00:00Z");
    assert_eq!(run(&asking), 0);
}

#[test]
fn a_guardian_reads_only_the_sensitive_answers_they_gave() {
    let asking = Asking::open();
    let hers = asking.sign(EVE, 1);
    let set = SetGuardian {
        guardian_id: id(FLO),
        dependent_id: id(EVE),
        can_book: true,
        can_pay: false,
    };
    // The desk can make anyone a guardian, also someone it made up.
    assert!(asking.desk.act(CY, &set).is_ok());
    let sign = SignForm {
        person_id: Some(id(EVE)),
        ..asking.signs(1)
    };
    let by_flo: FormSigned = read(asking.desk.act(FLO, &sign));
    let read_by_flo = |answer: &Id<FormAnswer>| {
        let asked = format!("form_answer_id={answer}");
        let office = &asking.desk.classes.office;
        read::<FilledForm>(office.ask::<GetMyForm>(FLO, pairs(&asked)))
    };
    let form = read_by_flo(&hers);
    assert_eq!(form.answers, Some(Answers::default()));
    assert_eq!(form.hidden, ["injuries"]);
    let form = read_by_flo(&by_flo.form_answer_id);
    assert_eq!(form.answers, Some(answers()));
}

#[test]
fn only_the_text_that_was_agreed_to_is_published() {
    let asking = Asking::open();
    let mut change = ChangeForm {
        form_id: asking.form.clone(),
        version: 3,
        ..ChangeForm::example()
    };
    change.content.copy.get_mut("en").unwrap().text = "Now we may do anything.".to_owned();
    assert!(asking.desk.act(ANA, &change).is_ok());
    let publish = PublishForm {
        form_id: asking.form.clone(),
        version: 4,
        ..PublishForm::example()
    };
    let other = asking.desk.act(ANA, &publish);
    assert_eq!(code(other), Some(ProblemCode::ChangedMeanwhile));
    assert!(asking.publish(SignAgain::Everyone, 4).is_ok());
}

#[test]
fn whoever_waits_is_asked_once_they_have_a_place() {
    let asking = Asking::open();
    let class = asking.desk.class("2027-01-09", 1);
    asking.desk.give_pass(FLO, 5);
    assert!(asking.desk.book(EVE, &class).is_ok());
    asking.desk.wait(FLO, &class);
    let asking = Asking { class, ..asking };
    assert_eq!(asking.missing(), ["Eve"]);
    assert!(!asking.is_asked(FLO));
}

#[test]
fn a_form_good_for_a_day_is_asked_the_day_before() {
    let mut asking = Asking::open();
    let mut change = ChangeForm {
        form_id: asking.form.clone(),
        version: 3,
        ..ChangeForm::example()
    };
    change.valid_days = Some(1.into());
    assert!(asking.desk.act(ANA, &change).is_ok());
    assert!(asking.publish(SignAgain::Everyone, 4).is_ok());
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    assert!(!asking.is_asked(EVE));
    asking.desk.at("2027-01-08T09:00:00Z");
    assert!(asking.is_asked(EVE));
    asking.sign(EVE, 2);
    assert!(!asking.is_asked(EVE));
}

#[test]
fn a_class_that_is_over_says_of_nobody_that_a_form_is_missing() {
    let mut asking = Asking::open();
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    asking.sign(EVE, 1);
    asking.desk.at("2027-01-10T14:00:00Z");
    assert!(asking.change("Health", 3).is_ok());
    assert!(asking.publish(SignAgain::Everyone, 4).is_ok());
    assert_eq!(asking.missing(), [""; 0]);
}

#[test]
fn a_removed_service_does_not_stand_in_the_way() {
    let asking = Asking::open();
    let service_ids = vec![asking.desk.classes.service.clone()];
    let ours = AskedFor::Services { service_ids };
    assert!(asking.ask_for(ours, 3).is_ok());
    let studio = &asking.desk.classes.office.studio;
    studio.script("UPDATE services SET archived_at = 1");
    let service_ids = Vec::new();
    let left = AskedFor::Services { service_ids };
    assert_eq!(asking.info().asked_for, left);
    assert!(asking.ask_for(left, 4).is_ok());
}

#[test]
fn nobody_signs_for_someone_who_left() {
    let asking = Asking::open();
    let studio = &asking.desk.classes.office.studio;
    studio.script("UPDATE people SET state = 'archived' WHERE given_name = 'Eve'");
    let sign = asking.desk.act(EVE, &asking.signs(1));
    assert_eq!(code(sign), Some(ProblemCode::NotFound));
}

#[test]
fn saying_nothing_is_not_the_same_as_having_been_forgotten() {
    let asking = Asking::open();
    let empty = SignForm {
        answers: Answers::default(),
        ..asking.signs(1)
    };
    let signed: FormSigned = read(asking.desk.act(EVE, &empty));
    let form: FilledForm = read(asking.opens(ANA, &signed.form_answer_id));
    assert_eq!(form.answers, Some(Answers::default()));
}

/// Another owner in the same company, with a studio of their own that Bo manages, and Cy the desk
/// of.
const OTHER_OWNER: &str = "
INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD', 'America/New_York',
  'none', 'live', 1, 1);
INSERT INTO studios VALUES ('stu_00000000020000000000000000', 'both',
  'mer_00000000020000000000000000', 'y', 'Y', 'America/New_York', 'en', '{}', 'open', 0, 1);
DELETE FROM role_grants WHERE person_id IN
  ('per_00000000020000000000000000', 'per_00000000030000000000000000');
INSERT INTO role_grants (role_grant_id, person_id, role, studio_id, granted_at) VALUES
  ('rol_00000000910000000000000000', 'per_00000000020000000000000000', 'manager',
    'stu_00000000020000000000000000', 0),
  ('rol_00000000920000000000000000', 'per_00000000030000000000000000', 'manager',
    'stu_00000000010000000000000000', 0);";

/// Each names their own studio.
#[test]
fn staff_of_one_owner_read_nothing_of_a_client_of_another() {
    let asking = Asking::open();
    let studio = &asking.desk.classes.office.studio;
    let signed = asking.sign(EVE, 1);
    let asks = |by, studio| {
        let studio = id::<StudioKind>(studio);
        let office = &asking.desk.classes.office;
        let (one, all) = (
            format!("studio_id={studio}&form_answer_id={signed}"),
            format!("studio_id={studio}&person_id={}", id::<Person>(EVE)),
        );
        let note = WriteNote {
            studio_id: studio,
            person_id: id(EVE),
            ..WriteNote::example()
        };
        [
            office.ask::<GetClientForm>(by, pairs(&one)),
            office.ask::<ListClientForms>(by, pairs(&all)),
            office.ask::<ListNotes>(by, pairs(&all)),
            office.act(by, &note),
        ]
        .map(code)
    };
    assert_eq!(asks(ANA, 1), [None; 4]);
    studio.script(OTHER_OWNER);
    let hidden = [Some(ProblemCode::NotFound); 4];
    // She has a pass of the first owner. Nothing ties her to the second.
    assert_eq!((asks(CY, 1), asks(BO, 2)), ([None; 4], hidden));
    // The owner of the company is for both.
    assert_eq!(asks(ANA, 2), [None; 4]);

    // A form noted on paper is no visit, and neither is what was called off.
    let paper = NotePaperForm {
        studio_id: id(2),
        person_id: id(EVE),
        form_id: asking.form.clone(),
        edition: 1,
    };
    assert!(asking.desk.act(BO, &paper).is_ok());
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    studio.script(
        "UPDATE sessions SET studio_id = 'stu_00000000020000000000000000';
         UPDATE bookings SET state = 'cancelled';",
    );
    assert_eq!(asks(BO, 2), hidden);
    studio.script("UPDATE bookings SET state = 'attended'");
    assert_eq!(asks(BO, 2), [None; 4]);
}

#[test]
fn a_pass_or_a_visit_from_before_makes_someone_a_client() {
    for script in [
        "UPDATE entitlements SET merchant_id = 'mer_00000000020000000000000000'",
        "INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round,
           started_by, started_at)
         VALUES ('imp_1', 'mer_00000000020000000000000000', 'stu_00000000020000000000000000',
           'csv', 'not_yet', 'moved', 1, 'per_00000000010000000000000000', 0);
         INSERT INTO past_visits VALUES ('imp_1', '7', 'per_00000000050000000000000000', 'Flow',
           NULL, '2026-11-02', 'attended');",
    ] {
        let asking = Asking::open();
        let office = &asking.desk.classes.office;
        office.studio.script(OTHER_OWNER);
        let asked = format!(
            "studio_id={}&person_id={}",
            id::<StudioKind>(2),
            id::<Person>(EVE)
        );
        let look = || code(office.ask::<ListClientForms>(BO, pairs(&asked)));
        assert_eq!(look(), Some(ProblemCode::NotFound));
        office.studio.script(script);
        assert_eq!(look(), None);
    }
}

/// Health answers are kept for whoever gave them, also when their address changes.
#[test]
fn an_address_from_staff_does_not_open_an_account_with_answers() {
    let asking = Asking::open();
    let office = &asking.desk.classes.office;
    let add = AddContact {
        person_id: id(EVE),
        address: ContactAddress::Email {
            email: "new@example.com".into(),
        },
    };
    assert!(office.act(CY, &add).is_ok());
    assert_eq!(office.signs_in("new@example.com"), Some(id(EVE)));
    asking.sign(EVE, 1);
    assert_eq!(office.signs_in("new@example.com"), None);
}

/// She is a client of the first owner, so a manager of the second does not decide about her account.
#[test]
fn only_a_manager_where_someone_is_a_client_lets_them_in() {
    let asking = Asking::open();
    let office = &asking.desk.classes.office;
    office.studio.script(OTHER_OWNER);
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, added_later)
         VALUES ('cnt_00000000090000000000000000', 'per_00000000050000000000000000', 'email',
           'new@example.com', 1);",
    );
    let let_in = LetClientIn {
        person_id: id(EVE),
        contact_point_id: id(9),
    };
    let join = JoinRecords {
        keep_id: id(FLO),
        other_id: id(EVE),
    };
    assert_eq!(code(office.act(BO, &let_in)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(office.act(BO, &join)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(office.act(CY, &let_in)), None);
    assert_eq!(code(office.act(CY, &join)), None);
}

/// A parent is no client anywhere, and signed for a child who is one of the first owner.
#[test]
fn a_parent_is_let_in_where_the_child_is_a_client() {
    let asking = Asking::open();
    let office = &asking.desk.classes.office;
    office.studio.script(OTHER_OWNER);
    office.studio.script(
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
         VALUES ('per_00000000060000000000000000', 'per_00000000050000000000000000', 1, 1);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, added_later)
         VALUES ('cnt_00000000090000000000000000', 'per_00000000060000000000000000', 'email',
           'new@example.com', 1);",
    );
    assert_eq!(office.signs_in("new@example.com"), Some(id(FLO)));
    let for_child = SignForm {
        person_id: Some(id(EVE)),
        ..asking.signs(1)
    };
    assert!(asking.desk.act(FLO, &for_child).is_ok());
    assert_eq!(office.signs_in("new@example.com"), None);
    let let_in = LetClientIn {
        person_id: id(FLO),
        contact_point_id: id(9),
    };
    assert_eq!(code(office.act(BO, &let_in)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(office.act(CY, &let_in)), None);
}
