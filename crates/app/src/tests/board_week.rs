//! Planning the week, and the emails about it.

use openmind_contract::board::{
    BoardEmailChoice, GetMyBoardEmails, GetWeekPlan, PostponeTask, SetMyBoardEmails, TaskCreated,
    TaskPlan, WeekPlan,
};
use openmind_contract::time_card::{SaveTimeLine, SetHourLimits, TimeLinePlan};
use openmind_core::board::{PostponeTo, Priority, TaskState};
use openmind_core::id::{Studio as StudioKind, Task};
use openmind_core::time_card::HourLimits;
use openmind_ports::messages::OutgoingMessage;

use super::accounts::block;
use super::board::called;
use super::office::{ANA, BO, CY, Office};
use super::second_factor::read;
use super::telling::mail_at;
use super::*;

const HERE: u8 = 1;
const MONDAY_AT_SEVEN: &str = "2027-01-11T12:05:00Z";

impl Office {
    fn with_addresses() -> Self {
        let office = Self::with_staff();
        office.studio.script(
            "DELETE FROM contact_points;
             INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
             SELECT replace(person_id, 'per_', 'cnt_'), person_id, 'email', lower(given_name) || '@example.com', 1
             FROM people;",
        );
        office
    }

    /// Bo has something to do by a day.
    fn due_for_bo(&self, title: &str, due_on: &str, minutes: u16, priority: Priority) -> Id<Task> {
        let plan = TaskPlan {
            person_id: Some(id(BO)),
            due_on: Some(due_on.parse().unwrap()),
            minutes: Some(minutes.into()),
            priority,
            ..called(title)
        };
        read::<TaskCreated>(self.adds(BO, TaskState::Todo, plan)).task_id
    }

    fn works_at_most(&self, usual: u16, most: u16) {
        let limits = HourLimits {
            usual_minutes: Some(usual),
            most_minutes: Some(most),
        };
        let set = SetHourLimits {
            studio_id: id(HERE),
            person_id: id(BO),
            limits,
        };
        self.act(ANA, &set).unwrap();
    }

    fn plan_of(&self, by: u8, of: u8) -> Outcome {
        let studio = id::<StudioKind>(HERE);
        let person = id::<openmind_core::id::Person>(of);
        self.asked::<GetWeekPlan>(by, &format!("studio_id={studio}&person_id={person}"))
    }

    fn mail_by(&self, now: &str) -> Vec<OutgoingMessage> {
        self.studio.script("UPDATE jobs SET next_at = 0;");
        mail_at(self, now)
    }

    fn puts_off(&self, by: u8, task: &Id<Task>, to: PostponeTo) {
        let version = self.task(task).task.version;
        let asked = PostponeTask {
            task_id: task.clone(),
            to,
            reason: "Two photo days".into(),
            version,
        };
        self.act(by, &asked).unwrap();
    }

    fn logs_minutes(&self, minutes: u16) {
        let line = SaveTimeLine {
            person_id: id(BO),
            plan: TimeLinePlan {
                day: "2027-01-04".parse().unwrap(),
                minutes: minutes.into(),
                ..SaveTimeLine::example().plan
            },
            ..SaveTimeLine::example()
        };
        self.act(BO, &line).unwrap();
    }
}

fn to<'a>(mail: &'a [OutgoingMessage], address: &str) -> &'a str {
    let mut found = mail.iter().filter(|one| one.to.as_str() == address);
    let one = found.next().map(|one| one.text.as_str());
    assert!(found.next().is_none(), "one email for {address}");
    one.unwrap_or_default()
}

fn has_all(text: &str, wanted: &[&str]) {
    for one in wanted {
        assert!(text.contains(one), "{one:?} in {text}");
    }
}

#[test]
fn a_week_that_is_too_full_gets_suggestions_and_nothing_moves() {
    let office = Office::with_staff();
    office.due_for_bo("Newsletter", "2027-01-07", 60, Priority::High);
    let mats = office.due_for_bo("Order mats", "2027-01-08", 60, Priority::Low);
    let free: WeekPlan = read(office.plan_of(BO, BO));
    // Nobody said how much Bo works.
    assert_eq!((free.suggestions.len(), free.weeks.len()), (0, 4));
    office.works_at_most(90, 120);
    let plan: WeekPlan = read(office.plan_of(BO, BO));
    let [moved] = plan.suggestions.as_slice() else {
        panic!("one suggestion: {plan:?}");
    };
    assert_eq!(moved.task_id, mats);
    assert_eq!(moved.to.unwrap().to_string(), "2027-01-15");
    let first = &plan.weeks[0];
    assert_eq!((first.limit_minutes, first.task_minutes), (Some(90), 120));
    let still = office.task(&mats).task.plan.due_on.unwrap();
    assert_eq!(still.to_string(), "2027-01-08");
}

#[test]
fn only_who_looks_after_the_team_sees_the_week_of_someone_else() {
    let office = Office::with_staff();
    assert_eq!(code(office.plan_of(CY, BO)), None);
    assert_eq!(code(office.plan_of(BO, CY)), Some(ProblemCode::NotAllowed));
}

