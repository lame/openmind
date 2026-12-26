//! What is set for live, for all tests and for one test deployment, and who gets which.

use openmind_contract::sign_in::Token;
use openmind_contract::variables::{
    ForgetDeployment, MakeTestKey, ReadTestVariables, RemoveTestKey, RemoveVariable, SaveVariable,
    TestKey, TestVariables, VariablePlace, Variables,
};
use openmind_core::keys::RootKey;
use openmind_core::variable::Variable;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::*;
use crate::variables::{ListVariables, live_values};

fn send<C: Command + Serialize>(studio: &Studio, actor: &Actor, command: &C) -> Outcome {
    let input = serde_json::to_string(command).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: None,
    };
    let key = format!("{}-{}", C::FACTS.name, studio.ids.next("per"));
    let sent = Sent {
        idempotency_key: Some(&key),
        ..sent
    };
    execute::<C>(&studio.store, &studio.ask(actor), sent)
}

fn read<T: DeserializeOwned>(outcome: Outcome) -> T {
    serde_json::from_str(&outcome.unwrap().body).unwrap()
}

fn on(name: &str) -> VariablePlace {
    VariablePlace::Deployment {
        name: name.to_owned(),
    }
}

fn save(studio: &Studio, name: Variable, place: VariablePlace, value: &str) -> Outcome {
    let value = Token(Secret::new(value.to_owned()));
    send(studio, &owner(1), &SaveVariable { name, place, value })
}

fn list(studio: &Studio) -> Variables {
    read(answer::<ListVariables>(
        &studio.store,
        &studio.ask(&owner(1)),
        NOTHING,
    ))
}

fn new_key(studio: &Studio) -> Token {
    let made: TestKey = read(send(studio, &owner(1), &MakeTestKey {}));
    made.key
}

fn asks(studio: &Studio, key: &Token, deployment: Option<&str>) -> Outcome {
    let asked = ReadTestVariables {
        key: key.clone(),
        deployment: deployment.map(str::to_owned),
    };
    send(studio, &Actor::Visitor, &asked)
}

/// As `NAME=value`.
fn gets(studio: &Studio, key: &Token, deployment: Option<&str>) -> Vec<String> {
    let said: TestVariables = read(asks(studio, key, deployment));
    let values = said.values.iter();
    values
        .map(|one| format!("{}={}", one.name, one.value.0.reveal()))
        .collect()
}

fn live(studio: &Studio, name: Variable) -> Option<String> {
    let values = live_values(&studio.store, &studio.secrets.root).unwrap();
    values.get(name).map(|value| value.reveal().to_owned())
}

fn wrong_field(outcome: Outcome) -> (String, FieldCode) {
    let mut fields = outcome.unwrap_err().problem.fields;
    assert_eq!(fields.len(), 1);
    let wrong = fields.remove(0);
    (wrong.field, wrong.code)
}

#[test]
fn what_is_live_and_what_is_for_tests_never_mix() {
    let studio = Studio::set_up();
    let set = |place, value| save(&studio, Variable::EmailFrom, place, value).unwrap();
    set(VariablePlace::Live, " live@example.com ");
    let key = new_key(&studio);
    assert_eq!(gets(&studio, &key, Some("pr-12")), [""; 0]);
    set(VariablePlace::Test, "test@example.com");
    set(on("pr-12"), "twelve@example.com");
    let live = live(&studio, Variable::EmailFrom);
    assert_eq!(live.as_deref(), Some("live@example.com"));
    for (deployment, address) in [
        (Some("pr-12"), "twelve@example.com"),
        (Some("pr-13"), "test@example.com"),
        (Some("Not a name"), "test@example.com"),
        (None, "test@example.com"),
    ] {
        let got = gets(&studio, &key, deployment);
        assert_eq!(got, [format!("EMAIL_FROM={address}")], "{deployment:?}");
    }
}

