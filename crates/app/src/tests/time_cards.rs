//! Time cards: writing time down, sending a week, approving it, and what is paid.

use jiff::civil::Date;
use openmind_contract::board::TaskPlan;
use openmind_contract::change_sets::{
    ApplyChanges, ChangeSetInfo, GetChangeSet, ProposeChanges, ProposedChange,
};
use openmind_contract::time_card::{
    ApproveWeek, GetPayHours, GetTimeCard, GiveBackWeek, ListTimeCards, PayHours, RemoveTimeLine,
    SaveTimeLine, SendWeek, SetHourLimits, SetPayPeriod, TimeCard, TimeCards, TimeLinePlan,
    TimeLineSaved,
};
use openmind_core::board::TaskState;
use openmind_core::id::{Studio as StudioKind, Task, TimeLine};
use openmind_core::time_card::{HourLimits, PayPeriod, WeekState};

use super::board::called;
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;

const HERE: u8 = 1;
/// Another studio of the same company.
const THERE: u8 = 33;
/// The week of the test, whose Tuesday it is.
const MONDAY: Date = Date::constant(2027, 1, 4);
const TUESDAY: Date = Date::constant(2027, 1, 5);

fn something(day: Date, minutes: u16) -> TimeLinePlan {
    TimeLinePlan {
        day,
        minutes: minutes.into(),
        ..SaveTimeLine::example().plan
    }
}

fn on_task(task: &Id<Task>, minutes: u16) -> TimeLinePlan {
    TimeLinePlan {
        task_id: Some(task.clone()),
        note: String::new().into(),
        ..something(MONDAY, minutes)
    }
}

/// On the card of Bo.
fn save(plan: TimeLinePlan) -> SaveTimeLine {
    SaveTimeLine {
        person_id: id(BO),
        plan,
        ..SaveTimeLine::example()
    }
}

fn limits(usual: u16, most: u16) -> SetHourLimits {
    SetHourLimits {
        studio_id: id(HERE),
        person_id: id(BO),
        limits: HourLimits {
            usual_minutes: Some(usual),
            most_minutes: Some(most),
        },
    }
}

impl Office {
    fn card_of(&self, by: u8, of: u8) -> Outcome {
        let studio = id::<StudioKind>(HERE);
        let person = id::<openmind_core::id::Person>(of);
        self.asked::<GetTimeCard>(by, &format!("studio_id={studio}&person_id={person}"))
    }

    fn card(&self, person: u8) -> TimeCard {
        read(self.asked::<GetTimeCard>(person, &format!("studio_id={}", id::<StudioKind>(HERE))))
    }

    fn cards(&self, person: u8) -> TimeCards {
        let address = format!("studio_id={}", id::<StudioKind>(HERE));
        read(self.asked::<ListTimeCards>(person, &address))
    }

    fn logs(&self, plan: TimeLinePlan) -> Id<TimeLine> {
        read::<TimeLineSaved>(self.act(BO, &save(plan))).time_line_id
    }

    fn hands_in(&self, reason: &str) -> Outcome {
        self.hands_in_for(BO, reason)
    }

    /// Bo's week, sent by someone.
    fn hands_in_for(&self, by: u8, reason: &str) -> Outcome {
        let version = self
            .studio
            .count("SELECT coalesce(max(version), 0) AS n FROM time_weeks");
        let send = SendWeek {
            person_id: id(BO),
            studio_id: id(HERE),
            monday: MONDAY,
            reason: reason.to_owned().into(),
            version: version.try_into().unwrap(),
        };
        self.act(by, &send)
    }

    fn approves(&self, by: u8, version: u32) -> Outcome {
        let approve = ApproveWeek {
            studio_id: id(HERE),
            person_id: id(BO),
            monday: MONDAY,
            version,
        };
        self.act(by, &approve)
    }

    fn gives_back(&self, because: &str) -> Outcome {
        let back = GiveBackWeek {
            studio_id: id(HERE),
            person_id: id(BO),
            monday: MONDAY,
            because: because.to_owned().into(),
            version: self.card(BO).week.version,
        };
        self.act(CY, &back)
    }

    /// Bo wrote 45 minutes, sent the week, and Cy approved it.
    fn approved() -> (Self, Id<TimeLine>) {
        let office = Self::with_staff();
        let line = office.logs(something(MONDAY, 45));
        assert!(office.hands_in("").is_ok());
        let version = office.card(BO).week.version;
        assert!(office.approves(CY, version).is_ok());
        (office, line)
    }

