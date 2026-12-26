//! The board: tasks, projects, lanes, and who may finish what.

use openmind_contract::board::{
    Board, ChangeProject, ChangeTask, ClosedTasks, CommentOnTask, CreateProject, CreateTask,
    GetBoard, GetTask, KindPlan, LanePlan, ListClosedTasks, MoveTask, ProjectCreated, ProjectPlan,
    SetUpBoard, TaskCreated, TaskDetail, TaskInfo, TaskLogKind, TaskPlan,
};
use openmind_core::board::{ProjectState, Review, TaskState};
use openmind_core::id::{Project, Studio as StudioKind, Task};

use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;

const HERE: u8 = 1;

fn called(title: &str) -> TaskPlan {
    TaskPlan {
        title: title.to_owned(),
        minutes: None,
        ..CreateTask::example().plan
    }
}

fn lanes(names: &[&str]) -> Vec<LanePlan> {
    let new = |name: &&str| LanePlan {
        task_lane_id: None,
        name: (*name).to_owned(),
    };
    names.iter().map(new).collect()
}

impl Office {
    /// Bo works at the desk, and Cy runs the studio.
    fn with_staff() -> Self {
        let office = Self::open();
        assert!(office.give(ANA, BO, Role::FrontDesk, Some(HERE)).is_ok());
        assert!(office.give(ANA, CY, Role::Manager, Some(HERE)).is_ok());
        office
    }

    fn asked<Q: Query>(&self, person: u8, address: &str) -> Outcome {
        let sent = Sent {
            input: Input::Pairs(address),
            idempotency_key: None,
        };
        self.ask::<Q>(person, sent)
    }

    fn board(&self, person: u8) -> Board {
        read(self.asked::<GetBoard>(person, &format!("studio_id={}", id::<StudioKind>(HERE))))
    }

    fn adds(&self, person: u8, state: TaskState, plan: TaskPlan) -> Outcome {
        let studio_id = id(HERE);
        let new = CreateTask {
            studio_id,
            state,
            plan,
        };
        self.act(person, &new)
    }

    fn has(&self, state: TaskState, title: &str) -> Id<Task> {
        read::<TaskCreated>(self.adds(BO, state, called(title))).task_id
    }

    fn task(&self, task: &Id<Task>) -> TaskDetail {
        read(self.asked::<GetTask>(BO, &format!("task_id={task}")))
    }

    fn moves(
        &self,
        person: u8,
        task: &Id<Task>,
        state: TaskState,
        before: Option<&Id<Task>>,
    ) -> Outcome {
        let now = self.task(task).task;
        let to = MoveTask {
            task_id: task.clone(),
            state,
            task_lane_id: now.plan.task_lane_id,
            before: before.cloned(),
            version: now.version,
        };
        self.act(person, &to)
    }

    fn changes(&self, person: u8, task: &Id<Task>, plan: TaskPlan) -> Outcome {
        let change = ChangeTask {
            task_id: task.clone(),
            plan,
            version: self.task(task).task.version,
        };
        self.act(person, &change)
    }

    fn column(&self, state: TaskState) -> Vec<String> {
        let tasks = self.board(BO).tasks.into_iter();
        tasks
            .filter(|task| task.state == state)
            .map(|task| task.plan.title)
            .collect()
    }

    fn sets_up(&self, person: u8, lanes: Vec<LanePlan>, kinds: Vec<KindPlan>) -> Outcome {
        let version = self.board(ANA).version;
        let lists = SetUpBoard {
            lanes,
            kinds,
            version,
        };
        self.act(person, &lists)
    }

    fn starts(&self, name: &str) -> Id<Project> {
        let new = CreateProject {
            studio_id: id(HERE),
            plan: ProjectPlan {
                name: name.to_owned(),
                ..CreateProject::example().plan
            },
        };
        read::<ProjectCreated>(self.act(BO, &new)).project_id
    }
}

