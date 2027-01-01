//! What is proposed, what trying it shows, and who may make it happen.

use std::collections::BTreeSet;

use openmind_contract::change_sets::{
    ApplyChanges, ChangeSetInfo, ChangeSetState, ChangeSets, ChangesApplied, ChangesPreview,
    GetChangeSet, ListChangeSets, PreviewChanges, ProposeChanges, ProposedChange, RefuseChanges,
};
use openmind_contract::levels::CreateClientLevel;
use openmind_contract::problem::Param;
use openmind_contract::tags::CreateTag;
use openmind_core::id::{ApiGrant, ChangeSet};
use openmind_store::repos::change_sets::NAMED;
use serde_json::{Map, Value, json};

use super::code;
use super::office::{ANA, BO, CY, wrong};
use super::schedule::Classes;
use super::second_factor::read;
use super::*;
use crate::mcp::{Post, reply};
use crate::proposal;

fn change(action: &str, input: Value) -> ProposedChange {
    let Value::Object(input) = input else {
        panic!("an input is an object");
    };
    ProposedChange {
        action: action.to_owned(),
        input,
    }
}

/// A class of its own, every Monday and Friday, which nobody teaches yet.
fn new_class() -> Vec<ProposedChange> {
    let made = json!({ "made_by": 1, "field": "service_id" });
    vec![
        change(
            "create_service",
            json!({
                "kind": "class",
                "copy": { "en": { "name": "Slow Flow", "summary": "", "description": "" } },
                "minutes": 60, "default_capacity": 10, "delivery": "in_person",
            }),
        ),
        change(
            "create_series",
            json!({
                "studio_id": "stu_00000000010000000000000000",
                "service_id": made,
                "from": "2027-01-08",
                "repeats": { "days": ["monday", "friday"], "every_weeks": 1, "until": "2027-01-31" },
                "plan": { "time": "09:30", "minutes": 60, "capacity": 10, "online_capacity": 0 },
            }),
        ),
    ]
}

fn proposal(changes: Vec<ProposedChange>) -> ProposeChanges {
    ProposeChanges {
        title: "Classes for January".to_owned(),
        changes,
    }
}

fn apply(set: &ChangeSetInfo) -> ApplyChanges {
    ApplyChanges {
        change_set_id: set.about.change_set_id.clone(),
        preview_hash: set.preview_hash.clone().unwrap_or_default(),
    }
}

impl Classes {
    fn get(&self, person: u8, set: &Id<ChangeSet>) -> Outcome {
        let input = json!({ "change_set_id": set }).to_string();
        self.office.ask::<GetChangeSet>(
            person,
            Sent {
                input: Input::Json(&input),
                idempotency_key: None,
            },
        )
    }

    fn count(&self, sql: &'static str) -> i64 {
        self.office.studio.count(sql)
    }

    /// Flo, number 5, who only takes classes.
    fn has_client(&self) {
        self.office.studio.script(
            "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('per_00000000050000000000000000', 'Flo', 'Ito', 'active', 0, 0)",
        );
    }

    /// An assistant that Ana connected.
    fn assistant(&self) -> Assistant<'_> {
        self.office.studio.script(
            "INSERT INTO api_clients VALUES ('app', 'Helper', 'registered', '[]',
               'per_00000000010000000000000000', 0, NULL);
             INSERT INTO api_grants VALUES ('grt_00000000010000000000000000', 'app',
               'per_00000000010000000000000000', '[]', 1, NULL, 0, NULL, 1, NULL);",
        );
        Assistant {
            classes: self,
            scopes: vec![
                ApiScope::Draft,
                ApiScope::ReadPublic,
                ApiScope::EditOffer,
                ApiScope::EditSchedule,
            ],
        }
    }
}

struct Assistant<'a> {
    classes: &'a Classes,
    scopes: Vec<ApiScope>,
}

