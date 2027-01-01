//! What may go wrong between the live database and the copy for reports. Each time the report is right,
//! and the copy comes back by itself.

use jiff::SignedDuration;
use openmind_contract::erasing::{ErasePerson, Erasures, ListErasures};

use super::super::apart::{Asking, Beside};
use super::*;

const TEND: &str = "UPDATE jobs SET next_at = 0 WHERE job = 'tend_reports';";

/// Eve came once, and the copy knows.
fn desk() -> Desk {
    let mut desk = Desk::open();
    let class = desk.class("2027-01-05", 4);
    let eve = desk.has(EVE, &class);
    desk.at("2027-01-05T23:10:00Z");
    desk.came(eve);
    desk.at("2027-01-06T01:00:00Z");
    asking(&desk).tend().unwrap();
    assert_eq!(beside(&desk).begun.get(), 1);
    desk
}

fn beside(desk: &Desk) -> &Beside {
    &desk.office().studio.beside
}

fn asking(desk: &Desk) -> Asking<'_> {
    let office = desk.office();
    Asking::at(&office.studio, office.now)
}

fn who(desk: &Desk, by: u8) -> Outcome {
    let asked = format!("number=visits&{}", asked("2027-01-01", "2027-01-06"));
    let office = desk.office();
    office.ask_beside::<ListReportPeople>(by, pairs(&asked), &asking(desk))
}

/// The names, and whether the copy gave them.
fn names(desk: &Desk) -> (Vec<String>, bool) {
    let asked = beside(desk).asked.get();
    let people: ReportPeople = read(who(desk, ANA));
    assert_eq!(people.counted_until, desk.office().now);
    let names = people.items.into_iter().map(|one| one.given_name);
    (names.collect(), beside(desk).asked.get() > asked)
}

fn names_eve(from_copy: bool) -> (Vec<String>, bool) {
    (vec!["Eve".to_owned()], from_copy)
}

fn faults(desk: &Desk) -> i64 {
    let studio = &desk.office().studio;
    studio.count("SELECT faults_in_a_row AS n FROM jobs WHERE job = 'tend_reports'")
}

/// As the timed work does it, now.
fn tend(desk: &Desk) -> SignedDuration {
    desk.office().studio.script(TEND);
    let next = asking(desk).tend().unwrap();
    next.duration_since(desk.office().now)
}

#[test]
fn a_change_is_in_the_report_right_after_it() {
    let desk = desk();
    assert_eq!(names(&desk), names_eve(true));
    let studio = &desk.office().studio;
    studio.script("UPDATE people SET given_name = 'Eva' WHERE given_name = 'Eve';");
    assert_eq!(names(&desk), (vec!["Eva".to_owned()], true));
}

#[test]
fn it_is_looked_after_often_only_while_something_changes() {
    let desk = desk();
    assert_eq!(tend(&desk), SignedDuration::from_hours(1));
    let studio = &desk.office().studio;
    studio.script("UPDATE people SET given_name = 'Eva' WHERE given_name = 'Eve';");
    assert_eq!(tend(&desk), SignedDuration::from_mins(5));
    assert_eq!(tend(&desk), SignedDuration::from_hours(1));
}

#[test]
fn without_the_copy_the_report_is_read_from_the_live_database() {
    let desk = desk();
    let change = "UPDATE people SET updated_at = updated_at + 1;";
    // The first call tells it what changed, and the second asks.
    for calls in 0..2 {
        desk.office().studio.script(change);
        beside(&desk).reachable.set(calls);
        assert_eq!(names(&desk), names_eve(false), "after {calls} calls");
        beside(&desk).reachable.set(u32::MAX);
        assert_eq!(names(&desk), names_eve(true));
    }
    beside(&desk).reachable.set(0);
    desk.office().studio.script(change);
    tend(&desk);
    assert_eq!(faults(&desk), 1);
    beside(&desk).reachable.set(u32::MAX);
    tend(&desk);
    assert_eq!((faults(&desk), beside(&desk).begun.get()), (0, 1));
}