#[test]
fn a_secret_is_sealed_and_never_shown_again() {
    let studio = Studio::set_up();
    save(&studio, Variable::ResendKey, VariablePlace::Live, "re_live").unwrap();
    save(
        &studio,
        Variable::EmailFrom,
        VariablePlace::Live,
        "a@example.com",
    )
    .unwrap();
    let list = list(&studio);
    let shown = |name| {
        let mut items = list.items.iter();
        let item = items.find(|item| item.name == name).unwrap();
        (item.is_secret, &item.values[0])
    };
    let (is_secret, key) = shown(Variable::ResendKey);
    assert!(is_secret && key.works && key.value.is_none());
    assert_eq!(key.changed_by, "Ana Diaz");
    let (is_secret, address) = shown(Variable::EmailFrom);
    assert!(!is_secret);
    assert_eq!(address.value.as_deref(), Some("a@example.com"));
    // Neither the table, nor the news of it, nor the receipt of the request.
    for sql in [
        "SELECT count(*) AS n FROM variables WHERE instr(value_sealed, 're_live') > 0",
        "SELECT count(*) AS n FROM events WHERE instr(event_json, 're_live') > 0",
        "SELECT count(*) AS n FROM command_receipts WHERE instr(answer_json, 're_live') > 0",
    ] {
        assert_eq!(studio.count(sql), 0, "{sql}");
    }
}

#[test]
fn a_value_moved_to_another_place_does_not_open_there() {
    let studio = Studio::set_up();
    save(&studio, Variable::ResendKey, VariablePlace::Live, "re_live").unwrap();
    studio.script("UPDATE variables SET place = 'test'");
    let key = new_key(&studio);
    assert_eq!(gets(&studio, &key, None), [""; 0]);
    assert!(!list(&studio).items[2].values[0].works);
}

#[test]
fn with_another_root_key_a_value_is_there_but_does_not_work() {
    let mut studio = Studio::set_up();
    let place = VariablePlace::Live;
    save(&studio, Variable::EmailFrom, place, "a@example.com").unwrap();
    studio.secrets.root = RootKey::read(&format!("{}A", "B".repeat(42))).unwrap();
    assert_eq!(live(&studio, Variable::EmailFrom), None);
    let value = &list(&studio).items[0].values[0];
    assert!(!value.works && value.value.is_none());
}

#[test]
fn a_value_that_cannot_be_right_is_refused() {
    let studio = Studio::set_up();
    for (name, value, wrong) in [
        (Variable::EmailFrom, " ", FieldCode::Missing),
        (Variable::EmailFrom, "studio", FieldCode::WrongForm),
        (Variable::ResendKey, "sk_live_1", FieldCode::WrongForm),
    ] {
        let refused = save(&studio, name, VariablePlace::Live, value);
        assert_eq!(wrong_field(refused), ("value".to_owned(), wrong), "{value}");
    }
    for (name, wrong) in [("", FieldCode::Missing), ("PR 12", FieldCode::WrongForm)] {
        let refused = save(&studio, Variable::EmailFrom, on(name), "a@example.com");
        assert_eq!(wrong_field(refused), ("place.name".to_owned(), wrong));
    }
}

#[test]
fn without_its_own_value_the_next_one_counts_again() {
    let studio = Studio::set_up();
    let set = |place, value| save(&studio, Variable::EmailFrom, place, value).unwrap();
    set(VariablePlace::Test, "test@example.com");
    set(on("pr-12"), "twelve@example.com");
    let key = new_key(&studio);
    let remove = || {
        let removed = RemoveVariable {
            name: Variable::EmailFrom,
            place: on("pr-12"),
        };
        send(&studio, &owner(1), &removed)
    };
    assert!(remove().is_ok());
    let got = gets(&studio, &key, Some("pr-12"));
    assert_eq!(got, ["EMAIL_FROM=test@example.com"]);
    assert_eq!(code(remove()), Some(ProblemCode::NotFound));
}