impl Assistant<'_> {
    /// Calls a tool. Answers its result, and whether it is a problem.
    fn call(&self, tool: &str, arguments: &Value) -> (Value, bool) {
        let actor = Actor::Agent {
            person: id(ANA),
            roles: owns_all(),
            held_back: Vec::new(),
            grant: id::<ApiGrant>(1),
            scopes: self.scopes.clone(),
        };
        let office = &self.classes.office;
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        });
        let post = Post {
            version: None,
            method: None,
            name: None,
            body: &body.to_string(),
        };
        let answer = reply(&office.studio.store, &ask, post).body.unwrap();
        let answer: Value = serde_json::from_str(&answer).unwrap();
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap();
        (
            serde_json::from_str(text).unwrap(),
            result["isError"] == json!(true),
        )
    }
}

#[test]
fn a_proposal_shows_what_it_would_do_and_does_nothing() {
    let classes = Classes::open();
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    assert!(set.about.needs_person);
    let [service, series] = set.changes.as_slice() else {
        panic!("two changes");
    };
    assert_eq!(service.happens["ServiceChanged"], 1);
    // The Fridays from the 8th on, and the Mondays between them.
    assert_eq!((series.happens["SeriesStarted"], series.sessions), (1, 7));
    assert_eq!(set.names["1.service_id"], "Slow Flow");
    assert_eq!(set.names["stu_00000000010000000000000000"], "X");
    assert_eq!(classes.count("SELECT count(*) AS n FROM sessions"), 0);
    assert_eq!(classes.count("SELECT count(*) AS n FROM services"), 1);
    assert_eq!(classes.count("SELECT count(*) AS n FROM change_sets"), 1);
}

#[test]
fn a_dry_run_leaves_nothing_behind() {
    let classes = Classes::open();
    let changes = new_class();
    let tried: ChangesPreview = read(classes.office.act(ANA, &PreviewChanges { changes }));
    assert!(tried.needs_person);
    assert!(tried.changes.iter().any(|change| change.sessions > 0));
    assert_eq!(classes.count("SELECT count(*) AS n FROM change_sets"), 0);
    assert_eq!(classes.count("SELECT count(*) AS n FROM series"), 0);

    let changes = vec![change("create_tag", json!({ "name": "", "color": "red" }))];
    let refused = classes.office.act(ANA, &PreviewChanges { changes });
    assert_eq!(code(refused), Some(ProblemCode::WrongFields));
    // A client learns nothing about the person that a change names.
    let about = json!({ "person_id": "per_00000000010000000000000000", "tag_id": "tag_00000000010000000000000000" });
    let changes = vec![change("tag_person", about)];
    let refused = classes.office.act(BO, &PreviewChanges { changes });
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let none = PreviewChanges { changes: vec![] };
    assert_eq!(
        code(classes.office.act(ANA, &none)),
        Some(ProblemCode::WrongFields)
    );
}

#[test]
fn a_dry_run_of_an_assistant_needs_the_same_right_as_the_change() {
    let classes = Classes::open();
    let assistant = classes.assistant();
    let dry_run = |action: &str, input: Value| {
        assistant.call(
            "run_action",
            &json!({
                "name": "preview_changes",
                "input": { "changes": [{ "action": action, "input": input }] },
                "idempotency_key": action,
            }),
        )
    };
    let (tried, failed) = dry_run("create_client_level", json!({ "name": "Gold" }));
    assert_eq!((failed, &tried["code"]), (true, &json!("not_allowed")));
    let changes = new_class().remove(0);
    let (tried, failed) = dry_run("create_service", Value::Object(changes.input));
    assert!(!failed, "{tried}");
    assert_eq!(tried["answer"]["changes"][0]["action"], "create_service");
}

#[test]
fn applying_makes_everything_at_once() {
    let classes = Classes::open();
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    let done: ChangesApplied = read(classes.office.act(ANA, &apply(&set)));
    assert_eq!(done.answers.len(), 2);
    assert_eq!(classes.all("2027-01-04", "2027-01-31").len(), 7);
    let after: ChangeSetInfo = read(classes.get(ANA, &set.about.change_set_id));
    assert_eq!(after.about.state, ChangeSetState::Applied);
    assert_eq!((after.changes[1].sessions, after.preview_hash), (7, None));
    let again = classes.office.act(ANA, &apply(&set));
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
}

