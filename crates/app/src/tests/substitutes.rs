//! Someone cannot give a class, and someone else does.

use openmind_contract::bookings::BookingMade;
use openmind_contract::schedule::{ChangeSeries, CreateSeries, Repeats, SeriesCreated};
use openmind_contract::substitutes::{
    AnswerSubstitute, AskForSubstitute, DecideSubstitute, GetSubstituteRules, ListSubstitutions,
    SetServiceTeachers, SetSubstituteRules, StopSubstitute, SubstituteAnswered, SubstituteAsked,
    SubstituteRules, SubstitutionInfo, Substitutions,
};
use openmind_core::id::{Person, Service, Session, Studio as StudioKind, Substitution};
use openmind_core::schedule::Day;
use openmind_core::substitute::{SubstitutePolicy, SubstituteState};
use openmind_ports::messages::OutgoingMessage;

use super::booking::{Desk, EVE};
use super::office::{ANA, BO, CY, wrong};
use super::schedule::{cancel, change, pairs};
use super::second_factor::read;
use super::telling::{mail, mail_at};
use super::*;

/// Two more who teach.
const IDA: u8 = 8;
const JON: u8 = 9;
/// A manager, who does not.
const KIM: u8 = 10;
/// A Friday, at six in the evening in New York.
const DAY: &str = "2027-01-08";

/// A live studio where Bo, Ida and Jon teach. Eve has booked Bo's class.
struct Cover {
    desk: Desk,
    class: Id<Session>,
}

impl Cover {
    fn open() -> Self {
        let desk = Desk::open();
        let office = &desk.classes.office;
        office.studio.script(
            r#"INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('per_00000000080000000000000000', 'Ida', 'Jung', 'active', 0, 0),
               ('per_00000000090000000000000000', 'Jon', 'Kerr', 'active', 0, 0),
               ('per_000000000a0000000000000000', 'Kim', 'Lund', 'active', 0, 0);
             INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
             VALUES
               ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email', 'bo@example.com', 1),
               ('cnt_00000000030000000000000000', 'per_00000000030000000000000000', 'email', 'cy@example.com', 1),
               ('cnt_00000000050000000000000000', 'per_00000000050000000000000000', 'email', 'eve@example.com', 1),
               ('cnt_00000000080000000000000000', 'per_00000000080000000000000000', 'email', 'ida@example.com', 1),
               ('cnt_00000000090000000000000000', 'per_00000000090000000000000000', 'email', 'jon@example.com', 1),
               ('cnt_000000000a0000000000000000', 'per_000000000a0000000000000000', 'email', 'kim@example.com', 1);
             INSERT INTO staff_profiles
             VALUES
               ('per_00000000020000000000000000', 'bo', '{"en":{"name":"Bo"}}', NULL, 0, 1),
               ('per_00000000080000000000000000', 'ida', '{"en":{"name":"Ida"}}', NULL, 1, 1),
               ('per_00000000090000000000000000', 'jon', '{"en":{"name":"Jon"}}', NULL, 2, 1);"#,
        );
        for (person, role) in [
            (IDA, Role::Instructor),
            (JON, Role::Instructor),
            (KIM, Role::Manager),
        ] {
            office.give(ANA, person, role, Some(1)).unwrap();
        }
        desk.give_pass(EVE, 10);
        let class = desk.class(DAY, 5);
        let _: BookingMade = read(desk.book(EVE, &class));
        let mut cover = Self { desk, class };
        cover.mail();
        cover
    }

    fn ask(&self, person: u8) -> Outcome {
        let ask = AskForSubstitute {
            studio_id: id(1),
            session_id: self.class.clone(),
            note: "I have a cold".into(),
        };
        self.desk.act(person, &ask)
    }

    fn asked(&self, person: u8) -> SubstituteAsked {
        read(self.ask(person))
    }

    fn list(&self, person: u8) -> Vec<SubstitutionInfo> {
        let studio = format!("studio_id={}", id::<StudioKind>(1));
        let office = &self.desk.classes.office;
        let list: Substitutions = read(office.ask::<ListSubstitutions>(person, pairs(&studio)));
        list.items
    }

    fn version(&self) -> u32 {
        self.list(ANA).first().map_or(1, |one| one.version)
    }

