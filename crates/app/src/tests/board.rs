//! The board: tasks, projects, lanes, and who may finish what.

use openmind_contract::board::{
    Board, ChangeProject, ChangeTask, ClosedTasks, CommentOnTask, CreateProject, CreateTask,
    GetBoard, GetTask, KindPlan, LanePlan, ListClosedTasks, MoveTask, PostponeTask, ProjectCreated,
    ProjectPlan, SetUpBoard, TaskCreated, TaskDays, TaskDetail, TaskInfo, TaskLogKind, TaskPlan,
};
use openmind_core::board::{PostponeTo, Priority, ProjectState, Review, TaskState};
use openmind_core::id::{Project, Studio as StudioKind, Task};

use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;

const HERE: u8 = 1;
/// Another studio of the same company.
const THERE: u8 = 33;

pub(super) fn called(title: &str) -> TaskPlan {
    TaskPlan {
        title: title.to_owned().into(),
        minutes: None,
        ..CreateTask::example().plan
    }
}

fn lanes(names: &[&str]) -> Vec<LanePlan> {
    let new = |name: &&str| LanePlan {
        task_lane_id: None,
        name: (*name).to_owned().into(),
    };
    names.iter().map(new).collect()
}

impl Office {
    /// Bo works at the desk, and Cy runs the studio.
    pub(super) fn with_staff() -> Self {
        let office = Self::open();
        assert!(office.give(ANA, BO, Role::FrontDesk, Some(HERE)).is_ok());
        assert!(office.give(ANA, CY, Role::Manager, Some(HERE)).is_ok());
        office
    }

    pub(super) fn asked<Q: Query>(&self, person: u8, address: &str) -> Outcome {
        let sent = Sent {
            input: Input::Pairs(address),
            idempotency_key: None,
        };
        self.ask::<Q>(person, sent)
    }

    pub(super) fn board(&self, person: u8) -> Board {
        read(self.asked::<GetBoard>(person, &format!("studio_id={}", id::<StudioKind>(HERE))))
    }

    pub(super) fn adds(&self, person: u8, state: TaskState, plan: TaskPlan) -> Outcome {
        let studio_id = id(HERE);
        let new = CreateTask {
            studio_id,
            state,
            plan,
        };
        self.act(person, &new)
    }

    pub(super) fn has(&self, state: TaskState, title: &str) -> Id<Task> {
        read::<TaskCreated>(self.adds(BO, state, called(title))).task_id
    }

    pub(super) fn task(&self, task: &Id<Task>) -> TaskDetail {
        read(self.asked::<GetTask>(BO, &format!("task_id={task}")))
    }