#[test]
fn what_is_no_longer_the_same_has_to_be_looked_at_again() {
    let classes = Classes::open();
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    // What the set speaks of gets another name.
    classes
        .office
        .studio
        .script("UPDATE studios SET name = 'Y' WHERE name = 'X'");
    let refused = classes.office.act(ANA, &apply(&set));
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(classes.count("SELECT count(*) AS n FROM sessions"), 0);
    let now: ChangeSetInfo = read(classes.get(ANA, &set.about.change_set_id));
    assert!(classes.office.act(ANA, &apply(&now)).is_ok());

    let tag = CreateTag::example();
    let input = serde_json::to_value(&tag).unwrap();
    let set: ChangeSetInfo = read(
        classes
            .office
            .act(ANA, &proposal(vec![change("create_tag", input)])),
    );
    assert!(classes.office.act(ANA, &tag).is_ok());
    let refused = classes.office.act(ANA, &apply(&set)).unwrap_err().problem;
    assert_eq!(refused.code, ProblemCode::WrongFields);
    assert_eq!(refused.params["change"], Param::Number(1));
    // Looking at it shows the problem, and leaves nothing to agree to.
    let now: ChangeSetInfo = read(classes.get(ANA, &set.about.change_set_id));
    assert!(now.changes[0].problem.is_some());
    assert_eq!(now.preview_hash, None);
}

#[test]
fn a_wrong_proposal_says_which_change_is_wrong() {
    let classes = Classes::open();
    let mut changes = new_class();
    changes[1].input["service_id"] = json!({ "made_by": 2, "field": "service_id" });
    let problem = classes.office.act(ANA, &proposal(changes)).unwrap_err();
    assert_eq!(problem.problem.params["change"], Param::Number(2));
    assert_eq!(problem.problem.fields[0].field, "made_by");
    for action in ["no_such", "propose_changes", "change_company", "get_me"] {
        let refused = classes
            .office
            .act(ANA, &proposal(vec![change(action, json!({}))]));
        assert_eq!(wrong(refused)[0].0, "action", "{action}");
    }
    let nothing = classes.office.act(ANA, &proposal(vec![]));
    assert_eq!(wrong(nothing)[0].0, "changes");
    assert_eq!(classes.count("SELECT count(*) AS n FROM change_sets"), 0);
}

#[test]
fn nobody_proposes_or_applies_more_than_they_may_do() {
    let classes = Classes::open();
    let desk = classes.office.act(CY, &proposal(new_class()));
    assert_eq!(code(desk), Some(ProblemCode::NotAllowed));
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    // Bo does not even see it, and Ana sees those of everyone.
    let set = &set.about.change_set_id;
    assert_eq!(code(classes.get(BO, set)), Some(ProblemCode::NotFound));
    let tag = change(
        "create_tag",
        serde_json::to_value(CreateTag::example()).unwrap(),
    );
    assert!(classes.office.act(CY, &proposal(vec![tag])).is_ok());
    let seen = |person| {
        let sets: ChangeSets = read(classes.office.look::<ListChangeSets>(person));
        sets.items.len()
    };
    assert_eq!([seen(ANA), seen(BO), seen(CY)], [2, 0, 1]);
}

#[test]
fn a_proposal_can_be_dropped_and_does_not_wait_for_ever() {
    let mut classes = Classes::open();
    let first: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    let second: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    let drop = RefuseChanges {
        change_set_id: first.about.change_set_id.clone(),
    };
    assert!(classes.office.act(ANA, &drop).is_ok());
    let refused = classes.office.act(ANA, &apply(&first));
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
    classes.office.now = "2027-01-19T14:00:00Z".parse().unwrap();
    let late = classes.office.act(ANA, &apply(&second));
    assert_eq!(code(late), Some(ProblemCode::NotOpen));
    let sets: ChangeSets = read(classes.office.look::<ListChangeSets>(ANA));
    let states: Vec<_> = sets.items.iter().map(|set| set.state).collect();
    assert_eq!(states, [ChangeSetState::Expired, ChangeSetState::Refused]);
}

