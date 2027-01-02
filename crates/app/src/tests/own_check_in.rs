//! Clients check themselves in, with their phone at the desk.

use openmind_contract::bookings::{
    ArrivalStep, BookForClient, BookSession, BookingMade, BookingRules, CheckIn, CheckMyselfIn,
    GetBookingRules, GetMyArrival, GetRoster, MarkNoShow, MyArrival, Payment, Roster, RosterLine,
    SetBookingRules, UndoCheckIn,
};
use openmind_contract::people::SetGuardian;
use openmind_core::appointment::DepositKept;
use openmind_core::booking::policy::{BookingPolicy, OwnCheckIn};
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::id::{Booking, Session, Studio as StudioKind};

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::deposits::booked_for;
use super::forms::Asking;
use super::homes::at_home;
use super::office::{ANA, CY};
use super::private::NINE;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

/// The class begins at 23:00 in this zone.
const IN_TIME: &str = "2027-01-05T22:30:00Z";

fn turned_on() -> BookingPolicy {
    BookingPolicy {
        own_check_in: OwnCheckIn::On,
        ..BookingPolicy::default()
    }
}

fn letting_in() -> Desk {
    let desk = Desk::open();
    assert!(desk.rules(turned_on()).is_ok());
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
        self.arrival_in(1, person)
    }

    fn arrival_in(&self, studio: u8, person: u8) -> MyArrival {
        let asked = format!("studio_id={}", id::<StudioKind>(studio));
        let office = &self.classes.office;
        read(office.ask::<GetMyArrival>(person, pairs(&asked)))
    }

    fn rules_of(&self, studio: u8) -> BookingRules {
        let asked = format!("studio_id={}", id::<StudioKind>(studio));
        let office = &self.classes.office;
        read(office.ask::<GetBookingRules>(ANA, pairs(&asked)))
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

#[test]
fn a_rule_left_out_stays_as_it_is_and_an_answer_names_it() {
    let desk = letting_in();
    let mut value = serde_json::to_value(SetBookingRules::example()).unwrap();
    value["version"] = desk.rules_of(1).version.into();
    value["rules"]["cancel_minutes"] = 30.into();
    let rules = value["rules"].as_object_mut().unwrap();
    assert!(rules.remove("own_check_in").is_some());
    let command = serde_json::from_value::<SetBookingRules>(value).unwrap();
    assert!(desk.act(ANA, &command).is_ok());
    let got = desk.rules_of(1);
    assert_eq!(got.rules.own_check_in, Some(OwnCheckIn::On));
    assert_eq!(got.rules.cancel_minutes.get(), 30);
    assert!(desk.arrival(EVE).is_on);
    let mut value = serde_json::to_value(SetBookingRules::example()).unwrap();
    value["version"] = desk.rules_of(1).version.into();
    value["rules"]["own_check_in"] = "off".into();
    let command = serde_json::from_value::<SetBookingRules>(value).unwrap();
    assert!(desk.act(ANA, &command).is_ok());
    assert_eq!(desk.rules_of(1).rules.own_check_in, Some(OwnCheckIn::Off));
    assert!(!desk.arrival(EVE).is_on);
}

#[test]
fn a_visit_at_the_clients_home_has_nothing_to_check_in_to() {
    let mut private = at_home();
    assert!(private.desk.rules(turned_on()).is_ok());
    let home = private.home_of(EVE);
    assert!(private.visits(EVE, NINE, &home).is_ok());
    let booking_id = private.desk.bookings(EVE).coming[0].booking_id.clone();
    private.desk.at(NINE);
    assert_eq!(private.desk.steps(EVE), []);
    assert_eq!(
        private.desk.taps(EVE, &booking_id),
        Some(ProblemCode::NotOpen)
    );
}

#[test]
fn a_studio_that_is_not_live_has_nothing_to_check_in_to() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let booking_id = desk.has_booked(EVE, &class);
    desk.at(IN_TIME);
    desk.classes
        .office
        .studio
        .script("UPDATE merchants SET state = 'paused'");
    assert_eq!(desk.arrival(EVE).items, []);
    assert_eq!(desk.taps(EVE, &booking_id), Some(ProblemCode::NotOpen));
}