    /// Bo gives an hour of class on Monday, one that was called off, and Cy gives one.
    fn has_classes(&self) {
        self.studio.script(
            r#"INSERT INTO services VALUES ('svc_00000000010000000000000000', 'class', 'flow',
                 '{"en":{"name":"Flow"}}', 60, 10, 'in_person', NULL, NULL, 1);
               INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on,
                 local_time, capacity, state, place, version)
               SELECT 'ses_0000000001000000000000000' || n, 'stu_00000000010000000000000000',
                 'svc_00000000010000000000000000', 1799071200000 + n, 1799074800000 + n, '2027-01-04',
                 '09:00', 10, state, 'studio', 1
               FROM (SELECT 1 AS n, 'open' AS state UNION SELECT 2, 'cancelled' UNION SELECT 3, 'open');
               INSERT INTO session_staff (session_id, person_id, duty) VALUES
                 ('ses_00000000010000000000000001', 'per_00000000020000000000000000', 'lead'),
                 ('ses_00000000010000000000000002', 'per_00000000020000000000000000', 'lead'),
                 ('ses_00000000010000000000000003', 'per_00000000030000000000000000', 'lead');"#,
        );
    }
}

#[test]
fn time_is_written_for_a_task_or_for_something_else() {
    let office = Office::with_staff();
    let task = office.has(TaskState::Todo, "Order mats");
    office.logs(on_task(&task, 90));
    office.logs(something(TUESDAY, 45));
    let card = office.card(BO);
    let lines: Vec<_> = card
        .lines
        .iter()
        .map(|line| (line.task.as_deref(), line.plan.minutes.get()))
        .collect();
    assert_eq!(lines, [(Some("Order mats"), 90), (None, 45)]);
    assert_eq!((card.monday, card.today), (MONDAY, TUESDAY));
    assert_eq!(card.person, "Bo Eng");
    // Working on it began it.
    let task = office.task(&task);
    assert_eq!(task.task.state, TaskState::InProgress);
    assert_eq!(task.task.spent_minutes, 90);
    assert_eq!(task.log.len(), 2);
}

#[test]
fn time_never_finishes_a_task_nor_opens_it_again() {
    let office = Office::with_staff();
    for state in [TaskState::Done, TaskState::Backlog, TaskState::InReview] {
        let task = office.has(state, "Order mats");
        office.logs(on_task(&task, 15));
        assert_eq!(office.task(&task).task.state, state);
    }
}

#[test]
fn a_line_that_cannot_be_is_refused() {
    let office = Office::with_staff();
    let field = |plan| wrong(office.act(BO, &save(plan)))[0].0.clone();
    assert_eq!(
        field(something(TUESDAY.tomorrow().unwrap(), 15)),
        "plan.day"
    );
    assert_eq!(field(something(Date::constant(26, 1, 5), 15)), "plan.day");
    assert_eq!(field(something(MONDAY, 1441)), "plan.minutes");
    assert_eq!(field(something(MONDAY, 0)), "plan.minutes");
    let silent = TimeLinePlan {
        note: "  ".into(),
        ..something(MONDAY, 15)
    };
    assert_eq!(field(silent), "plan.note");
    assert_eq!(field(on_task(&id(9), 15)), "plan.task_id");
    let cancelled = office.has(TaskState::Cancelled, "Never");
    assert_eq!(field(on_task(&cancelled, 15)), "plan.task_id");
    assert_eq!(office.card(BO).week.version, 0);
}

#[test]
fn a_task_finished_long_ago_gets_no_more_time() {
    let mut office = Office::with_staff();
    let task = office.has(TaskState::Done, "Order mats");
    let line = office.logs(on_task(&task, 15));
    let later = jiff::SignedDuration::from_hours(24 * 15);
    office.now = office.now.checked_add(later).unwrap();
    let refused = wrong(office.act(BO, &save(on_task(&task, 15))));
    assert_eq!(refused[0].0, "plan.task_id");
    // What was written for it can still be put right.
    let change = SaveTimeLine {
        time_line_id: Some(line),
        ..save(on_task(&task, 30))
    };
    assert!(office.act(BO, &change).is_ok());
}