#[test]
fn an_assistant_plans_the_week_and_a_person_agrees() {
    let classes = Classes::open();
    let assistant = classes.assistant();
    let arguments = json!({
        "title": "Classes for January", "changes": new_class(), "idempotency_key": "january",
    });
    let (set, failed) = assistant.call("propose_changes", &arguments);
    assert!(!failed, "{set}");
    assert_eq!(set["program"], json!("Helper"));
    let id = &set["change_set_id"];
    let address = format!("https://studio.example/proposals/{}", id.as_str().unwrap());
    assert_eq!(set["address"], json!(address));
    // Sent again with the same key, it is the same proposal.
    assert_eq!(
        &assistant.call("propose_changes", &arguments).0["change_set_id"],
        id
    );

    let (refused, failed) = assistant.call(
        "apply_changes",
        &json!({
            "change_set_id": id, "preview_hash": set["preview_hash"], "idempotency_key": "apply",
        }),
    );
    assert_eq!((failed, &refused["code"]), (true, &json!("needs_person")));

    let id: Id<ChangeSet> = id.as_str().unwrap().parse().unwrap();
    let seen: ChangeSetInfo = read(classes.get(ANA, &id));
    assert!(classes.office.act(ANA, &apply(&seen)).is_ok());
    assert_eq!(classes.all("2027-01-04", "2027-01-31").len(), 7);
}

#[test]
fn an_assistant_runs_what_is_small_and_proposes_what_reaches_clients() {
    let classes = Classes::open();
    let assistant = classes.assistant();
    let service = &new_class()[0];
    let run = |key: Option<&str>| {
        let mut arguments = json!({ "name": "create_service", "input": service.input });
        if let Some(key) = key {
            arguments["idempotency_key"] = json!(key);
        }
        assistant.call("run_action", &arguments)
    };
    assert_eq!(run(None).0["code"], json!("needs_idempotency_key"));
    let (done, _) = run(Some("one"));
    assert_eq!(done["type"], json!("done"));
    let made = &done["answer"]["service_id"];

    let (proposed, _) = assistant.call(
        "run_action",
        &json!({
            "name": "archive_service", "input": { "service_id": made }, "idempotency_key": "two",
        }),
    );
    assert_eq!(proposed["type"], json!("proposed"));
    assert_eq!(
        proposed["change_set"]["names"][made.as_str().unwrap()],
        json!("Slow Flow")
    );
    assert_eq!(classes.count("SELECT count(*) AS n FROM services"), 2);
}

#[test]
fn an_assistant_proposes_only_what_it_was_allowed() {
    let classes = Classes::open();
    let mut assistant = classes.assistant();
    let arguments = json!({
        "title": "Classes", "changes": new_class(), "idempotency_key": "first",
    });
    assistant
        .scopes
        .retain(|scope| *scope != ApiScope::EditOffer);
    let (refused, failed) = assistant.call("propose_changes", &arguments);
    assert_eq!((failed, &refused["code"]), (true, &json!("not_allowed")));
}

#[test]
fn an_assistant_finds_an_action_and_reads_how_to_use_it() {
    let classes = Classes::open();
    let assistant = classes.assistant();
    let (found, _) = assistant.call("find_actions", &json!({ "words": "Series create" }));
    let names: Vec<_> = found["actions"].as_array().unwrap().iter().collect();
    assert!(
        names.iter().any(|action| action["name"] == "create_series"),
        "{found}"
    );
    let (all, _) = assistant.call("find_actions", &json!({}));
    let all = all["actions"].as_array().unwrap();
    assert!(all.iter().all(|action| action["name"] != "change_company"));
    let series = all.iter().find(|action| action["name"] == "create_series");
    assert_eq!(series.unwrap()["topic"], "series");
    let (action, _) = assistant.call("describe_action", &json!({ "name": "create_series" }));
    let nothing = Map::new();
    let properties = action["input_schema"]["properties"].as_object();
    assert!(properties.unwrap_or(&nothing).contains_key("repeats"));
    assert_eq!(action["example"]["repeats"]["every_weeks"], json!(1));
    assert_eq!(action["scope"], "edit_schedule");
    let (none, failed) = assistant.call("describe_action", &json!({ "name": "set_up" }));
    assert_eq!((failed, &none["code"]), (true, &json!("not_found")));
}

