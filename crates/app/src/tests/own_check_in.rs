//! Clients check themselves in, with their phone at the desk.

use openmind_contract::bookings::{
    ArrivalStep, BookForClient, BookSession, BookingMade, CheckIn, CheckMyselfIn, GetMyArrival,
    GetRoster, MarkNoShow, MyArrival, Roster, RosterLine, UndoCheckIn,
};
use openmind_contract::people::SetGuardian;
use openmind_core::booking::policy::{BookingPolicy, OwnCheckIn};
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::id::{Booking, Session, Studio as StudioKind};

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::office::{ANA, CY};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

/// The class begins at 23:00 in this zone.
const IN_TIME: &str = "2027-01-05T22:30:00Z";

fn letting_in() -> Desk {
    let desk = Desk::open();
    let rules = BookingPolicy {
        own_check_in: OwnCheckIn::On,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(rules).is_ok());
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 5);
    }
    desk
}

impl Desk {
    fn has_booked(&self, person: u8, session: &Id<Session>) -> Id<Booking> {
        let made: BookingMade = read(self.book(person, session));
        made.booking_id
    }

    fn taps(&self, person: u8, booking_id: &Id<Booking>) -> Option<ProblemCode> {
        let booking_id = booking_id.clone();
        code(self.act(person, &CheckMyselfIn { booking_id }))
    }

    fn arrival(&self, person: u8) -> MyArrival {
        let asked = format!("studio_id={}", id::<StudioKind>(1));
        let office = &self.classes.office;
        read(office.ask::<GetMyArrival>(person, pairs(&asked)))
    }

    fn steps(&self, person: u8) -> Vec<(String, ArrivalStep)> {
        let items = self.arrival(person).items.into_iter();
        items.map(|one| (one.given_name, one.step)).collect()
    }

    fn who_comes(&self, session: &Id<Session>) -> Vec<RosterLine> {
        let asked = format!("studio_id={}&session_id={session}", id::<StudioKind>(1));
        let office = &self.classes.office;
        let roster: Roster = read(office.ask::<GetRoster>(CY, pairs(&asked)));
        roster.items
    }
}

fn eve(step: ArrivalStep) -> Vec<(String, ArrivalStep)> {
    vec![("Eve".to_owned(), step)]
}

#[test]
fn a_client_checks_in_shortly_before_the_class_and_the_desk_sees_who_did_it() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let booking_id = desk.has_booked(EVE, &class);
    desk.has_booked(FLO, &desk.class("2027-01-06", 5));
    assert_eq!(desk.steps(FLO), [], "not on another day");
    desk.at("2027-01-05T22:29:59Z");
    assert_eq!(desk.steps(EVE), eve(ArrivalStep::Early));
    assert_eq!(desk.taps(EVE, &booking_id), Some(ProblemCode::NotOpen));
    desk.at(IN_TIME);
    assert_eq!(desk.steps(EVE), eve(ArrivalStep::Open));
    assert_eq!(desk.taps(EVE, &booking_id), None);
    assert_eq!(desk.taps(EVE, &booking_id), None, "twice is once");
    assert_eq!(desk.steps(EVE), eve(ArrivalStep::Here));
    let line = desk.who_comes(&class).remove(0);
    assert_eq!(line.state, BookingState::Attended);
    assert!(line.by_themselves);
}

#[test]
fn a_check_in_by_staff_is_not_taken_for_their_own() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let booking_id = desk.has_booked(EVE, &class);
    desk.at(IN_TIME);
    assert_eq!(desk.taps(EVE, &booking_id), None);
    desk.at("2027-01-05T22:31:00Z");
    let undo = UndoCheckIn {
        studio_id: id(1),
        booking_id: booking_id.clone(),
    };
    assert!(desk.act(CY, &undo).is_ok());
    assert!(!desk.who_comes(&class)[0].by_themselves);
    let check_in = CheckIn {
        studio_id: id(1),
        booking_id: booking_id.clone(),
    };
    assert!(desk.act(CY, &check_in).is_ok());
    assert!(!desk.who_comes(&class)[0].by_themselves);
    desk.at("2027-01-05T22:32:00Z");
    assert!(desk.act(CY, &undo).is_ok());
    assert_eq!(desk.taps(EVE, &booking_id), None, "they can come back");
    assert!(desk.who_comes(&class)[0].by_themselves);
}