    pub(super) fn moves(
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
            comment: String::new().into(),
            version: now.version,
            ..MoveTask::example()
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
            .map(|task| task.plan.title.to_string())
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
                name: name.to_owned().into(),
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
        title: "Order ten mats".into(),
        notes: "Blue ones".into(),
        person_id: Some(id(CY)),
        due_on: Some("2027-01-08".parse().unwrap()),
        ..called("")
    };
    assert!(office.changes(BO, &task, plan.clone()).is_ok());
    assert!(office.changes(BO, &task, plan).is_ok());
    let comment = CommentOnTask {
        task_id: task.clone(),
        text: " Sent today. ".into(),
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
    let odd = TaskPlan {
        minutes: Some(0.into()),
        ..called("")
    };
    let named = |plan| -> Vec<String> {
        let fields = wrong(office.adds(BO, TaskState::Todo, plan)).into_iter();
        fields.map(|(field, _)| field).collect()
    };
    assert_eq!(named(odd), ["plan.title", "plan.minutes"]);
    let plan = TaskPlan {
        task_lane_id: Some(id(9)),
        task_kind_id: Some(id(9)),
        project_id: Some(id(9)),
        // Di does not work here.
        person_id: Some(id(4)),
        starts_on: Some("2027-01-09".parse().unwrap()),
        due_on: Some("2027-01-08".parse().unwrap()),
        ..called("Order mats")
    };
    assert_eq!(
        named(plan),
        [
            "plan.task_lane_id",
            "plan.task_kind_id",
            "plan.project_id",
            "plan.person_id",
            "plan.due_on",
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
        title: "Order ten mats".into(),
        ..given.clone()
    };
    assert!(office.changes(BO, &task, renamed).is_ok());
    // Everyone can still see whose it was.
    let shown = office.board(BO).tasks.remove(0);
    assert_eq!(shown.person.as_deref(), Some("Cy Fox"));
    let again = office.adds(BO, TaskState::Todo, given);
    assert_eq!(wrong(again)[0].0, "plan.person_id");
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

/// With two lanes and a kind that takes 90 minutes.
fn with_lists() -> Office {
    let office = Office::with_staff();
    let kinds = vec![KindPlan {
        task_kind_id: None,
        name: "Newsletter".into(),
        minutes: 90.into(),
    }];
    let set_up = office.sets_up(ANA, lanes(&["Marketing", "Desk"]), kinds);
    assert!(set_up.is_ok());
    office
}

#[test]
fn who_runs_one_studio_does_not_choose_the_lanes_of_all() {
    let office = Office::with_staff();
    let by_manager = office.sets_up(CY, lanes(&["Marketing"]), Vec::new());
    assert_eq!(code(by_manager), Some(ProblemCode::NotAllowed));
}

/// Whoever has the task open sees that it changed, and its log says who did it.
fn the_change_is_in_the_log(TaskDetail { task, log, .. }: &TaskDetail) {
    assert!(task.version > 1);
    let said: Vec<_> = log
        .iter()
        .skip(1)
        .map(|line| (line.what, line.person.as_str(), line.is_now.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            (TaskLogKind::Lane, "Ana Diaz", None),
            (TaskLogKind::Kind, "Ana Diaz", None),
            (TaskLogKind::Minutes, "Ana Diaz", Some("90")),
        ]
    );
}

#[test]
fn a_lane_that_goes_lets_its_open_tasks_go() {
    let office = with_lists();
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
        name: "Front desk".into(),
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
    assert_eq!(now.minutes, Some(90.into()));
    the_change_is_in_the_log(&office.task(&open));
    // What is over stays as it was.
    let after = office.task(&done).task;
    assert_eq!((after.plan, after.planned_minutes), (plan, Some(90)));
    assert_eq!(after.version, 1);
    // Until it is opened again: then it is in no lane, like the others.
    assert!(office.moves(BO, &done, TaskState::Todo, None).is_ok());
    assert_eq!(office.task(&done).task.plan.task_lane_id, None);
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
        name: "One".into(),
    };
    let other = LanePlan {
        name: "Two".into(),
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
    assert_eq!(wrong(late)[0].0, "plan.project_id");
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
    assert_eq!(first.items[0].plan.title, "Task 51".into());
    let next = format!("{here}&after={}", first.next.unwrap());
    let rest: ClosedTasks = read(office.asked::<ListClosedTasks>(BO, &next));
    let titles: Vec<_> = rest
        .items
        .iter()
        .map(|one| one.plan.title.as_typed())
        .collect();
    assert_eq!((titles, rest.next), (vec!["Task 1", "Task 0"], None));
}

/// A second studio, where only Ana works too, with a task and a project.
fn two_studios() -> (Office, Id<Task>, Id<Project>) {
    let office = Office::with_staff();
    let new = CreateTask {
        studio_id: id(THERE),
        state: TaskState::Done,
        plan: called("Not yours"),
    };
    let task = read::<TaskCreated>(office.act(ANA, &new)).task_id;
    let new = CreateProject {
        studio_id: id(THERE),
        ..CreateProject::example()
    };
    let project = read::<ProjectCreated>(office.act(ANA, &new)).project_id;
    (office, task, project)
}

#[test]
fn nothing_of_another_studio_is_seen_or_used() {
    let (office, task, project) = two_studios();
    let board = office.board(BO);
    assert_eq!((board.tasks.len(), board.projects.len()), (0, 0));
    let here = format!("studio_id={}", id::<StudioKind>(HERE));
    let closed: ClosedTasks = read(office.asked::<ListClosedTasks>(BO, &here));
    assert_eq!(closed.items.len(), 0);
    let after = office.asked::<ListClosedTasks>(BO, &format!("{here}&after={task}"));
    assert_eq!(code(after), Some(ProblemCode::NotFound));
    let plan = TaskPlan {
        project_id: Some(project.clone()),
        ..called("In their project")
    };
    let joined = office.adds(BO, TaskState::Todo, plan);
    assert_eq!(wrong(joined)[0].0, "plan.project_id");
    let change = ChangeProject {
        project_id: project,
        ..ChangeProject::example()
    };
    let changed = code(office.act(BO, &change));
    assert_eq!(changed, Some(ProblemCode::NotAllowed));
    // A place in the column of another studio is none here.
    let own = office.has(TaskState::Todo, "Ours");
    let theirs = CreateTask {
        studio_id: id(THERE),
        state: TaskState::Todo,
        plan: called("Theirs"),
    };
    let theirs = read::<TaskCreated>(office.act(ANA, &theirs)).task_id;
    let moved = office.moves(BO, &own, TaskState::Todo, Some(&theirs));
    assert_eq!(code(moved), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn nobody_undoes_a_change_of_a_task_or_project_that_they_did_not_see() {
    let office = Office::with_staff();
    let task_id = office.has(TaskState::Todo, "Order mats");
    assert!(
        office
            .changes(BO, &task_id, called("Order ten mats"))
            .is_ok()
    );
    let change = ChangeTask {
        task_id: task_id.clone(),
        plan: called("Order one mat"),
        version: 1,
    };
    let late = Some(ProblemCode::ChangedMeanwhile);
    assert_eq!(code(office.act(CY, &change)), late);
    let to = MoveTask {
        task_id: task_id.clone(),
        state: TaskState::Done,
        task_lane_id: None,
        before: None,
        version: 1,
        ..MoveTask::example()
    };
    assert_eq!(code(office.act(CY, &to)), late);
    let elsewhere = MoveTask {
        task_lane_id: Some(id(9)),
        version: 2,
        ..to
    };
    assert_eq!(wrong(office.act(CY, &elsewhere))[0].0, "task_lane_id");
    let now = office.task(&task_id).task;
    assert_eq!((now.state, now.version), (TaskState::Todo, 2));

    let change = ChangeProject {
        project_id: office.starts("Second room"),
        ..ChangeProject::example()
    };
    assert!(office.act(BO, &change).is_ok());
    assert_eq!(code(office.act(CY, &change)), late);
}

#[test]
fn a_finished_task_counts_from_when_it_was_finished() {
    let mut office = Office::with_staff();
    let task = office.has(TaskState::Done, "Order mats");
    let closed = office.task(&task).task.closed_at;
    office.now = office
        .now
        .checked_add(jiff::SignedDuration::from_hours(24))
        .unwrap();
    assert!(office.moves(BO, &task, TaskState::Done, None).is_ok());
    assert_eq!(office.task(&task).task.closed_at, closed);
}

#[test]
fn a_page_begins_anew_when_the_task_it_came_after_was_opened_again() {
    let office = Office::with_staff();
    let last = office.has(TaskState::Done, "Order mats");
    office.has(TaskState::Done, "Clean the floor");
    assert!(office.moves(BO, &last, TaskState::Todo, None).is_ok());
    let address = format!("studio_id={}&after={last}", id::<StudioKind>(HERE));
    let page: ClosedTasks = read(office.asked::<ListClosedTasks>(BO, &address));
    assert_eq!(page.items[0].plan.title, "Clean the floor".into());
}

#[test]
fn the_log_says_when_a_program_did_it() {
    let office = Office::with_staff();
    let task = office.has(TaskState::Todo, "Order mats");
    let Actor::Person {
        id: person, roles, ..
    } = office.person(CY)
    else {
        panic!("no person");
    };
    let agent = Actor::Agent {
        person,
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::Draft],
    };
    let comment = CommentOnTask {
        task_id: task.clone(),
        text: "Ordered.".into(),
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&comment).unwrap()),
        idempotency_key: Some("press-number-agent-1"),
    };
    let ask = office.studio.ask(&agent);
    assert!(execute::<CommentOnTask>(&office.studio.store, &ask, sent).is_ok());
    let log = office.task(&task).log;
    let by: Vec<_> = log
        .iter()
        .map(|line| (line.person.as_str(), line.by_program))
        .collect();
    assert_eq!(by, [("Bo Eng", false), ("Cy Fox", true)]);
}

fn due(title: &str, day: &str) -> TaskPlan {
    TaskPlan {
        starts_on: Some("2026-12-30".parse().unwrap()),
        due_on: Some(day.parse().unwrap()),
        ..called(title)
    }
}

impl Office {
    fn brings(&self, task: &Id<Task>, state: TaskState, more: MoveTask) -> Outcome {
        let to = MoveTask {
            task_id: task.clone(),
            state,
            version: self.task(task).task.version,
            ..more
        };
        self.act(BO, &to)
    }

    fn has_due(&self, title: &str, day: &str) -> Id<Task> {
        let new = self.adds(BO, TaskState::Todo, due(title, day));
        read::<TaskCreated>(new).task_id
    }

    fn postpones(&self, task: &Id<Task>, to: PostponeTo, reason: &str) -> Outcome {
        let postpone = PostponeTask {
            task_id: task.clone(),
            to,
            reason: reason.to_owned().into(),
            version: self.task(task).task.version,
        };
        self.act(BO, &postpone)
    }
}

/// The last days of a task, as text, and the week it was left from.
fn days(info: &TaskInfo) -> [String; 3] {
    let plan = &info.plan;
    [plan.starts_on, plan.due_on, info.carried_from]
        .map(|day| day.map(|day| day.to_string()).unwrap_or_default())
}

#[test]
fn what_waits_for_a_look_goes_back_only_with_a_reason() {
    let office = Office::with_staff();
    let task = office.has(TaskState::InReview, "Newsletter");
    let since = office.task(&task).task.review_since;
    assert!(since.is_some());
    let silent = office.brings(&task, TaskState::InProgress, MoveTask::example());
    assert_eq!(wrong(silent), [("comment".to_owned(), FieldCode::Missing)]);
    let said = MoveTask {
        comment: " The date is wrong. ".into(),
        ..MoveTask::example()
    };
    assert!(office.brings(&task, TaskState::InProgress, said).is_ok());
    let found = office.task(&task);
    assert_eq!((found.task.comments, found.task.review_since), (1, None));
    let last = found.log.last().unwrap();
    assert_eq!(last.is_now.as_deref(), Some("The date is wrong."));
    // Whoever finishes it, or gives it up, needs none.
    assert!(office.moves(BO, &task, TaskState::InReview, None).is_ok());
    assert!(office.moves(BO, &task, TaskState::Cancelled, None).is_ok());
}

#[test]
fn a_task_in_the_backlog_has_no_days_until_it_is_planned() {
    let office = Office::with_staff();
    let fields = wrong(office.adds(BO, TaskState::Backlog, due("Order mats", "2027-01-08")));
    let fields: Vec<_> = fields.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["plan.starts_on", "plan.due_on"]);
    let new = office.adds(BO, TaskState::Todo, due("Order mats", "2027-01-08"));
    let task = read::<TaskCreated>(new).task_id;
    assert!(office.moves(BO, &task, TaskState::Backlog, None).is_ok());
    assert_eq!(days(&office.task(&task).task), ["", "", ""]);
    let friday = TaskDays {
        starts_on: None,
        due_on: Some("2027-01-15".parse().unwrap()),
    };
    let with_days = MoveTask {
        days: Some(friday),
        ..MoveTask::example()
    };
    let waits = office.brings(&task, TaskState::Backlog, with_days.clone());
    assert_eq!(wrong(waits)[0].0, "days");
    let turned = MoveTask {
        days: Some(TaskDays {
            starts_on: Some("2027-01-16".parse().unwrap()),
            ..friday
        }),
        ..MoveTask::example()
    };
    assert_eq!(
        wrong(office.brings(&task, TaskState::Todo, turned))[0].0,
        "days"
    );
    assert!(office.brings(&task, TaskState::Todo, with_days).is_ok());
    assert_eq!(days(&office.task(&task).task), ["", "2027-01-15", ""]);
}

#[test]
fn the_backlog_is_sorted_by_priority_with_a_move() {
    let office = Office::with_staff();
    let one = office.has(TaskState::Backlog, "one");
    let two = office.has(TaskState::Backlog, "two");
    let up = MoveTask {
        priority: Some(Priority::High),
        before: Some(one),
        ..MoveTask::example()
    };
    assert!(office.brings(&two, TaskState::Backlog, up).is_ok());
    assert_eq!(office.column(TaskState::Backlog), ["two", "one"]);
    let found = office.task(&two);
    assert_eq!(found.task.plan.priority, Priority::High);
    assert_eq!(found.log.last().unwrap().what, TaskLogKind::Priority);
}

#[test]
fn a_task_that_does_not_fit_its_week_is_postponed_and_can_be_put_back() {
    let office = Office::with_staff();
    office.has(TaskState::Backlog, "Paint the door");
    let task = office.has_due("Order mats", "2027-01-08");
    assert!(office.postpones(&task, PostponeTo::NextWeek, "").is_ok());
    let next = office.task(&task).task;
    assert_eq!(days(&next), ["2026-12-30", "2027-01-15", "2027-01-04"]);
    assert_eq!((next.state, next.comments), (TaskState::Todo, 0));
    let why = "Two photo days this week.";
    assert!(office.postpones(&task, PostponeTo::Backlog, why).is_ok());
    let waits = office.task(&task).task;
    assert_eq!(days(&waits), ["", "", "2027-01-04"]);
    assert_eq!(waits.comments, 1);
    let backlog = ["Order mats", "Paint the door"];
    assert_eq!(office.column(TaskState::Backlog), backlog);
}

#[test]
fn a_task_that_was_put_off_can_be_put_back() {
    let office = Office::with_staff();
    let task = office.has_due("Order mats", "2027-01-08");
    assert!(office.postpones(&task, PostponeTo::NextWeek, "").is_ok());
    assert!(office.postpones(&task, PostponeTo::Backlog, "").is_ok());
    // Its place among those that were left changes nothing about that.
    assert!(office.moves(BO, &task, TaskState::Backlog, None).is_ok());
    assert_eq!(days(&office.task(&task).task)[2], "2027-01-04");
    let back = MoveTask {
        days: Some(TaskDays {
            starts_on: None,
            due_on: Some("2027-01-08".parse().unwrap()),
        }),
        ..MoveTask::example()
    };
    assert!(office.brings(&task, TaskState::Todo, back).is_ok());
    assert_eq!(days(&office.task(&task).task), ["", "2027-01-08", ""]);
}

#[test]
fn only_what_is_still_to_do_is_postponed() {
    let office = Office::with_staff();
    for state in [TaskState::Backlog, TaskState::InReview, TaskState::Done] {
        let task = office.has(state, "Order mats");
        let refused = office.postpones(&task, PostponeTo::NextWeek, "");
        assert_eq!(code(refused), Some(ProblemCode::WrongMoment));
    }
    let new = office.adds(BO, TaskState::Todo, due("Letter", "2026-12-31"));
    let late = read::<TaskCreated>(new).task_id;
    assert!(office.postpones(&late, PostponeTo::ThisWeek, "").is_ok());
    let found = office.task(&late).task;
    assert_eq!(days(&found), ["2026-12-30", "2027-01-07", "2026-12-28"]);
    // Whoever gives it another day has decided about it.
    assert!(
        office
            .changes(BO, &late, due("Letter", "2027-01-08"))
            .is_ok()
    );
    assert_eq!(days(&office.task(&late).task)[2], "");
}

#[test]
fn a_task_for_a_later_week_is_not_brought_nearer() {
    let office = Office::with_staff();
    let task = office.has_due("Order mats", "2027-01-19");
    let refused = office.postpones(&task, PostponeTo::NextWeek, "");
    assert_eq!(code(refused), Some(ProblemCode::WrongMoment));
    assert!(office.postpones(&task, PostponeTo::Backlog, "").is_ok());
    // A priority given in the form decides about it as much as a move does.
    let with = |priority| TaskPlan {
        priority,
        ..called("Order mats")
    };
    assert!(office.changes(BO, &task, with(Priority::Medium)).is_ok());
    let carried = |office: &Office| days(&office.task(&task).task)[2].clone();
    assert_eq!(carried(&office), "2027-01-04");
    assert!(office.changes(BO, &task, with(Priority::High)).is_ok());
    assert_eq!(carried(&office), "");
}