#[test]
fn a_class_that_was_moved_is_not_cancelled_with_the_old_yes() {
    let classes = Classes::open();
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    let done: ChangesApplied = read(classes.office.act(ANA, &apply(&set)));
    let first = classes.all("2027-01-08", "2027-01-08").remove(0);
    assert_eq!(done.answers.len(), 2);
    let cancel = change(
        "cancel_session",
        json!({
            "studio_id": "stu_00000000010000000000000000",
            "session_id": first.session_id, "reason": "",
        }),
    );
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(vec![cancel])));
    let name = &set.names[first.session_id.as_str()];
    assert_eq!(name, "Slow Flow, 2027-01-08 09:30, X");
    let studio = &classes.office.studio;
    studio.script("UPDATE sessions SET local_on = '2027-01-20' WHERE local_on = '2027-01-08'");
    let refused = classes.office.act(ANA, &apply(&set));
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(
        classes.count("SELECT count(*) AS n FROM sessions WHERE state = 'cancelled'"),
        0
    );
}

#[test]
fn whoever_decides_sees_where_messages_would_go() {
    let classes = Classes::open();
    classes.office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary, verified_at)
         VALUES ('cnt_00000000010000000000000000',
           'per_00000000020000000000000000', 'email', 'bo@example.com', 0, 0, NULL);",
    );
    let mut assistant = classes.assistant();
    assistant.scopes.push(ApiScope::EditPeople);
    let input = json!({
        "person_id": "per_00000000020000000000000000",
        "contact_point_id": "cnt_00000000010000000000000000",
    });
    let run = json!({ "name": "make_main_contact", "input": input, "idempotency_key": KEY });
    let (proposed, _) = assistant.call("run_action", &run);
    let set = &proposed["change_set"];
    // It may not read about people, and learns nothing from its own proposal.
    assert_eq!(set["names"], json!({}));
    // The same request again finds the same proposal.
    assert_eq!(
        assistant.call("run_action", &run),
        (proposed.clone(), false)
    );

    let id: Id<ChangeSet> = serde_json::from_value(set["change_set_id"].clone()).unwrap();
    let seen: ChangeSetInfo = read(classes.get(ANA, &id));
    assert_eq!(
        seen.names["cnt_00000000010000000000000000"],
        "bo@example.com"
    );
    assert_eq!(seen.names["per_00000000020000000000000000"], "Bo Eng");
}

#[test]
fn a_set_says_that_it_needs_a_person_also_when_only_trying_it_shows_that() {
    let classes = Classes::open();
    let mut assistant = classes.assistant();
    assistant.scopes.push(ApiScope::EditPeople);
    classes.has_client();
    // Bo works here, so how to reach Bo is not for an agent to change.
    for (person, needs_person) in [(BO, true), (5, false)] {
        let add = json!({
            "person_id": id::<openmind_core::id::Person>(person),
            "address": { "type": "phone", "phone": "+13055550199" },
        });
        let run = json!({
            "name": "propose_changes",
            "input": { "title": "A", "changes": [{ "action": "add_contact", "input": add }] },
            "idempotency_key": format!("{KEY}-{person}"),
        });
        let (done, _) = assistant.call("run_action", &run);
        assert_eq!(done["answer"]["needs_person"], needs_person, "{done}");
    }
}

/// It can become a way into the account, so a person looks at it first.
#[test]
fn an_agent_only_proposes_an_email_for_someone() {
    let classes = Classes::open();
    classes.has_client();
    let mut assistant = classes.assistant();
    assistant.scopes.push(ApiScope::EditPeople);
    let add = json!({
        "person_id": id::<openmind_core::id::Person>(5),
        "address": { "type": "email", "email": "new@example.com" },
    });
    let run = json!({ "name": "add_contact", "input": add, "idempotency_key": KEY });
    let (done, _) = assistant.call("run_action", &run);
    assert_eq!(done["type"], "proposed", "{done}");
    let set = &done["change_set"];
    assert_eq!(set["needs_person"], true, "{done}");
    let there = "SELECT count(*) AS n FROM contact_points WHERE value = 'new@example.com'";
    assert_eq!(classes.count(there), 0);
}