#[test]
fn a_booking_in_another_studio_does_not_show() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let booking_id = desk.has_booked(EVE, &class);
    desk.at(IN_TIME);
    desk.classes.office.studio.script(
        "INSERT INTO studios VALUES ('stu_00000000020000000000000000', 'both',
           'mer_00000000010000000000000000', 'y', 'Y', 'America/New_York', 'en', '{}', 'open', 0, 1);",
    );
    let on = SetBookingRules {
        studio_id: id(2),
        rules: turned_on().into(),
        version: desk.rules_of(2).version,
    };
    assert!(desk.act(ANA, &on).is_ok());
    let other = desk.arrival_in(2, EVE);
    assert!(other.is_on);
    assert_eq!(other.items, []);
    assert_eq!(desk.steps(EVE), [("Eve".to_owned(), ArrivalStep::Open)]);
    assert_eq!(desk.arrival(EVE).items[0].booking_id, booking_id);
}

#[test]
fn a_class_shortly_after_midnight_shows_before_midnight() {
    let mut desk = letting_in();
    let class = desk.classes.planned("2027-01-06", "00:10");
    let booking_id = desk.has_booked(EVE, &class);
    desk.at("2027-01-06T04:30:00Z");
    assert_eq!(desk.steps(EVE), []);
    assert_eq!(desk.taps(EVE, &booking_id), Some(ProblemCode::NotOpen));
    desk.at("2027-01-06T04:45:00Z");
    assert_eq!(desk.steps(EVE), [("Eve".to_owned(), ArrivalStep::Open)]);
    assert_eq!(desk.taps(EVE, &booking_id), None);
}

#[test]
fn a_missing_form_is_said_and_keeps_nobody_out() {
    let mut asking = Asking::open();
    assert!(asking.desk.rules(turned_on()).is_ok());
    assert!(asking.desk.book(EVE, &asking.class).is_ok());
    let booking_id = asking.desk.bookings(EVE).coming[0].booking_id.clone();
    asking.desk.at("2027-01-08T22:30:00Z");
    let items = asking.desk.arrival(EVE).items;
    assert_eq!(items.len(), 1);
    assert!(items[0].form_missing);
    assert_eq!(asking.desk.taps(EVE, &booking_id), None);
}

#[test]
fn a_tap_after_staff_checked_them_in_is_not_their_own() {
    let mut desk = letting_in();
    let class = desk.class("2027-01-05", 5);
    let [eve, flo] = [EVE, FLO].map(|person| desk.has_booked(person, &class));
    desk.at(IN_TIME);
    for booking_id in [&eve, &flo] {
        let check_in = CheckIn {
            studio_id: id(1),
            booking_id: booking_id.clone(),
        };
        assert!(desk.act(CY, &check_in).is_ok());
    }
    assert_eq!(desk.taps(EVE, &eve), None);
    desk.at("2027-01-05T22:31:00Z");
    assert_eq!(desk.taps(FLO, &flo), None);
    for line in desk.who_comes(&class) {
        assert!(!line.by_themselves, "{}", line.given_name);
    }
}

#[test]
fn a_deposit_leaves_the_rest_to_pay_before_and_after_they_check_themselves_in() {
    let mut room = booked_for(3_000, DepositKept::LateOrNoShow);
    assert!(room.private.desk.rules(turned_on()).is_ok());
    room.pays();
    room.at("2027-01-08T13:45:00Z");
    assert!(room.private.desk.arrival(FLO).items[0].to_pay);
    assert_eq!(room.private.desk.taps(FLO, &room.booking), None);
    assert!(room.private.desk.arrival(FLO).items[0].to_pay);
    assert_eq!(room.owes(), [6_000]);
    assert_eq!(room.payment(FLO), Payment::Bill);
}

#[test]
fn a_deposit_that_pays_the_whole_price_leaves_nothing_to_pay() {
    let mut room = booked_for(9_000, DepositKept::LateOrNoShow);
    assert!(room.private.desk.rules(turned_on()).is_ok());
    room.pays();
    room.at("2027-01-08T13:45:00Z");
    assert!(!room.private.desk.arrival(FLO).items[0].to_pay);
    assert_eq!(room.private.desk.taps(FLO, &room.booking), None);
    assert!(!room.private.desk.arrival(FLO).items[0].to_pay);
    room.comes_to(super::bills::NEXT_DAY);
    assert_eq!(room.owes(), Vec::<i64>::new());
}