#[test]
fn a_day_has_no_more_than_its_hours_in_all_studios_together() {
    let office = Office::with_staff();
    assert!(office.give(ANA, BO, Role::FrontDesk, Some(THERE)).is_ok());
    let line = office.logs(something(MONDAY, 1425));
    let there = SaveTimeLine {
        studio_id: id(THERE),
        ..save(something(MONDAY, 30))
    };
    assert_eq!(wrong(office.act(BO, &there))[0].0, "plan.minutes");
    // The line that is replaced does not count.
    let change = SaveTimeLine {
        time_line_id: Some(line),
        ..save(something(MONDAY, 1410))
    };
    assert!(office.act(BO, &change).is_ok());
    assert!(office.act(BO, &there).is_ok());
}

#[test]
fn a_changed_line_takes_the_place_of_the_old_one_and_both_are_kept() {
    let office = Office::with_staff();
    let task = office.has(TaskState::Todo, "Order mats");
    let line = office.logs(on_task(&task, 90));
    let change = SaveTimeLine {
        time_line_id: Some(line),
        ..save(something(TUESDAY, 45))
    };
    assert!(office.act(BO, &change).is_ok());
    let card = office.card(BO);
    assert_eq!(card.lines.len(), 1);
    assert_eq!(card.lines[0].plan.minutes, 45.into());
    assert_eq!(office.task(&task).task.spent_minutes, 0);
    let count = office
        .studio
        .count("SELECT count(*) AS n FROM time_lines WHERE removed_at IS NOT NULL");
    assert_eq!(count, 1);
    // The old one is gone, so nobody changes it again.
    let late = Some(ProblemCode::ChangedMeanwhile);
    assert_eq!(code(office.act(BO, &change)), late);
    let other_week = SaveTimeLine {
        time_line_id: Some(card.lines[0].time_line_id.clone()),
        ..save(something(MONDAY.yesterday().unwrap(), 45))
    };
    assert_eq!(wrong(office.act(BO, &other_week))[0].0, "plan.day");
}

#[test]
fn a_line_is_taken_away_once() {
    let office = Office::with_staff();
    let remove = RemoveTimeLine {
        time_line_id: office.logs(something(MONDAY, 45)),
    };
    assert!(office.act(BO, &remove).is_ok());
    assert_eq!(office.card(BO).lines.len(), 0);
    let late = Some(ProblemCode::ChangedMeanwhile);
    assert_eq!(code(office.act(BO, &remove)), late);
}

#[test]
fn a_week_is_sent_and_approved_and_then_nobody_changes_it() {
    let (office, line) = Office::approved();
    let week = office.card(BO).week;
    assert_eq!(week.state, WeekState::Approved);
    assert_eq!(week.decided_by.as_deref(), Some("Cy Fox"));
    let wrong_moment = Some(ProblemCode::WrongMoment);
    let more = save(something(MONDAY, 15));
    assert_eq!(code(office.act(BO, &more)), wrong_moment);
    let remove = RemoveTimeLine { time_line_id: line };
    assert_eq!(code(office.act(BO, &remove)), wrong_moment);
    assert_eq!(code(office.hands_in("")), wrong_moment);
    // Another week is not touched by it.
    assert!(
        office
            .act(BO, &save(something(MONDAY.yesterday().unwrap(), 15)))
            .is_ok()
    );
}

#[test]
fn a_week_that_was_given_back_says_why_until_it_is_sent_again() {
    let (office, _) = Office::approved();
    assert_eq!(wrong(office.gives_back(" "))[0].0, "because");
    assert!(office.gives_back("Is Tuesday missing?").is_ok());
    office.logs(something(TUESDAY, 15));
    let week = office.card(BO).week;
    assert_eq!(week.state, WeekState::Open);
    let because = week.returned_because.as_deref();
    assert_eq!(because, Some("Is Tuesday missing?"));
    assert!(office.hands_in("").is_ok());
    let week = office.card(BO).week;
    assert_eq!((week.returned_because, week.decided_by), (None, None));
}

#[test]
fn whoever_changes_a_week_that_was_sent_sends_it_again() {
    let office = Office::with_staff();
    office.logs(something(MONDAY, 45));
    assert!(office.hands_in("").is_ok());
    let seen = office.card(BO).week.version;
    assert_eq!(office.cards(CY).waiting.len(), 1);
    office.logs(something(MONDAY, 15));
    assert_eq!(office.card(BO).week.state, WeekState::Open);
    assert_eq!(office.cards(CY).waiting.len(), 0);
    let not_sent = Some(ProblemCode::WrongMoment);
    assert_eq!(code(office.approves(CY, seen)), not_sent);
    // Sent again, but it is not what the manager saw.
    assert!(office.hands_in("").is_ok());
    let late = Some(ProblemCode::ChangedMeanwhile);
    assert_eq!(code(office.approves(CY, seen)), late);
}