    fn answer(&self, person: u8, of: &Id<Substitution>, yes: bool) -> Outcome {
        self.answer_as(person, of, (yes, self.version()))
    }

    fn answer_as(&self, person: u8, of: &Id<Substitution>, (yes, version): (bool, u32)) -> Outcome {
        let answer = AnswerSubstitute {
            studio_id: id(1),
            substitution_id: of.clone(),
            yes,
            version,
        };
        self.desk.act(person, &answer)
    }

    fn state(&self, person: u8, of: &Id<Substitution>, yes: bool) -> SubstituteState {
        let answered: SubstituteAnswered = read(self.answer(person, of, yes));
        answered.state
    }

    fn decide(&self, person: u8, of: &Id<Substitution>, accept: bool) -> Outcome {
        let decide = DecideSubstitute {
            studio_id: id(1),
            substitution_id: of.clone(),
            accept,
            version: self.version(),
        };
        self.desk.act(person, &decide)
    }

    fn stop(&self, person: u8, of: &Id<Substitution>) -> Outcome {
        let stop = StopSubstitute {
            studio_id: id(1),
            substitution_id: of.clone(),
        };
        self.desk.act(person, &stop)
    }

    fn rules(&self) -> SubstituteRules {
        let studio = format!("studio_id={}", id::<StudioKind>(1));
        let office = &self.desk.classes.office;
        read(office.ask::<GetSubstituteRules>(BO, pairs(&studio)))
    }

    fn decide_that(&self, rules: SubstitutePolicy) -> Outcome {
        let set = SetSubstituteRules {
            studio_id: id(1),
            rules,
            version: self.rules().version,
        };
        self.desk.act(ANA, &set)
    }

    fn a_manager_agrees(self) -> Self {
        let rules = SubstitutePolicy {
            needs_approval: true,
            ..SubstitutePolicy::default()
        };
        assert!(self.decide_that(rules).is_ok());
        self
    }

    fn only(&self, teachers: &[u8]) -> Outcome {
        let only = SetServiceTeachers {
            service_id: self.service(),
            person_ids: teachers.iter().map(|one| id(*one)).collect(),
        };
        self.desk.act(ANA, &only)
    }

    fn service(&self) -> Id<Service> {
        self.desk.classes.service.clone()
    }

    fn gives(&self) -> Option<Id<Person>> {
        let all = self.desk.classes.all("2027-01-04", "2027-01-17");
        let class = all.into_iter().find(|one| one.session_id == self.class);
        class.unwrap().plan.instructor_id
    }

    fn mail(&mut self) -> Vec<(String, String)> {
        told(mail(&mut self.desk.classes.office))
    }

    fn mail_at(&self, now: &str) -> Vec<(String, String)> {
        told(mail_at(&self.desk.classes.office, now))
    }
}

/// Who got what, by address, up to the name of the class.
fn told(mail: Vec<OutgoingMessage>) -> Vec<(String, String)> {
    let mail = mail.into_iter().map(|one| {
        let subject = one.subject.split(" Morning flow").next();
        let subject = subject.unwrap_or_default().trim_end_matches(':');
        let to = one.to.as_str().split('@').next().unwrap_or_default();
        (to.to_owned(), subject.to_owned())
    });
    let mut mail: Vec<_> = mail.collect();
    mail.sort_unstable();
    mail
}

fn all(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let expected = expected.iter();
    expected
        .map(|(to, subject)| ((*to).to_owned(), (*subject).to_owned()))
        .collect()
}

const CAN_YOU: &str = "Can you give this class?";
const YOURS: &str = "This class is yours now";
const NOT_NEEDED: &str = "You are not needed for this class after all";
const NOBODY: &str = "Nobody has taken this class yet";

#[test]
fn the_first_yes_takes_the_class_and_its_clients_are_told() {
    let mut cover = Cover::open();
    let asked = cover.asked(BO);
    assert_eq!(asked.asked, 2);
    assert_eq!(cover.mail(), all(&[("ida", CAN_YOU), ("jon", CAN_YOU)]));
    assert_eq!(cover.gives(), Some(id(BO)));

    let of = asked.substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Found);
    assert_eq!(cover.gives(), Some(id(IDA)));
    let late = cover.answer(JON, &of, true);
    assert_eq!(code(late), Some(ProblemCode::SomeoneSaidYes));
    let told = cover.mail();
    let expected = [
        ("bo", "Ida Jung gives this class"),
        ("eve", "Your booking has changed"),
        ("ida", YOURS),
    ];
    assert_eq!(told, all(&expected));
    assert_eq!(cover.list(ANA), []);
}