#[test]
fn only_the_newest_key_for_tests_opens_anything() {
    let studio = Studio::set_up();
    let first = new_key(&studio);
    let second = new_key(&studio);
    let refused = Some(ProblemCode::NotAllowed);
    assert_eq!(code(asks(&studio, &first, None)), refused);
    assert!(asks(&studio, &second, None).is_ok());
    assert!(list(&studio).test_key_made_at.is_some());
    assert!(send(&studio, &owner(1), &RemoveTestKey {}).is_ok());
    assert_eq!(code(asks(&studio, &second, None)), refused);
    assert_eq!(list(&studio).test_key_made_at, None);
}

#[test]
fn a_test_deployment_is_listed_once_it_asks_until_it_is_forgotten() {
    let studio = Studio::set_up();
    let set = |name| save(&studio, Variable::EmailFrom, on(name), "a@example.com");
    assert!(set("pr-13").is_ok());
    let key = new_key(&studio);
    gets(&studio, &key, Some("pr-12"));
    let names = || {
        let known = list(&studio).deployments.into_iter();
        known
            .map(|one| (one.name, one.seen_at.is_some()))
            .collect::<Vec<_>>()
    };
    let twelve = ("pr-12".to_owned(), true);
    assert_eq!(names(), [twelve.clone(), ("pr-13".to_owned(), false)]);
    let forget = |name: &str| {
        let name = name.to_owned();
        send(&studio, &owner(1), &ForgetDeployment { name })
    };
    assert!(forget("pr-13").is_ok());
    assert_eq!(names(), [twelve]);
    assert_eq!(studio.count("SELECT count(*) AS n FROM variables"), 0);
    assert_eq!(code(forget("pr-13")), Some(ProblemCode::NotFound));
}

#[test]
fn a_full_list_makes_room_but_never_drops_a_value() {
    let studio = Studio::set_up();
    studio.script(
        "WITH RECURSIVE many (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM many WHERE n < 500)
         INSERT INTO test_deployments SELECT 'old-' || n, n FROM many",
    );
    // The one that asked longest ago, but it has a value of its own.
    let set = |name| save(&studio, Variable::EmailFrom, on(name), "a@example.com");
    assert!(set("old-1").is_ok());
    let key = new_key(&studio);
    gets(&studio, &key, Some("new"));
    let count = |sql| studio.count(sql);
    assert_eq!(count("SELECT count(*) AS n FROM test_deployments"), 500);
    let gone = "SELECT count(*) AS n FROM test_deployments WHERE name = 'old-2'";
    assert_eq!(count(gone), 0);
    assert_eq!(count("SELECT count(*) AS n FROM variables"), 1);
}

#[test]
fn a_test_deployment_shows_what_it_got_and_changes_nothing() {
    let mut studio = Studio::set_up();
    studio.secrets.is_test = true;
    let address = Secret::new("test@example.com".to_owned());
    let key = Secret::new("re_test".to_owned());
    let got = [(Variable::EmailFrom, address), (Variable::ResendKey, key)];
    studio.secrets.variables = got.into_iter().collect();
    let list = list(&studio);
    assert!(list.is_test);
    let given = |at: usize| list.items[at].given.clone().unwrap().value;
    assert_eq!(given(0).as_deref(), Some("test@example.com"));
    assert_eq!(given(2), None);
    let refused = Some(ProblemCode::WrongMoment);
    let place = VariablePlace::Live;
    let saved = save(&studio, Variable::EmailFrom, place, "a@example.com");
    assert_eq!(code(saved), refused);
    assert_eq!(code(send(&studio, &owner(1), &MakeTestKey {})), refused);
}

#[test]
fn a_name_of_a_newer_release_is_left_alone() {
    let studio = Studio::set_up();
    studio.script(
        "INSERT INTO variables VALUES
           ('FROM_THE_FUTURE', 'live', 'odd', 'per_00000000010000000000000000', 0)",
    );
    assert_eq!(live(&studio, Variable::EmailFrom), None);
    assert_eq!(list(&studio).items.len(), Variable::ALL.len());
}