#[test]
fn an_empty_week_is_not_sent() {
    let office = Office::with_staff();
    assert_eq!(code(office.hands_in("")), Some(ProblemCode::NotFound));
}

#[test]
fn a_long_week_needs_a_reason_and_classes_count_for_it() {
    let office = Office::with_staff();
    office.has_classes();
    office.logs(something(MONDAY, 45));
    assert!(office.act(CY, &limits(60, 105)).is_ok());
    let card = office.card(BO);
    assert_eq!(card.classes.len(), 1);
    let class = &card.classes[0];
    assert_eq!((class.name.as_str(), class.minutes), ("Flow", 60));
    assert_eq!(class.time, "09:00");
    assert_eq!(card.limits.most_minutes, Some(105));
    office.logs(something(MONDAY, 15));
    assert_eq!(wrong(office.hands_in(""))[0].0, "reason");
    assert!(office.hands_in("The open day").is_ok());
    let cards = office.cards(CY);
    let bo = &cards.items[1];
    assert_eq!((bo.written_minutes, bo.class_minutes), (60, 60));
    assert_eq!(bo.week.reason.as_deref(), Some("The open day"));
}

#[test]
fn limits_that_contradict_each_other_are_refused() {
    let office = Office::with_staff();
    let refused = wrong(office.act(CY, &limits(900, 600)));
    assert_eq!(refused[0].0, "most_minutes");
    let refused = wrong(office.act(CY, &limits(12_000, 12_600)));
    assert_eq!(refused[0].0, "usual_minutes");
}

#[test]
fn a_card_is_for_its_person_and_for_who_looks_after_the_team() {
    let office = Office::with_staff();
    let no = Some(ProblemCode::NotAllowed);
    assert_eq!(code(office.card_of(BO, CY)), no);
    assert!(office.card_of(BO, BO).is_ok());
    assert!(office.card_of(CY, BO).is_ok());
    let for_cy = SaveTimeLine {
        person_id: id(CY),
        ..save(something(MONDAY, 15))
    };
    assert_eq!(code(office.act(BO, &for_cy)), no);
    let line = office.act(CY, &for_cy);
    let line = read::<TimeLineSaved>(line).time_line_id;
    let remove = RemoveTimeLine {
        time_line_id: line.clone(),
    };
    assert_eq!(code(office.act(BO, &remove)), no);
    let change = SaveTimeLine {
        time_line_id: Some(line),
        ..save(something(MONDAY, 30))
    };
    // Naming oneself does not help.
    assert_eq!(code(office.act(BO, &change)), no);
    assert_eq!(code(office.approves(BO, 1)), no);
}

#[test]
fn a_manager_writes_for_someone_and_the_card_says_so() {
    let office = Office::with_staff();
    let for_bo = save(something(MONDAY, 15));
    assert!(office.act(CY, &for_bo).is_ok());
    let card = office.card(BO);
    assert_eq!(card.lines[0].written_by.as_deref(), Some("Cy Fox"));
    // Nobody writes for someone who does not work there.
    let for_stranger = SaveTimeLine {
        person_id: id(9),
        ..for_bo
    };
    let nobody = Some(ProblemCode::NotFound);
    assert_eq!(code(office.act(CY, &for_stranger)), nobody);
    assert_eq!(code(office.card_of(CY, 9)), nobody);
}

#[test]
fn who_leads_one_studio_sees_no_cards_of_another() {
    let office = Office::with_staff();
    let there = SaveTimeLine {
        studio_id: id(THERE),
        person_id: id(ANA),
        ..save(something(MONDAY, 15))
    };
    let line = read::<TimeLineSaved>(office.act(ANA, &there)).time_line_id;
    let no = Some(ProblemCode::NotAllowed);
    let remove = RemoveTimeLine {
        time_line_id: line.clone(),
    };
    assert_eq!(code(office.act(CY, &remove)), no);
    let address = format!("studio_id={}", id::<StudioKind>(THERE));
    assert_eq!(code(office.asked::<ListTimeCards>(CY, &address)), no);
    // Nor can a line be brought over from there.
    let taken = SaveTimeLine {
        time_line_id: Some(line),
        ..save(something(MONDAY, 15))
    };
    let nobody = Some(ProblemCode::NotFound);
    assert_eq!(code(office.act(ANA, &taken)), nobody);
    // Nor a task.
    let task = office.has(TaskState::Todo, "Order mats");
    let foreign = SaveTimeLine {
        studio_id: id(THERE),
        person_id: id(ANA),
        ..save(on_task(&task, 15))
    };
    assert_eq!(wrong(office.act(ANA, &foreign))[0].0, "plan.task_id");
}