#[test]
fn the_email_says_which_class_it_is_and_keeps_the_note_to_itself() {
    let mut cover = Cover::open();
    cover.asked(BO);
    let mail = mail(&mut cover.desk.classes.office);
    let text = &mail[0].text;
    for part in [
        "Can you give this class?\n",
        "Morning flow",
        "Friday, January 8 at 6:00 PM",
        "Instead of Bo Eng",
        "There is a note with it.",
    ] {
        assert!(text.contains(part), "{part} is missing in {text}");
    }
    assert!(!text.contains("cold"), "{text}");
    assert_eq!(cover.list(IDA)[0].note, "I have a cold");
    let office = &cover.desk.classes.office;
    let Actor::Person {
        id: person, roles, ..
    } = office.person(ANA)
    else {
        panic!("no person");
    };
    let agent = Actor::Agent {
        person,
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::ReadStudio],
    };
    let studio = format!("studio_id={}", id::<StudioKind>(1));
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&agent)
    };
    let seen: Substitutions = read(answer::<ListSubstitutions>(
        &office.studio.store,
        &ask,
        pairs(&studio),
    ));
    assert_eq!(seen.items[0].note, "(for people only)");
}

#[test]
fn only_those_who_are_free_and_can_give_it_are_asked() {
    let mut cover = Cover::open();
    let mut plan = cover.desk.classes.plan("18:30");
    plan.room_id = None;
    plan.instructor_id = Some(id(JON));
    let other = cover.desk.classes.on(DAY, plan);
    assert!(cover.desk.act(ANA, &other).is_ok());
    let asked = cover.asked(BO);
    assert_eq!(asked.asked, 1);
    assert_eq!(cover.mail(), all(&[("ida", CAN_YOU)]));
    assert_eq!(cover.list(JON), []);
    let taken = cover.answer(JON, &asked.substitution_id, true);
    assert_eq!(code(taken), Some(ProblemCode::InstructorTaken));
    // The desk gives no classes.
    let not_one = cover.answer(CY, &asked.substitution_id, true);
    assert_eq!(code(not_one), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_list_of_who_can_give_it_counts_before_the_role() {
    let mut cover = Cover::open();
    assert!(cover.only(&[JON, KIM, BO]).is_ok());
    assert_eq!(cover.asked(BO).asked, 2);
    assert_eq!(cover.mail(), all(&[("jon", CAN_YOU), ("kim", CAN_YOU)]));
    assert_eq!(wrong(cover.only(&[EVE]))[0].0, "person_ids");
    assert!(cover.only(&[]).is_ok());
    assert_eq!(cover.list(ANA)[0].free.len(), 2);
}

#[test]
fn instructors_ask_for_their_own_classes_and_the_desk_for_all() {
    let cover = Cover::open();
    let not_theirs = cover.ask(IDA);
    assert_eq!(code(not_theirs), Some(ProblemCode::NotAllowed));
    let of = cover.asked(CY).substitution_id;
    let twice = cover.ask(BO);
    assert_eq!(code(twice), Some(ProblemCode::AlreadyThere));
    assert_eq!(code(cover.stop(IDA, &of)), Some(ProblemCode::NotAllowed));
    let [mine] = &cover.list(BO)[..] else {
        panic!("Bo sees one");
    };
    assert!(mine.can_stop && !mine.can_answer && !mine.can_decide);
    let [theirs] = &cover.list(IDA)[..] else {
        panic!("Ida sees one");
    };
    assert!(theirs.can_answer && !theirs.can_stop && theirs.free.is_empty());
    assert!(cover.stop(BO, &of).is_ok());
    assert_eq!(cover.gives(), Some(id(BO)));
    let over = cover.answer(IDA, &of, true);
    assert_eq!(code(over), Some(ProblemCode::NotOpen));
    assert!(cover.ask(BO).is_ok());
}

#[test]
fn a_yes_waits_for_a_manager_where_the_studio_wants_that() {
    let mut cover = Cover::open().a_manager_agrees();
    let of = cover.asked(BO).substitution_id;
    cover.mail();
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    assert_eq!(cover.gives(), Some(id(BO)));
    assert_eq!(
        cover.mail(),
        all(&[("kim", "Ida Jung can give this class")])
    );
    let late = cover.answer(JON, &of, true);
    assert_eq!(code(late), Some(ProblemCode::SomeoneSaidYes));
    assert_eq!(
        code(cover.decide(CY, &of, true)),
        Some(ProblemCode::NotAllowed)
    );
    assert!(cover.decide(KIM, &of, true).is_ok());
    assert_eq!(cover.gives(), Some(id(IDA)));
    let told = cover.mail();
    let expected = [
        ("bo", "Ida Jung gives this class"),
        ("eve", "Your booking has changed"),
        ("ida", YOURS),
    ];
    assert_eq!(told, all(&expected));
}

#[test]
fn whom_a_manager_does_not_accept_is_told_and_the_others_are_asked_again() {
    let mut cover = Cover::open().a_manager_agrees();
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    let seen = cover.version();
    assert!(cover.decide(KIM, &of, false).is_ok());
    assert_eq!(cover.mail(), all(&[("ida", NOT_NEEDED), ("jon", CAN_YOU)]));
    let list = cover.list(KIM);
    assert_eq!(list[0].said_no[0].given_name, "Ida");
    assert_eq!(list[0].state, SubstituteState::Open);
    // Kim had seen Ida's yes, and Jon's is another one.
    assert_eq!(cover.state(JON, &of, true), SubstituteState::Waiting);
    let decide = DecideSubstitute {
        studio_id: id(1),
        substitution_id: of,
        accept: true,
        version: seen,
    };
    let old = cover.desk.act(KIM, &decide);
    assert_eq!(code(old), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn whoever_said_yes_can_take_it_back_while_it_waits() {
    let mut cover = Cover::open().a_manager_agrees();
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    assert_eq!(cover.state(IDA, &of, false), SubstituteState::Open);
    assert_eq!(cover.mail(), all(&[("jon", CAN_YOU)]));
    assert_eq!(cover.list(IDA), []);
}

#[test]
fn managers_hear_a_day_before_that_nobody_said_yes_and_only_once() {
    let cover = Cover::open();
    cover.asked(BO);
    let hours = |mail: Vec<(String, String)>| -> Vec<_> {
        mail.into_iter()
            .filter(|(_, what)| what == NOBODY)
            .collect()
    };
    assert_eq!(hours(cover.mail_at("2027-01-07T22:59:00Z")), []);
    let told = hours(cover.mail_at("2027-01-07T23:00:00Z"));
    assert_eq!(told, all(&[("kim", NOBODY)]));
    assert_eq!(hours(cover.mail_at("2027-01-08T01:00:00Z")), []);
}

#[test]
fn managers_hear_at_once_when_nobody_is_left_to_say_yes() {
    let mut cover = Cover::open();
    let of = cover.asked(BO).substitution_id;
    cover.mail();
    let seen = cover.version();
    assert_eq!(cover.state(IDA, &of, false), SubstituteState::Open);
    assert_eq!(cover.mail(), []);
    // A no of someone else does not get in the way of a yes.
    assert_eq!(cover.version(), seen);
    assert_eq!(cover.state(JON, &of, false), SubstituteState::Open);
    assert_eq!(cover.mail(), all(&[("kim", NOBODY)]));
    // Who changes their mind can still say it to a manager, who gives it to them.
    let version = cover.desk.classes.all(DAY, DAY)[0].version;
    let mut plan = cover.desk.classes.plan("18:00");
    plan.capacity = 5.into();
    plan.instructor_id = Some(id(JON));
    let by_hand = change(cover.class.clone(), DAY, plan, version);
    assert!(cover.desk.act(KIM, &by_hand).is_ok());
    let told = cover.mail();
    let expected = [
        ("bo", "Jon Kerr gives this class"),
        ("eve", "Your booking has changed"),
        ("jon", YOURS),
    ];
    assert_eq!(told, all(&expected));
}

#[test]
fn at_another_time_everyone_who_is_free_then_is_asked_again() {
    let mut cover = Cover::open().a_manager_agrees();
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(JON, &of, false), SubstituteState::Open);
    let seen = cover.version();
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    let mut plan = cover.desk.classes.plan("19:00");
    plan.capacity = 5.into();
    let version = cover.desk.classes.all(DAY, DAY)[0].version;
    let later = change(cover.class.clone(), DAY, plan, version);
    assert!(cover.desk.act(ANA, &later).is_ok());
    let told = cover.mail();
    let expected = [
        ("eve", "Your booking has changed"),
        ("ida", CAN_YOU),
        ("jon", CAN_YOU),
    ];
    assert_eq!(told, all(&expected));
    let old = cover.answer_as(IDA, &of, (true, seen));
    assert_eq!(code(old), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn a_class_that_is_cancelled_needs_nobody() {
    let mut cover = Cover::open().a_manager_agrees();
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    assert!(cover.desk.act(ANA, &cancel(cover.class.clone())).is_ok());
    let told = cover.mail();
    let expected = [("eve", "Cancelled by the studio"), ("ida", NOT_NEEDED)];
    assert_eq!(told, all(&expected));
    let over = cover.decide(KIM, &of, true);
    assert_eq!(code(over), Some(ProblemCode::NotOpen));
}

#[test]
fn a_change_of_the_whole_series_leaves_the_substitute_and_a_removed_class_leaves_nothing() {
    let mut cover = Cover::open();
    let series = CreateSeries {
        studio_id: id(1),
        service_id: cover.service(),
        from: "2027-01-12".into(),
        repeats: Repeats {
            days: vec![Day::Tuesday],
            every_weeks: 1.into(),
            until: None,
        },
        plan: cover.desk.classes.plan("09:00"),
    };
    let made: SeriesCreated = read(cover.desk.act(ANA, &series));
    let tuesdays = |cover: &Cover| cover.desk.classes.all("2027-01-12", "2027-01-19");
    let [first, second] = &tuesdays(&cover)[..] else {
        panic!("two Tuesdays");
    };
    cover.class = first.session_id.clone();
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Found);
    cover.class = second.session_id.clone();
    cover.asked(BO);
    let change = ChangeSeries {
        studio_id: id(1),
        series_id: made.series_id,
        from: "2027-01-12".into(),
        repeats: Repeats {
            days: vec![Day::Tuesday],
            every_weeks: 2.into(),
            until: None,
        },
        plan: cover.desk.classes.plan("10:00"),
        shift_days: 0,
        version: 1,
    };
    assert!(cover.desk.act(ANA, &change).is_ok());
    let left = tuesdays(&cover);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].plan.instructor_id, Some(id(IDA)));
    assert_eq!(left[0].plan.time, "10:00".into());
    assert_eq!(cover.list(ANA), []);
}

#[test]
fn it_ends_when_the_class_begins() {
    let mut cover = Cover::open();
    let of = cover.asked(BO).substitution_id;
    cover.desk.at("2027-01-08T23:00:00Z");
    assert_eq!(cover.list(ANA), []);
    let late = cover.answer_as(IDA, &of, (true, 1));
    assert_eq!(code(late), Some(ProblemCode::NotOpen));
    cover.desk.classes.office.run_jobs();
    let studio = &cover.desk.classes.office.studio;
    let over = "SELECT count(*) AS n FROM substitution_requests WHERE state = 'over'";
    assert_eq!(studio.count(over), 1);
}

#[test]
fn a_studio_that_is_not_live_finds_someone_without_an_email() {
    let mut cover = Cover::open();
    let studio = &cover.desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'shadow', live_from_at = NULL");
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Found);
    assert_eq!(cover.mail(), []);
    assert_eq!(cover.gives(), Some(id(IDA)));
}

#[test]
fn the_rules_of_bookings_and_of_substitutes_leave_each_other_alone() {
    let cover = Cover::open().a_manager_agrees();
    let kept = openmind_core::booking::policy::BookingPolicy {
        opens_days: 30,
        ..Default::default()
    };
    assert!(cover.desk.rules(kept).is_ok());
    assert!(cover.rules().rules.needs_approval);
    let later = SubstitutePolicy {
        warn_hours: 48,
        ..cover.rules().rules
    };
    assert!(cover.decide_that(later).is_ok());
    let stored = "SELECT policy_json ->> '$.booking.opens_days' AS n FROM studios WHERE slug = 'x'";
    assert_eq!(cover.desk.classes.office.studio.count(stored), 30);
    let never = SubstitutePolicy {
        warn_hours: 0,
        ..later
    };
    assert_eq!(wrong(cover.decide_that(never))[0].0, "rules.warn_hours");
}

#[test]
fn managers_hear_again_when_a_yes_is_taken_back_late() {
    let mut cover = Cover::open().a_manager_agrees();
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(JON, &of, false), SubstituteState::Open);
    cover.mail();
    let studio = &cover.desk.classes.office.studio;
    studio.script("UPDATE substitution_requests SET warned_at = 1");
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    assert_eq!(cover.state(IDA, &of, false), SubstituteState::Open);
    assert_eq!(cover.mail(), all(&[("kim", NOBODY)]));
}