#[test]
fn it_ends_a_quarter_of_an_hour_after_the_start() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let [one, other] = [EVE, FLO].map(|person| desk.has_booked(person, &class));
    desk.at("2027-01-05T23:14:59Z");
    assert_eq!(desk.taps(EVE, &one), None);
    desk.at("2027-01-05T23:15:00Z");
    assert_eq!(desk.taps(FLO, &other), Some(ProblemCode::NotOpen));
    assert_eq!(desk.steps(FLO), [("Flo".to_owned(), ArrivalStep::Late)]);
}

#[test]
fn nobody_checks_in_where_the_studio_does_not_allow_it() {
    let mut desk = letting_in();
    assert!(desk.rules(BookingPolicy::default()).is_ok());
    let class = desk.class("2027-01-05", 5);
    let booking_id = desk.has_booked(EVE, &class);
    desk.at(IN_TIME);
    assert!(!desk.arrival(EVE).is_on);
    assert_eq!(desk.steps(EVE), []);
    assert_eq!(desk.taps(EVE, &booking_id), Some(ProblemCode::NotOpen));
}

#[test]
fn a_parent_checks_in_their_child_and_nobody_elses() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let [child, stranger] = [GUS, FLO].map(|person| desk.has_booked(person, &class));
    let looks_after = |can_book| SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book,
        can_pay: false,
    };
    desk.at(IN_TIME);
    assert!(desk.act(ANA, &looks_after(false)).is_ok());
    assert_eq!(desk.steps(EVE), []);
    assert_eq!(desk.taps(EVE, &child), Some(ProblemCode::NotFound));
    assert!(desk.act(ANA, &looks_after(true)).is_ok());
    assert_eq!(desk.steps(EVE), [("Gus".to_owned(), ArrivalStep::Open)]);
    assert_eq!(desk.taps(EVE, &child), None);
    assert_eq!(desk.taps(EVE, &stranger), Some(ProblemCode::NotFound));
}

#[test]
fn whoever_has_no_place_or_takes_part_online_has_nothing_to_check_in_to() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 1);
    let missed = desk.has_booked(EVE, &class);
    let waits = desk.wait(FLO, &class).booking_id;
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE services SET delivery = 'hybrid'");
    let mut plan = desk.classes.plan("18:00");
    plan.online_capacity = 3.into();
    plan.room_id = None;
    plan.instructor_id = None;
    let made: openmind_contract::schedule::SessionCreated =
        read(desk.act(ANA, &desk.classes.on("2027-01-05", plan)));
    let online = BookSession {
        attendance: Some(Attendance::Online),
        ..booking(&made.session_id)
    };
    let online: BookingMade = read(desk.act(GUS, &online));
    desk.at("2027-01-05T23:05:00Z");
    let missing = MarkNoShow {
        studio_id: id(1),
        booking_id: missed.clone(),
    };
    assert!(desk.act(CY, &missing).is_ok());
    for (person, booking_id) in [(EVE, missed), (FLO, waits), (GUS, online.booking_id)] {
        assert_eq!(desk.steps(person), []);
        assert_eq!(desk.taps(person, &booking_id), Some(ProblemCode::NotOpen));
    }
}

#[test]
fn what_is_still_to_pay_is_said_and_keeps_nobody_out() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let at_desk = BookForClient {
        session_id: class,
        person_id: id(EVE),
        pays_at_desk: true,
        ..BookForClient::example()
    };
    let made: BookingMade = read(desk.act(CY, &at_desk));
    desk.at(IN_TIME);
    assert!(desk.arrival(EVE).items[0].to_pay);
    assert_eq!(desk.taps(EVE, &made.booking_id), None);
}
