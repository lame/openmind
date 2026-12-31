//! What someone who works here does for themselves and for others: time cards, pay, and the board.

use jiff::civil::Date;
use openmind_contract::board::{
    ChangeProject, ChangeTask, CommentOnTask, CreateProject, GetTask, GetWeekPlan, MoveTask,
    PostponeTask, ProjectCreated,
};
use openmind_contract::pay::{
    AddPayExtra, EndPayTerms, HoldPay, MarkPayPaid, PayAgreed, PayExtraAdded, PayToRelease,
    ReleasePay, RemovePayExtra,
};
use openmind_contract::time_card::{
    GetTimeCard, RemoveTimeLine, SaveTimeLine, SendWeek, TimeLineSaved,
};
use openmind_core::board::TaskState;
use openmind_core::id::Person;
use openmind_core::money::Cents;

use super::super::office::{ANA, BO, CY, Office};
use super::super::pay::{agreed, flat};
use super::super::second_factor::read;
use super::super::*;
use super::{Case, EVERYONE, Scene, missing, staff_command, staff_query};

/// A Monday in the pay period that is over.
const BEFORE: Date = Date::constant(2026, 12, 28);

/// Bo teaches, and Cy keeps the books.
pub fn scene() -> Scene {
    let office = Office::pays();
    office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
           ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
           ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0);
         INSERT INTO role_grants (role_grant_id, person_id, role, studio_id, granted_at)
         VALUES
           ('rol_00000000050000000000000000', 'per_00000000050000000000000000',
             'instructor', 'stu_00000000010000000000000000', 0),
           ('rol_00000000060000000000000000', 'per_00000000060000000000000000',
             'instructor', 'stu_00000000010000000000000000', 0),
           ('rol_00000000070000000000000000', 'per_00000000070000000000000000',
             'instructor', 'stu_00000000010000000000000000', 0);",
    );
    let mut cases = time_cards(&office);
    cases.extend(tasks(&office));
    Scene {
        office,
        cases,
        who: EVERYONE,
    }
}

