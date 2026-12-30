//! All of a studio's public side in one answer, for the build of a website.

use openmind_contract::snapshot::{GetSnapshot, Snapshot};
use openmind_core::id::Studio as StudioKind;
use serde_json::{Value, json};

use super::booking::Desk;
use super::courses::Course;
use super::office::{ANA, wrong};
use super::schedule::{cancel, pairs};
use super::second_factor::read;
use super::*;

fn snapshot(desk: &Desk, language: &str) -> Snapshot {
    let office = &desk.classes.office;
    read(office.ask::<GetSnapshot>(ANA, pairs(&format!("language={language}"))))
}

/// The parts that a test is about.
fn told(snapshot: &Snapshot, id: &str, parts: &[&str]) -> Value {
    let told = &snapshot.schema_org[id];
    parts.iter().map(|part| told[*part].clone()).collect()
}

#[test]
fn it_has_the_coming_60_days_ready_for_search_engines() {
    let desk = Desk::open();
    let script = r#"UPDATE services SET copy_json = '{"en":{"name":"Flow","summary":"Slow."},
         "es":{"name":"Fluir"}}'"#;
    desk.classes.office.studio.script(script);
    let class = desk.class("2027-01-06", 10);
    let last = desk.class("2027-03-05", 10);
    desk.class("2027-03-06", 10);
    assert!(desk.act(ANA, &cancel(last.clone())).is_ok());

    let read = snapshot(&desk, "es");
    let mut schedules = read.schedules.iter();
    let studio = schedules.find(|one| one.studio_id == id(1)).unwrap();
    let days = [studio.from.to_string(), studio.to.to_string()];
    assert_eq!(days, ["2027-01-05", "2027-03-05"]);
    let found: Vec<_> = studio.sessions.iter().map(|one| &one.session_id).collect();
    assert_eq!(found, [&class, &last]);

    let parts = ["@type", "name", "startDate", "endDate"];
    let (from, to) = ("2027-01-06T18:00:00-05:00", "2027-01-06T19:00:00-05:00");
    let class = class.as_str();
    assert_eq!(
        told(&read, class, &parts),
        json!(["Event", "Fluir", from, to])
    );
    let status = &read.schema_org[last.as_str()]["eventStatus"];
    assert_eq!(status, "https://schema.org/EventCancelled");
}

#[test]
fn a_class_is_where_its_studio_is() {
    let desk = Desk::open();
    let class = desk.class("2027-01-06", 10);
    let read = snapshot(&desk, "en");
    let business = &read.schema_org[id::<StudioKind>(1).as_str()];
    assert_eq!(business["@type"], "LocalBusiness");
    assert_eq!(business["address"]["@type"], "PostalAddress");
    let location = &read.schema_org[class.as_str()]["location"];
    assert_eq!(location["address"], business["address"]);
}

#[test]
fn what_was_not_translated_is_told_in_the_own_language() {
    let desk = Desk::open();
    let class = desk.class("2027-01-06", 10);
    let read = snapshot(&desk, "fr");
    let own = snapshot(&desk, "en");
    assert_eq!(read.schema_org, own.schema_org);
    assert!(read.schema_org[class.as_str()]["name"].is_string());
    let office = &desk.classes.office;
    let odd = office.ask::<GetSnapshot>(ANA, pairs("language=Spanish"));
    assert_eq!(wrong(odd)[0].0, "language");
}

#[test]
fn a_course_is_told_of_as_one() {
    let course = Course::open();
    let read = snapshot(&course.desk, "en");
    let run = read.schedules[0].courses[0].course_run_id.as_str();
    let told = told(&read, run, &["@type", "name"]);
    assert_eq!(told, json!(["Course", "Beginners"]));
    let instance = &read.schema_org[run]["hasCourseInstance"];
    assert!(instance["startDate"].as_str() < instance["endDate"].as_str());
}