#[test]
fn whoever_said_yes_hears_that_the_new_time_is_not_for_them() {
    let mut cover = Cover::open().a_manager_agrees();
    let mut busy = cover.desk.classes.plan("20:00");
    busy.room_id = None;
    busy.instructor_id = Some(id(IDA));
    let other = cover.desk.classes.on(DAY, busy);
    assert!(cover.desk.act(ANA, &other).is_ok());
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    let mut plan = cover.desk.classes.plan("20:00");
    plan.capacity = 5.into();
    let later = change(cover.class.clone(), DAY, plan, 1);
    assert!(cover.desk.act(ANA, &later).is_ok());
    let told = cover.mail();
    let expected = [
        ("eve", "Your booking has changed"),
        ("ida", NOT_NEEDED),
        ("jon", CAN_YOU),
    ];
    assert_eq!(told, all(&expected));
}

#[test]
fn a_yes_is_for_the_length_they_saw() {
    let mut cover = Cover::open();
    let of = cover.asked(BO).substitution_id;
    let seen = cover.version();
    cover.mail();
    let mut plan = cover.desk.classes.plan("18:00");
    plan.capacity = 5.into();
    plan.minutes = 180.into();
    let longer = change(cover.class.clone(), DAY, plan, 1);
    assert!(cover.desk.act(ANA, &longer).is_ok());
    let old = cover.answer_as(IDA, &of, (true, seen));
    assert_eq!(code(old), Some(ProblemCode::ChangedMeanwhile));
    let mail = mail(&mut cover.desk.classes.office);
    let ida = mail.iter().find(|one| one.to.as_str() == "ida@example.com");
    assert!(ida.unwrap().text.contains("6:00 PM, 180 minutes"));
}