/// The same, for those who showed all their factors, because pay asks for that first.
pub fn pay_scene() -> Scene {
    let office = Office::pays();
    office.studio.script(
        "INSERT INTO pay_statements (statement_id, person_id, studio_id, from_on, until_on,
           total_cents, carried_cents, to_pay_cents, released_by, released_at)
         SELECT value ->> 0, value ->> 1, 'stu_00000000010000000000000000', '2026-12-21', '2026-12-27',
           100, 0, 100, 'per_00000000010000000000000000', 0
         FROM json_each('[
           [\"stm_00000000010000000000000000\", \"per_00000000020000000000000000\"],
           [\"stm_00000000020000000000000000\", \"per_00000000030000000000000000\"]]');",
    );
    office.studio.script(
        "INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind, source_kind,
           source_id, revision, created_at)
         VALUES
           ('jrn_00000000010000000000000000', 'mer_00000000010000000000000000',
             'stu_00000000010000000000000000', '2026-12-27', 'instructor_pay', 'pay_statement',
             'stm_00000000010000000000000000', 1, 0),
           ('jrn_00000000020000000000000000', 'mer_00000000010000000000000000',
             'stu_00000000010000000000000000', '2026-12-27', 'instructor_pay', 'pay_statement',
             'stm_00000000020000000000000000', 1, 0);
         INSERT INTO journal_lines (entry_id, line, account, amount_cents, other_merchant_id)
         VALUES
           ('jrn_00000000010000000000000000', 1, 'instructor_cost', 100, NULL),
           ('jrn_00000000010000000000000000', 2, 'instructor_payable', -100, NULL),
           ('jrn_00000000020000000000000000', 1, 'instructor_cost', 100, NULL),
           ('jrn_00000000020000000000000000', 2, 'instructor_payable', -100, NULL);",
    );
    let cases = pay(&office);
    Scene {
        office,
        cases,
        who: EVERYONE,
    }
}

fn time_cards(office: &Office) -> Vec<Case> {
    let mut cases = vec![staff_query(&GetTimeCard {
        studio_id: id(1),
        person_id: None,
        day: None,
    })];
    cases.push(staff_query(&GetWeekPlan::example()));
    for person in [BO, CY] {
        let person_id: Id<Person> = id(person);
        let save = SaveTimeLine {
            person_id: person_id.clone(),
            ..SaveTimeLine::example()
        };
        let saved: TimeLineSaved = read(office.act(ANA, &save));
        cases.push(staff_query(&GetTimeCard {
            studio_id: id(1),
            person_id: Some(person_id.clone()),
            day: None,
        }));
        cases.push(staff_query(&GetWeekPlan {
            studio_id: id(1),
            person_id: Some(person_id.clone()),
        }));
        cases.push(staff_command(&save));
        // Their line on the card of each, where only one of the two is right.
        for card in [BO, CY] {
            let replace = staff_command(&SaveTimeLine {
                person_id: id(card),
                time_line_id: Some(saved.time_line_id.clone()),
                ..SaveTimeLine::example()
            });
            let is_theirs = card == person;
            cases.push(if is_theirs { replace } else { missing(replace) });
        }
        cases.push(staff_command(&RemoveTimeLine {
            time_line_id: saved.time_line_id,
        }));
        cases.push(staff_command(&SendWeek {
            person_id,
            ..SendWeek::example()
        }));
    }
    cases
}

fn tasks(office: &Office) -> Vec<Case> {
    let task_id = office.has(TaskState::Todo, "Call the printer");
    let made: ProjectCreated = read(office.act(ANA, &CreateProject::example()));
    vec![
        staff_query(&GetTask {
            task_id: task_id.clone(),
        }),
        staff_command(&ChangeTask {
            task_id: task_id.clone(),
            ..ChangeTask::example()
        }),
        staff_command(&MoveTask {
            task_id: task_id.clone(),
            task_lane_id: None,
            before: None,
            ..MoveTask::example()
        }),
        staff_command(&PostponeTask {
            task_id: task_id.clone(),
            ..PostponeTask::example()
        }),
        staff_command(&CommentOnTask {
            task_id,
            ..CommentOnTask::example()
        }),
        staff_command(&ChangeProject {
            project_id: made.project_id,
            ..ChangeProject::example()
        }),
    ]
}

fn pay(office: &Office) -> Vec<Case> {
    let mut cases = Vec::new();
    for (person, statement) in [(BO, 1), (CY, 2)] {
        let person_id: Id<Person> = id(person);
        let agree = openmind_contract::pay::AgreePay {
            person_id: person_id.clone(),
            ..agreed(flat(4_000))
        };
        let made: PayAgreed = read(office.act(ANA, &agree));
        cases.push(staff_command(&agree));
        cases.push(staff_command(&EndPayTerms {
            studio_id: id(1),
            agreement_id: made.agreement_id,
            until: BEFORE,
        }));
        let extra = AddPayExtra {
            person_id: person_id.clone(),
            ..AddPayExtra::example()
        };
        let added: PayExtraAdded = read(office.act(ANA, &extra));
        cases.push(staff_command(&extra));
        cases.push(staff_command(&RemovePayExtra {
            studio_id: id(1),
            pay_extra_id: added.pay_extra_id,
        }));
        cases.push(staff_command(&HoldPay {
            person_id: person_id.clone(),
            day: BEFORE,
            ..HoldPay::example()
        }));
        cases.push(staff_command(&MarkPayPaid {
            statement_ids: vec![id(statement)],
            ..MarkPayPaid::example()
        }));
        cases.push(staff_command(&ReleasePay {
            studio_id: id(1),
            day: BEFORE,
            people: vec![PayToRelease {
                person_id,
                total: Cents::ZERO,
                to_pay: Cents::ZERO,
            }],
        }));
    }
    cases
}