#[test]
fn the_card_proposes_what_was_finished_and_says_what_is_left() {
    let office = Office::with_staff();
    let own = |title: &str, minutes| TaskPlan {
        person_id: Some(id(BO)),
        minutes,
        due_on: Some(TUESDAY),
        ..called(title)
    };
    let done = office.adds(BO, TaskState::Done, own("Order mats", Some(50.into())));
    assert!(done.is_ok());
    let open = office.adds(BO, TaskState::Todo, own("Newsletter", Some(120.into())));
    let open = read::<openmind_contract::board::TaskCreated>(open).task_id;
    office.has(TaskState::Todo, "Someone's");
    office.logs(on_task(&open, 45));
    let card = office.card(BO);
    let proposed = &card.suggestions;
    assert_eq!(proposed.len(), 1);
    assert_eq!(proposed[0].title, "Order mats");
    assert_eq!((proposed[0].day, proposed[0].minutes), (TUESDAY, Some(50)));
    assert_eq!(card.left_minutes, 75);
    let own: Vec<_> = card.tasks.iter().map(|task| task.is_own).collect();
    assert_eq!(own, [true, true, false]);
    // With time on it, it is proposed no more.
    office.logs(on_task(&proposed[0].task_id, 60));
    assert_eq!(office.card(BO).suggestions.len(), 0);
}

/// Bo wrote 45 minutes, and does not work there any more.
fn bo_left() -> (Office, Id<TimeLine>) {
    let office = Office::with_staff();
    let line = office.logs(something(MONDAY, 45));
    office
        .studio
        .script("UPDATE role_grants SET revoked_at = 1 WHERE person_id LIKE 'per_0000000002%'");
    (office, line)
}

#[test]
fn someone_who_left_is_still_paid_for_what_they_wrote() {
    let (office, _) = bo_left();
    let names = office.cards(CY).items.into_iter();
    let names: Vec<_> = names.map(|one| one.person).collect();
    assert_eq!(names, ["Ana Diaz", "Bo Eng", "Cy Fox"]);
    // The manager writes down what is missing and sends the week for them.
    assert!(office.act(CY, &save(something(TUESDAY, 15))).is_ok());
    assert!(office.hands_in_for(CY, "").is_ok());
    let card: TimeCard = read(office.card_of(CY, BO));
    assert_eq!(card.week.state, WeekState::Sent);
    assert!(office.approves(CY, card.week.version).is_ok());
}

#[test]
fn someone_who_left_sees_and_changes_nothing_any_more() {
    let (office, line) = bo_left();
    let no = Some(ProblemCode::NotAllowed);
    assert_eq!(code(office.card_of(BO, BO)), no);
    assert_eq!(code(office.act(BO, &save(something(MONDAY, 15)))), no);
    let change = SaveTimeLine {
        time_line_id: Some(line.clone()),
        ..save(something(MONDAY, 1440))
    };
    assert_eq!(code(office.act(BO, &change)), no);
    let remove = RemoveTimeLine { time_line_id: line };
    assert_eq!(code(office.act(BO, &remove)), no);
    assert_eq!(code(office.hands_in_for(BO, "")), no);
}

#[test]
fn nobody_but_a_manager_sends_the_week_of_someone_else() {
    let office = Office::with_staff();
    assert!(office.give(ANA, CY, Role::FrontDesk, Some(THERE)).is_ok());
    let there = SaveTimeLine {
        studio_id: id(THERE),
        person_id: id(CY),
        ..save(something(MONDAY, 15))
    };
    assert!(office.act(CY, &there).is_ok());
    let send = SendWeek {
        studio_id: id(HERE),
        person_id: id(CY),
        monday: MONDAY,
        reason: String::new().into(),
        version: 0,
    };
    let no = Some(ProblemCode::NotAllowed);
    assert_eq!(code(office.act(BO, &send)), no);
}

