//! Whoever got their money back for a course has no place in it after a restore.

use openmind_contract::bookings::{CheckMyselfIn, GetRoster, Roster};
use openmind_core::booking::policy::{BookingPolicy, OwnCheckIn};

use super::*;

#[test]
fn a_place_that_was_paid_back_is_given_up() {
    let course = Course::open();
    let order = course.joins(BO);
    let studio = &course.desk.classes.office.studio;
    let now = course.desk.classes.office.now;
    let copy = studio.copy(now);
    assert!(course.leaves(BO).is_ok());
    assert!(course.desk.act(ANA, &all_back(&order)).is_ok());
    studio.put_back(&copy, now);
    course.desk.classes.office.books_agree();
    assert_eq!((course.has(BO), course.told().joined), (0, 0));
    assert_eq!(course.desk.passes(BO).len(), 0);
}

/// The copy does not know that they checked in by themselves, and the mark comes over with the
/// refunded place.
#[test]
fn a_place_that_was_paid_back_keeps_who_checked_in_by_themselves() {
    let mut course = Course::open();
    let rules = BookingPolicy {
        own_check_in: OwnCheckIn::On,
        ..BookingPolicy::default()
    };
    assert!(course.desk.rules(rules).is_ok());
    let order = course.joins(BO);
    let office = &course.desk.classes.office;
    let copy = office.studio.copy(office.now);
    let visit = course.desk.bookings(BO).coming[0].clone();
    course.desk.at("2027-01-12T22:45:00Z");
    let tap = CheckMyselfIn {
        booking_id: visit.booking_id.clone(),
    };
    assert!(course.desk.act(BO, &tap).is_ok());
    course.desk.at("2027-01-13T14:00:00Z");
    assert!(course.leaves(BO).is_ok());
    assert!(course.desk.act(ANA, &all_back(&order)).is_ok());
    let office = &course.desk.classes.office;
    office.studio.put_back(&copy, office.now);
    office.books_agree();
    let asked = format!(
        "studio_id={}&session_id={}",
        id::<openmind_core::id::Studio>(1),
        visit.session_id
    );
    let office = &course.desk.classes.office;
    let roster: Roster = read(office.ask::<GetRoster>(ANA, pairs(&asked)));
    let line = roster
        .items
        .into_iter()
        .find(|line| line.person_id == id(BO));
    let line = line.unwrap();
    assert_eq!(line.state, BookingState::Attended);
    assert!(line.by_themselves);
    assert_eq!(
        course
            .desk
            .classes
            .office
            .studio
            .count("SELECT count(*) AS n FROM own_check_ins"),
        1
    );
}

/// Without the money going back, a restore brings back the places that somebody gave up by mistake.
#[test]
fn a_place_that_was_only_given_up_comes_back() {
    let course = Course::open();
    course.joins(BO);
    let studio = &course.desk.classes.office.studio;
    let now = course.desk.classes.office.now;
    let copy = studio.copy(now);
    assert!(course.leaves(BO).is_ok());
    studio.put_back(&copy, now);
    course.desk.classes.office.books_agree();
    assert_eq!((course.has(BO), course.told().joined), (4, 1));
}