#[test]
fn a_new_board_is_empty_and_works_at_once() {
    let office = Office::with_staff();
    let board = office.board(BO);
    assert_eq!((board.lanes.len(), board.tasks.len()), (0, 0));
    assert_eq!(board.today.to_string(), "2027-01-05");
    let people: Vec<_> = board.people.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(people, ["Ana Diaz", "Bo Eng", "Cy Fox"]);
    office.has(TaskState::Todo, " Order mats ");
    assert_eq!(office.column(TaskState::Todo), ["Order mats"]);
}

#[test]
fn tasks_stand_in_the_order_that_people_give_them() {
    let office = Office::with_staff();
    let one = office.has(TaskState::Todo, "one");
    office.has(TaskState::Todo, "two");
    let three = office.has(TaskState::Todo, "three");
    let version = office.task(&one).task.version;
    assert!(
        office
            .moves(BO, &three, TaskState::Todo, Some(&one))
            .is_ok()
    );
    assert_eq!(office.column(TaskState::Todo), ["three", "one", "two"]);
    // Making room for another is no change of a task.
    assert_eq!(office.task(&one).task.version, version);
    assert!(office.moves(BO, &one, TaskState::InProgress, None).is_ok());
    assert_eq!(office.column(TaskState::Todo), ["three", "two"]);
    assert_eq!(office.column(TaskState::InProgress), ["one"]);
    // It is no longer in that column.
    let late = office.moves(BO, &three, TaskState::Todo, Some(&one));
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn a_task_that_needs_a_look_is_finished_by_who_may_look() {
    let office = Office::with_staff();
    let plan = TaskPlan {
        review: Review::Needed,
        ..called("Newsletter")
    };
    let task = read::<TaskCreated>(office.adds(BO, TaskState::Todo, plan.clone())).task_id;
    let refused = office.moves(BO, &task, TaskState::Done, None);
    assert_eq!(code(refused), Some(ProblemCode::NeedsReview));
    let around = office.changes(BO, &task, called("Newsletter"));
    assert_eq!(code(around), Some(ProblemCode::NeedsReview));
    let at_once = office.adds(BO, TaskState::Done, plan);
    assert_eq!(code(at_once), Some(ProblemCode::NeedsReview));
    assert!(office.moves(BO, &task, TaskState::InReview, None).is_ok());
    assert!(office.moves(CY, &task, TaskState::Done, None).is_ok());
    assert!(office.task(&task).task.closed_at.is_some());
    // Bo may move it back, and then it is open again.
    assert!(office.moves(BO, &task, TaskState::Todo, None).is_ok());
    assert_eq!(office.task(&task).task.closed_at, None);
}

#[test]
fn everything_that_happens_to_a_task_stays_in_its_log() {
    let office = Office::with_staff();
    let task = office.has(TaskState::Todo, "Order mats");
    let plan = TaskPlan {
        title: "Order ten mats".to_owned(),
        notes: "Blue ones".to_owned(),
        person_id: Some(id(CY)),
        due_on: Some("2027-01-08".parse().unwrap()),
        ..called("")
    };
    assert!(office.changes(BO, &task, plan.clone()).is_ok());
    assert!(office.changes(BO, &task, plan).is_ok());
    let comment = CommentOnTask {
        task_id: task.clone(),
        text: " Sent today. ".to_owned(),
    };
    assert!(office.act(CY, &comment).is_ok());
    assert!(office.moves(CY, &task, TaskState::Done, None).is_ok());
    let found = office.task(&task);
    assert_eq!(found.task.comments, 1);
    let text = |text: &Option<String>| text.clone().unwrap_or_default();
    let log: Vec<_> = found
        .log
        .iter()
        .map(|line| (line.what, text(&line.was), text(&line.is_now)))
        .collect();
    let said = |what, was: &str, is_now: &str| (what, was.to_owned(), is_now.to_owned());
    assert_eq!(
        log,
        [
            said(TaskLogKind::Made, "", "todo"),
            said(TaskLogKind::Title, "Order mats", "Order ten mats"),
            said(TaskLogKind::Person, "", "Cy Fox"),
            said(TaskLogKind::DueOn, "", "2027-01-08"),
            said(TaskLogKind::Notes, "", ""),
            said(TaskLogKind::Comment, "", "Sent today."),
            said(TaskLogKind::State, "todo", "done"),
        ]
    );
    assert_eq!(found.log[0].person, "Bo Eng");
}

#[test]
fn a_task_that_does_not_fit_the_studio_is_refused() {
    let office = Office::with_staff();
    let plan = TaskPlan {
        title: String::new(),
        task_lane_id: Some(id(9)),
        task_kind_id: Some(id(9)),
        project_id: Some(id(9)),
        // Di does not work here.
        person_id: Some(id(4)),
        starts_on: Some("2027-01-09".parse().unwrap()),
        due_on: Some("2027-01-08".parse().unwrap()),
        minutes: Some(0),
        ..called("")
    };
    let fields = wrong(office.adds(BO, TaskState::Todo, plan));
    let fields: Vec<_> = fields.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(
        fields,
        [
            "title",
            "task_lane_id",
            "task_kind_id",
            "project_id",
            "person_id",
            "due_on",
            "minutes"
        ]
    );
}

#[test]
fn a_task_stays_with_someone_who_left_until_it_is_given_away() {
    let office = Office::with_staff();
    let given = TaskPlan {
        person_id: Some(id(CY)),
        ..called("Order mats")
    };
    let task = read::<TaskCreated>(office.adds(BO, TaskState::Todo, given.clone())).task_id;
    office
        .studio
        .script("UPDATE role_grants SET revoked_at = 1 WHERE person_id LIKE '%3000%'");
    let renamed = TaskPlan {
        title: "Order ten mats".to_owned(),
        ..given.clone()
    };
    assert!(office.changes(BO, &task, renamed).is_ok());
    let again = office.adds(BO, TaskState::Todo, given);
    assert_eq!(wrong(again)[0].0, "person_id");
}

#[test]
fn the_board_of_a_studio_is_for_those_who_work_there() {
    let office = Office::with_staff();
    let task = office.has(TaskState::Todo, "Order mats");
    // Cy goes to another one.
    office.studio.script(
        "UPDATE role_grants SET studio_id = 'stu_00000000110000000000000000'
         WHERE person_id = 'per_00000000030000000000000000'",
    );
    let address = format!("task_id={task}");
    let seen = code(office.asked::<GetTask>(CY, &address));
    assert_eq!(seen, Some(ProblemCode::NotAllowed));
    let moved = office.moves(CY, &task, TaskState::Done, None);
    assert_eq!(code(moved), Some(ProblemCode::NotAllowed));
    let new = office.adds(CY, TaskState::Todo, called("Not here"));
    assert_eq!(code(new), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_lane_that_goes_lets_its_open_tasks_go() {
    let office = Office::with_staff();
    let kinds = vec![KindPlan {
        task_kind_id: None,
        name: "Newsletter".to_owned(),
        minutes: 90,
    }];
    let by_manager = office.sets_up(CY, lanes(&["Marketing"]), Vec::new());
    assert_eq!(code(by_manager), Some(ProblemCode::NotAllowed));
    assert!(
        office
            .sets_up(ANA, lanes(&["Marketing", "Desk"]), kinds)
            .is_ok()
    );
    let board = office.board(BO);
    let plan = TaskPlan {
        task_lane_id: Some(board.lanes[0].task_lane_id.clone()),
        task_kind_id: Some(board.kinds[0].task_kind_id.clone()),
        ..called("January newsletter")
    };
    let open = read::<TaskCreated>(office.adds(BO, TaskState::Todo, plan.clone())).task_id;
    let done = read::<TaskCreated>(office.adds(BO, TaskState::Done, plan.clone())).task_id;
    assert_eq!(office.task(&open).task.planned_minutes, Some(90));
    let kept = vec![LanePlan {
        task_lane_id: Some(board.lanes[1].task_lane_id.clone()),
        name: "Front desk".to_owned(),
    }];
    assert!(office.sets_up(ANA, kept, Vec::new()).is_ok());
    let names: Vec<_> = office
        .board(BO)
        .lanes
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(names, ["Front desk"]);
    let TaskInfo { plan: now, .. } = office.task(&open).task;
    assert_eq!((now.task_lane_id, now.task_kind_id), (None, None));
    assert_eq!(now.minutes, Some(90));
    // What is over stays as it was.
    let after = office.task(&done).task;
    assert_eq!((after.plan, after.planned_minutes), (plan, Some(90)));
}

#[test]
fn lanes_have_names_of_their_own_and_nobody_undoes_a_change_they_did_not_see() {
    let office = Office::with_staff();
    let twice = office.sets_up(ANA, lanes(&["Desk", "desk"]), Vec::new());
    assert_eq!(wrong(twice), [("lanes".to_owned(), FieldCode::Taken)]);
    assert!(office.sets_up(ANA, lanes(&["Desk"]), Vec::new()).is_ok());
    let late = SetUpBoard {
        lanes: lanes(&["Marketing"]),
        kinds: Vec::new(),
        version: 0,
    };
    let late = office.act(ANA, &late);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    let desk = &office.board(BO).lanes[0];
    let same = LanePlan {
        task_lane_id: Some(desk.task_lane_id.clone()),
        name: "One".to_owned(),
    };
    let other = LanePlan {
        name: "Two".to_owned(),
        ..same.clone()
    };
    let twice = office.sets_up(ANA, vec![same, other], Vec::new());
    assert_eq!(wrong(twice), [("lanes".to_owned(), FieldCode::WrongForm)]);
}

#[test]
fn a_project_shows_how_far_it_is() {
    let office = Office::with_staff();
    let project = office.starts("Second room");
    let part = |title| TaskPlan {
        project_id: Some(project.clone()),
        ..called(title)
    };
    for (state, title) in [
        (TaskState::Todo, "Paint"),
        (TaskState::Done, "Measure"),
        (TaskState::Cancelled, "Carpet"),
    ] {
        assert!(office.adds(BO, state, part(title)).is_ok());
    }
    let found = &office.board(BO).projects[0];
    assert_eq!((found.tasks, found.tasks_done), (2, 1));
    let done = ChangeProject {
        project_id: project.clone(),
        plan: ProjectPlan {
            state: ProjectState::Done,
            ..found.plan.clone()
        },
        version: found.version,
    };
    assert!(office.act(BO, &done).is_ok());
    // One that is over takes no more tasks, but keeps those it has.
    let late = office.adds(BO, TaskState::Todo, part("Lamps"));
    assert_eq!(wrong(late)[0].0, "project_id");
    let paint = office.board(BO).tasks.remove(0);
    assert!(
        office
            .changes(BO, &paint.task_id, part("Paint it blue"))
            .is_ok()
    );
    // Its name is free for the next one.
    office.starts("Second room");
}

#[test]
fn finished_tasks_leave_the_board_and_can_be_looked_up() {
    let mut office = Office::with_staff();
    for number in 0..52 {
        office.has(TaskState::Done, &format!("Task {number}"));
        office.now = office
            .now
            .checked_add(jiff::SignedDuration::from_secs(1))
            .unwrap();
    }
    assert_eq!(office.board(BO).tasks.len(), 52);
    office.now = office
        .now
        .checked_add(jiff::SignedDuration::from_hours(15 * 24))
        .unwrap();
    assert_eq!(office.board(BO).tasks.len(), 0);
    let here = format!("studio_id={}", id::<StudioKind>(HERE));
    let first: ClosedTasks = read(office.asked::<ListClosedTasks>(BO, &here));
    assert_eq!(first.items[0].plan.title, "Task 51");
    let next = format!("{here}&after={}", first.next.unwrap());
    let rest: ClosedTasks = read(office.asked::<ListClosedTasks>(BO, &next));
    let titles: Vec<_> = rest
        .items
        .iter()
        .map(|one| one.plan.title.as_str())
        .collect();
    assert_eq!((titles, rest.next), (vec!["Task 1", "Task 0"], None));
}