#[test]
fn hours_that_were_proposed_go_to_the_card_they_name() {
    let office = Office::with_staff();
    let Ok(serde_json::Value::Object(input)) = serde_json::to_value(save(something(MONDAY, 45)))
    else {
        panic!("no object");
    };
    let propose = ProposeChanges {
        title: "Hours of Monday".into(),
        changes: vec![ProposedChange {
            action: "save_time_line".to_owned(),
            input,
        }],
    };
    let set: ChangeSetInfo = read(office.act(BO, &propose));
    let address = format!("change_set_id={}", set.about.change_set_id);
    let set: ChangeSetInfo = read(office.asked::<GetChangeSet>(ANA, &address));
    let apply = ApplyChanges {
        change_set_id: set.about.change_set_id,
        preview_hash: set.preview_hash.unwrap(),
    };
    assert!(office.act(ANA, &apply).is_ok());
    assert_eq!(office.card(BO).lines.len(), 1);
    assert_eq!(office.card(ANA).lines.len(), 0);
}

#[test]
fn an_agent_reads_the_hours_of_others_only_if_it_may_read_about_money() {
    let office = Office::with_staff();
    let Actor::Person {
        id: person, roles, ..
    } = office.person(CY)
    else {
        panic!("no person");
    };
    let look = |scopes: &[ApiScope], of: u8| {
        let agent = Actor::Agent {
            person: person.clone(),
            roles: roles.clone(),
            held_back: Vec::new(),
            grant: id(1),
            scopes: scopes.to_vec(),
        };
        let studio = id::<StudioKind>(HERE);
        let person = id::<openmind_core::id::Person>(of);
        let address = format!("studio_id={studio}&person_id={person}");
        let sent = Sent {
            input: Input::Pairs(&address),
            idempotency_key: None,
        };
        code(answer::<GetTimeCard>(
            &office.studio.store,
            &office.studio.ask(&agent),
            sent,
        ))
    };
    assert_eq!(look(&[ApiScope::ReadStudio], CY), None);
    let no = Some(ProblemCode::NotAllowed);
    assert_eq!(look(&[ApiScope::ReadStudio], BO), no);
    assert_eq!(look(&[ApiScope::ReadStudio, ApiScope::ReadMoney], BO), None);
}

#[test]
fn a_pay_period_has_the_lines_of_its_weeks() {
    let (office, _) = Office::approved();
    let last_week = MONDAY.yesterday().unwrap();
    office.logs(something(last_week, 15));
    let ask = format!("studio_id={}&day={last_week}", id::<StudioKind>(HERE));
    let nobody_said = Some(ProblemCode::NotFound);
    assert_eq!(code(office.asked::<GetPayHours>(CY, &ask)), nobody_said);
    let period = |first_monday| SetPayPeriod {
        studio_id: id(HERE),
        period: PayPeriod {
            first_monday,
            weeks: 2,
        },
    };
    assert_eq!(wrong(office.act(CY, &period(TUESDAY)))[0].0, "first_monday");
    assert!(office.act(CY, &period(MONDAY)).is_ok());
    let hours: PayHours = read(office.asked::<GetPayHours>(CY, &ask));
    assert_eq!((hours.until, hours.lines.len()), (last_week, 1));
    assert_eq!(hours.lines[0].state, WeekState::Open);
    let before = Date::constant(2026, 12, 28);
    assert!(office.act(CY, &period(before)).is_ok());
    let hours: PayHours = read(office.asked::<GetPayHours>(CY, &ask));
    let states: Vec<_> = hours.lines.iter().map(|line| line.state).collect();
    assert_eq!(states, [WeekState::Open, WeekState::Approved]);
    let no = Some(ProblemCode::NotAllowed);
    assert_eq!(code(office.asked::<GetPayHours>(BO, &ask)), no);
}

#[test]
fn a_card_lists_the_weeks_before_this_one() {
    let (office, _) = Office::approved();
    office.logs(something(MONDAY.yesterday().unwrap(), 7));
    office.logs(something(Date::constant(2026, 12, 20), 61));
    let earlier = |address: &str| -> Vec<_> {
        let card: TimeCard = read(office.asked::<GetTimeCard>(BO, address));
        let weeks = card.earlier.into_iter();
        weeks
            .map(|week| (week.monday.to_string(), week.minutes, week.state))
            .collect()
    };
    let here = format!("studio_id={}", id::<StudioKind>(HERE));
    let before = [
        ("2026-12-28".to_owned(), 7, WeekState::Open),
        ("2026-12-14".to_owned(), 61, WeekState::Open),
    ];
    assert_eq!(earlier(&here), before);
    // The same from each week, so that nobody loses the way back.
    assert_eq!(earlier(&format!("{here}&day=2026-12-15")), before);
}