/// What was sent may leave out what a change clears, or say something that is ignored.
#[test]
fn a_person_sees_what_was_understood_and_not_what_was_sent() {
    let classes = Classes::open();
    let bo = "per_00000000020000000000000000";
    let changes = json!([
        { "action": "change_person",
          "input": { "person_id": bo, "details": { "given_name": "Bo" }, "version": 1 } },
        { "action": "add_contact",
          "input": { "person_id": bo, "address": { "type": "email", "email": "new@example.com",
            "made_by": 1, "field": "person_id" } } },
    ]);
    let changes = serde_json::from_value(changes).unwrap();
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(changes)));
    let details = json!({ "given_name": "Bo", "family_name": "", "pronouns": "", "born_on": null,
        "language": null });
    assert_eq!(set.changes[0].input["details"], details);
    let address = json!({ "type": "email", "email": "new@example.com" });
    assert_eq!(set.changes[1].input["address"], address);
}

#[test]
fn an_agent_does_not_learn_who_someone_is_from_what_it_makes() {
    let classes = Classes::open();
    let mut assistant = classes.assistant();
    assistant.scopes.push(ApiScope::EditPeople);
    let changes = json!([
        { "action": "create_client_level", "input": CreateClientLevel::example() },
        { "action": "give_client_level", "input": {
            "person_id": id::<openmind_core::id::Person>(CY),
            "client_level_id": { "made_by": 1, "field": "client_level_id" } } },
    ]);
    let input = json!({ "title": "A", "changes": changes });
    let run = json!({ "name": "propose_changes", "input": input, "idempotency_key": KEY });
    let (done, _) = assistant.call("run_action", &run);
    let names = &done["answer"]["names"];
    assert!(names["1.client_level_id"].is_string(), "{done}");
    assert!(names["2.person_level_id"].is_null(), "{done}");
    assert!(!done.to_string().contains("Fox"), "{done}");
}

#[test]
fn what_is_named_by_its_client_counts_as_about_people() {
    let named = ["req_1", "std_1", "plc_1"];
    let mut tried = proposal::Tried::default();
    for id in named {
        tried.name(id.to_owned(), id, "Cy Fox".to_owned());
    }
    assert_eq!(tried.about_people.len(), named.len());
}

#[test]
fn an_agent_sees_only_what_it_proposed() {
    let classes = Classes::open();
    let set: ChangeSetInfo = read(classes.office.act(ANA, &proposal(new_class())));
    let assistant = classes.assistant();
    let one = json!({ "change_set_id": set.about.change_set_id });
    for (tool, input) in [("get_change_set", &one), ("refuse_changes", &one)] {
        let run = json!({ "name": tool, "input": input, "idempotency_key": KEY });
        let (problem, is_problem) = assistant.call("run_action", &run);
        assert!(
            is_problem && problem["code"] == "not_found",
            "{tool}: {problem}"
        );
    }
    let (sets, _) = assistant.call("run_action", &json!({ "name": "list_change_sets" }));
    assert_eq!(sets["answer"]["items"], json!([]));
}

/// A person could not see what a change is about if one of its ids had no name.
#[test]
fn everything_a_change_can_speak_of_has_a_name() {
    let tools: Vec<Value> =
        serde_json::from_str(include_str!("../../../../generated/mcp-tools.json")).unwrap();
    let mut kinds = BTreeSet::new();
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        if proposal::action(name).is_some() {
            let schema = tool["inputSchema"].to_string();
            let ids = schema
                .split("\"^")
                .skip(1)
                .filter_map(|rest| rest.split_once("_["));
            kinds.extend(ids.map(|(kind, _)| kind.to_owned()));
        }
    }
    assert!(kinds.len() > 10, "{kinds:?}");
    let database = &Studio::set_up().store.0;
    for kind in kinds {
        let (_, sql) = NAMED
            .iter()
            .find(|(named, _)| *named == kind)
            .unwrap_or_else(|| {
                panic!("{kind} needs a line in NAMED");
            });
        let nobody =
            database.look(|tx| tx.rows(sql, &["none".into()], |row| row.maybe_text("name")));
        let nobody: Result<Vec<Option<String>>, DbFault> = nobody;
        assert_eq!(nobody, Ok(vec![]), "{kind}");
    }
}