#[test]
fn only_someone_with_the_right_gets_an_answer_of_the_copy() {
    let desk = desk();
    assert!(desk.office().give(ANA, BO, Role::Manager, Some(1)).is_ok());
    assert!(who(&desk, BO).is_ok());
    assert_eq!(code(who(&desk, CY)), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_live_database_that_went_back_in_time_gets_a_new_copy() {
    let mut desk = desk();
    let studio = &desk.office().studio;
    let before = studio.store.0.copy().unwrap();
    studio.script("UPDATE people SET given_name = 'Eva' WHERE given_name = 'Eve';");
    assert_eq!(names(&desk), (vec!["Eva".to_owned()], true));
    desk.classes.office.studio.store.0 = before;
    // The same number of changes again, and another one.
    desk.office()
        .studio
        .script("UPDATE people SET given_name = 'Evi' WHERE given_name = 'Eve';");
    assert_eq!(names(&desk), (vec!["Evi".to_owned()], false));
    tend(&desk);
    assert_eq!(beside(&desk).begun.get(), 2);
    assert_eq!(names(&desk), (vec!["Evi".to_owned()], true));
}

#[test]
fn a_copy_that_went_back_in_time_is_filled_anew() {
    let desk = desk();
    let studio = &desk.office().studio;
    let before = beside(&desk).keep();
    studio.script("UPDATE people SET given_name = 'Eva' WHERE given_name = 'Eve';");
    assert_eq!(names(&desk), (vec!["Eva".to_owned()], true));
    beside(&desk).go_back(before);
    assert_eq!(names(&desk), (vec!["Eva".to_owned()], false));
    tend(&desk);
    assert_eq!(beside(&desk).begun.get(), 2);
    assert_eq!(names(&desk), (vec!["Eva".to_owned()], true));
}

#[test]
fn a_copy_that_differs_is_found_within_a_day_and_filled_anew() {
    let mut desk = desk();
    tend(&desk);
    beside(&desk).damage("UPDATE people SET given_name = 'Eva' WHERE given_name = 'Eve';");
    assert_eq!(
        names(&desk),
        (vec!["Eva".to_owned()], true),
        "nobody looked"
    );
    desk.at("2027-01-07T01:00:01Z");
    tend(&desk);
    assert_eq!(faults(&desk), 1, "someone is told");
    assert_eq!(names(&desk), names_eve(false));
    tend(&desk);
    assert_eq!((faults(&desk), beside(&desk).begun.get()), (0, 2));
    assert_eq!(names(&desk), names_eve(true));
    // All tables are compared, and then it is over until the next night.
    desk.at("2027-01-08T01:00:02Z");
    assert_eq!(tend(&desk), SignedDuration::from_hours(1));
    assert_eq!(faults(&desk), 0);
}

#[test]
fn while_it_counts_for_someone_it_takes_nothing_new() {
    let desk = desk();
    desk.office()
        .studio
        .script("UPDATE people SET given_name = 'Eva' WHERE given_name = 'Eve';");
    beside(&desk).is_busy.set(true);
    assert_eq!(tend(&desk), SignedDuration::from_secs(30));
    let people: ReportPeople = read(who(&desk, ANA));
    assert_eq!(people.items[0].given_name, "Eve", "as it was a moment ago");
    assert!(people.counted_until <= desk.office().now);
    beside(&desk).is_busy.set(false);
    assert_eq!(names(&desk), (vec!["Eva".to_owned()], true));
}

#[test]
fn whoever_is_erased_is_gone_from_it_before_the_list_says_so() {
    let mut desk = desk();
    desk.office().studio.is_spoiled.set(true);
    desk.office()
        .studio
        .script("UPDATE bookings SET state = 'attended';");
    desk.at("2027-02-08T01:00:00Z");
    let open = |desk: &Desk| {
        let list: Erasures = read(desk.office().look::<ListErasures>(ANA));
        list.items[0].open_at.contains(&"reports".to_owned())
    };
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Hill".into(),
    };
    assert!(beside(&desk).knows("Eve"));
    assert_eq!(code(desk.act(ANA, &erase)), None);
    assert!(open(&desk));
    beside(&desk).reachable.set(0);
    desk.at("2027-02-08T01:00:01Z");
    tend(&desk);
    assert!(open(&desk), "nobody knows");
    beside(&desk).reachable.set(u32::MAX);
    tend(&desk);
    assert!(!open(&desk));
    assert!(!beside(&desk).knows("Eve"));
    assert_eq!(old_lines(&desk), 0, "nor in the list of changes");
}

/// Lines that name her and are kept for the copy. The tests have another reader, who never reads.
fn old_lines(desk: &Desk) -> i64 {
    let studio = &desk.office().studio;
    studio.count(
        "SELECT count(*) AS n FROM _ledger JOIN _ledger_readers ON n > read_until
         WHERE reader = 'reports' AND instr(body, 'Eve') > 0",
    )
}

#[test]
fn nothing_is_kept_for_long_for_a_copy_that_is_away() {
    let desk = desk();
    let studio = &desk.office().studio;
    studio.script("UPDATE people SET family_name = 'Fox' WHERE given_name = 'Eve';");
    beside(&desk).reachable.set(0);
    for _ in 0..5 {
        tend(&desk);
    }
    assert!(old_lines(&desk) > 0);
    assert!(tend(&desk) <= SignedDuration::from_hours(1));
    assert_eq!(old_lines(&desk), 0);
    beside(&desk).reachable.set(u32::MAX);
    tend(&desk);
    assert_eq!((faults(&desk), beside(&desk).begun.get()), (0, 2));
    assert_eq!(names(&desk), names_eve(true));
}