#[test]
fn on_monday_everyone_reads_their_week_once() {
    let office = Office::with_addresses();
    office.due_for_bo("Newsletter", "2027-01-08", 60, Priority::Medium);
    office.due_for_bo("Order mats", "2027-01-13", 90, Priority::Medium);
    office.works_at_most(120, 180);
    // It is six in New York.
    assert_eq!(office.mail_by("2027-01-11T11:30:00Z").len(), 0);
    let mail = office.mail_by(MONDAY_AT_SEVEN);
    let bo = to(&mail, "bo@example.com");
    has_all(
        bo,
        &[
            "Tasks and classes this week: 2 h 30 min of 2 h, 30 min too much",
            "Left from before:\n- Newsletter",
            "- Wednesday, January 13: Order mats",
            "suggests another day for some tasks (1)",
            "Your hours of the week of Monday, January 4 are not sent yet",
        ],
    );
    let cy = to(&mail, "cy@example.com");
    has_all(cy, &["Bo Eng: 2 h 30 min of 2 h", "- Newsletter (Bo Eng)"]);
    assert_eq!(office.mail_by("2027-01-11T13:05:00Z").len(), 0);
}

#[test]
fn whoever_is_kept_out_reads_nothing_of_the_board() {
    let office = Office::with_addresses();
    office.due_for_bo("Order mats", "2027-01-13", 90, Priority::Medium);
    for person in [BO, CY] {
        office.act(ANA, &block(id(person))).unwrap();
    }
    let mail = office.mail_by(MONDAY_AT_SEVEN);
    let to_them = mail
        .iter()
        .filter(|mail| mail.to.as_str() != "ana@example.com");
    assert_eq!(to_them.count(), 0);
    to(&mail, "ana@example.com");
}

#[test]
fn on_other_days_only_what_is_due_is_worth_an_email() {
    let office = Office::with_addresses();
    office.due_for_bo("Newsletter", "2027-01-13", 60, Priority::Medium);
    assert_eq!(office.mail_by("2027-01-12T12:05:00Z").len(), 0);
    let mail = office.mail_by("2027-01-13T12:05:00Z");
    has_all(to(&mail, "bo@example.com"), &["Due today:\n- Newsletter"]);
    assert_eq!(mail.len(), 1);
    // After noon it helps nobody any more.
    assert_eq!(office.mail_by("2027-01-15T18:05:00Z").len(), 0);
    office.works_at_most(120, 180);
    let friday = office.mail_by("2027-01-22T12:05:00Z");
    has_all(
        to(&friday, "bo@example.com"),
        &["write down your hours of this week"],
    );
}

#[test]
fn who_said_no_gets_no_email() {
    let office = Office::with_addresses();
    office.due_for_bo("Newsletter", "2027-01-13", 60, Priority::Medium);
    let choice: BoardEmailChoice = read(office.look::<GetMyBoardEmails>(BO));
    assert_eq!((choice.own, choice.team), (true, None));
    let none = SetMyBoardEmails {
        own: false,
        team: false,
    };
    office.act(BO, &none).unwrap();
    office.act(CY, &none).unwrap();
    let choice: BoardEmailChoice = read(office.look::<GetMyBoardEmails>(CY));
    assert_eq!((choice.own, choice.team), (false, Some(false)));
    let mail = office.mail_by(MONDAY_AT_SEVEN);
    let all: Vec<_> = mail.iter().map(|one| one.to.as_str()).collect();
    assert_eq!(all, ["ana@example.com"]);
}

#[test]
fn who_leads_hears_at_once_what_did_not_fit() {
    let office = Office::with_addresses();
    let task = office.due_for_bo("Newsletter", "2027-01-07", 60, Priority::Medium);
    office.puts_off(BO, &task, PostponeTo::NextWeek);
    let mail = office.mail_by("2027-01-05T20:10:00Z");
    assert_eq!(mail.len(), 2);
    has_all(
        to(&mail, "cy@example.com"),
        &[
            "Bo Eng can't fit this task this week: Newsletter",
            "It was due on Thursday, January 7. It is due on Thursday, January 14 now.",
            "Why: Two photo days",
        ],
    );
    // Whoever leads needs no email about what they decided.
    let own = office.due_for_bo("Poster", "2027-01-07", 60, Priority::Medium);
    office.puts_off(CY, &own, PostponeTo::Backlog);
    assert_eq!(office.mail_by("2027-01-05T21:10:00Z").len(), 0);
}

#[test]
fn what_was_taken_back_at_once_is_not_told() {
    let mut office = Office::with_addresses();
    let task = office.due_for_bo("Newsletter", "2027-01-07", 60, Priority::Medium);
    office.puts_off(BO, &task, PostponeTo::Backlog);
    office.now = office
        .now
        .checked_add(jiff::SignedDuration::from_secs(30))
        .unwrap();
    office.moves(BO, &task, TaskState::Todo, None).unwrap();
    assert_eq!(office.mail_by("2027-01-05T20:10:00Z").len(), 0);
}

#[test]
fn a_week_over_the_most_is_told_once() {
    let office = Office::with_addresses();
    office.works_at_most(60, 120);
    office.logs_minutes(120);
    assert_eq!(office.mail_by("2027-01-05T20:10:00Z").len(), 0);
    office.logs_minutes(15);
    office.logs_minutes(15);
    let mail = office.mail_by("2027-01-05T21:10:00Z");
    let cy = to(&mail, "cy@example.com");
    has_all(
        cy,
        &["Bo Eng has 2 h 30 min in the week of Monday, January 4"],
    );
    office.logs_minutes(15);
    assert_eq!(office.mail_by("2027-01-05T22:10:00Z").len(), 0);
}