#[test]
fn a_class_that_someone_offered_to_give_is_cancelled_and_not_just_gone() {
    let mut cover = Cover::open().a_manager_agrees();
    let class = cover
        .desk
        .classes
        .on("2027-01-12", cover.desk.classes.plan("09:00"));
    let made: openmind_contract::schedule::SessionCreated = read(cover.desk.act(ANA, &class));
    cover.class = made.session_id;
    let of = cover.asked(BO).substitution_id;
    assert_eq!(cover.state(IDA, &of, true), SubstituteState::Waiting);
    cover.mail();
    assert!(cover.desk.act(ANA, &cancel(cover.class.clone())).is_ok());
    assert_eq!(cover.mail(), all(&[("ida", NOT_NEEDED)]));
}

#[test]
fn a_list_of_people_who_all_left_is_no_list() {
    let cover = Cover::open();
    assert!(cover.only(&[JON]).is_ok());
    let studio = &cover.desk.classes.office.studio;
    studio.script(
        "UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000090000000000000000'",
    );
    let teachers: openmind_contract::substitutes::Teachers = read(
        cover
            .desk
            .classes
            .office
            .look::<crate::substitutes::rules::ListTeachers>(ANA),
    );
    assert_eq!(teachers.items, []);
    assert_eq!(cover.asked(BO).asked, 1);
}

#[test]
fn whoever_asks_is_not_counted_and_the_note_goes_when_it_is_settled() {
    let mut cover = Cover::open();
    assert!(cover.only(&[KIM]).is_ok());
    let asked = cover.asked(KIM);
    assert_eq!(asked.asked, 0);
    let of = asked.substitution_id;
    assert_eq!(cover.state(KIM, &of, true), SubstituteState::Found);
    let studio = &cover.desk.classes.office.studio;
    let kept = "SELECT count(*) AS n FROM substitution_requests WHERE note <> ''";
    assert_eq!(studio.count(kept), 0);
    cover.mail();
}
