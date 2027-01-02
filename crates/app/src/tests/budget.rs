//! How many statements the commonest actions send. With a database elsewhere each one is a way there
//! and back (`docs/design/29-data-store.md`), so a new feature may not add one without a word.

use openmind_contract::bookings::{
    BookForClient, BookingMade, CancelBooking, ChangeClass, CheckIn, FindAtDesk, GetBookingOptions,
    GetRoster, ListClassesToChangeTo, ListMyBookings,
};
use openmind_contract::people::ListPeople;
use openmind_contract::sales::PaySale;
use openmind_contract::schedule::{GetSchedule, SessionCreated};
use openmind_core::id::{Session, Studio as StudioKind};

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::office::{ANA, CY, Office};
use super::sales;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

/// Two of each that writes are for the ledger: it looks whether someone wrote by hand, and ends the
/// change.
///
/// For an owner or an admin, one is for where the instance is: the links in emails need it.
///
/// Fewer is always welcome: then the number here goes down with it. One more needs a good reason.
const BUDGET: [(&str, usize); 14] = [
    ("get_schedule", 6),
    ("get_booking_options", 20),
    ("book_session", 44),
    // Two are for whether the studio is live, so that it offers no change while it is paused.
    ("list_my_bookings", 10),
    ("cancel_booking", 38),
    // It cancels and looks at the other classes as after that, and keeps nothing of it.
    ("list_classes_to_change_to", 53),
    // A cancel and a booking.
    ("change_class", 86),
    ("book_for_client", 40),
    ("get_roster", 9),
    ("check_in", 17),
    // For one person who is found. Each more has the last five or so again, for at most six.
    ("find_at_desk", 16),
    ("list_people", 1),
    ("list_people", 4),
    ("pay_sale", 47),
];

/// What an action sent, with its name.
type Counted = (&'static str, usize);

impl Office {
    fn counts_act<C: Command>(&self, person: u8, command: &C) -> (Counted, String) {
        self.counting(C::FACTS.name, person, || self.act(person, command))
    }

    fn counts_ask<Q: Query>(&self, person: u8, asked: &str) -> Counted {
        let ask = || self.ask::<Q>(person, pairs(asked));
        self.counting(Q::FACTS.name, person, ask).0
    }

    fn counting(
        &self,
        name: &'static str,
        person: u8,
        act: impl FnOnce() -> Outcome,
    ) -> (Counted, String) {
        let database = &self.studio.store.0;
        let start = database.sent();
        // Who asks is found before the action begins, and is not a part of it.
        self.person(person);
        let found = database.sent();
        let answer = body(act()).unwrap();
        let both = database.sent().checked_sub(found).unwrap();
        let sent = both.checked_sub(found.checked_sub(start).unwrap()).unwrap();
        ((name, sent), answer)
    }
}

/// A day with several classes and people, so that a statement for each of them would show.
fn busy() -> (Desk, Id<Session>) {
    let desk = Desk::open();
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 10);
    }
    let [class, other, third] =
        ["2027-01-05", "2027-01-06", "2027-01-07"].map(|day| desk.class(day, 5));
    for (person, session) in [(FLO, &class), (EVE, &other), (EVE, &third)] {
        assert!(desk.book(person, session).is_ok());
    }
    (desk, class)
}

fn at_the_desk(desk: &mut Desk, class: &Id<Session>) -> Vec<Counted> {
    let studio = id::<StudioKind>(1);
    let for_gus = BookForClient {
        session_id: class.clone(),
        person_id: id(GUS),
        ..BookForClient::example()
    };
    let (books, made) = desk.classes.office.counts_act(CY, &for_gus);
    let made: BookingMade = serde_json::from_str(&made).unwrap();
    desk.at("2027-01-05T22:50:00Z");
    let office = &desk.classes.office;
    let roster =
        office.counts_ask::<GetRoster>(CY, &format!("studio_id={studio}&session_id={class}"));
    let check_in = CheckIn {
        studio_id: studio.clone(),
        booking_id: made.booking_id,
    };
    let (checks, _) = office.counts_act(CY, &check_in);
    let people = office.counts_ask::<ListPeople>(ANA, "");
    let glanced = office.counts_ask::<ListPeople>(ANA, "at_a_glance=true");
    let finds = office.counts_ask::<FindAtDesk>(CY, &format!("studio_id={studio}&search=gus"));
    vec![books, roster, checks, finds, people, glanced]
}

fn by_a_client(desk: &Desk, class: &Id<Session>) -> Vec<Counted> {
    let office = &desk.classes.office;
    let week = format!(
        "studio_id={}&from=2027-01-04&to=2027-01-10",
        id::<StudioKind>(1)
    );
    let schedule = office.counts_ask::<GetSchedule>(EVE, &week);
    let options = office.counts_ask::<GetBookingOptions>(EVE, &format!("session_id={class}"));
    let (books, made) = office.counts_act(EVE, &booking(class));
    let made: BookingMade = serde_json::from_str(&made).unwrap();
    let mine = office.counts_ask::<ListMyBookings>(EVE, "");
    let booking_id = made.booking_id;
    let (cancels, _) = office.counts_act(EVE, &CancelBooking { booking_id });
    // The first of the list is the one that was just cancelled, too late.
    let booking_id = desk.bookings(EVE).coming.remove(1).booking_id;
    let week = format!("booking_id={booking_id}&from=2027-01-04&to=2027-01-10");
    let lists = office.counts_ask::<ListClassesToChangeTo>(EVE, &week);
    let change = ChangeClass {
        booking_id,
        session_id: desk.class("2027-01-08", 5),
        ..ChangeClass::example()
    };
    let (changes, _) = office.counts_act(EVE, &change);
    vec![schedule, options, books, mine, cancels, lists, changes]
}

#[test]
fn the_commonest_actions_keep_to_their_number_of_statements() {
    let (mut desk, class) = busy();
    let mut counted = by_a_client(&desk, &class);
    counted.extend(at_the_desk(&mut desk, &class));
    let (office, sale): (Office, PaySale) = sales::ready_to_pay();
    counted.push(office.counts_act(ANA, &sale).0);
    assert_eq!(counted, BUDGET);
}

/// What one more class, or one more late cancel, adds to a list.
#[test]
fn a_longer_list_sends_few_statements_more() {
    let lists = [1, 11].map(|classes| {
        let (desk, all) = many("2027-01-10", classes);
        assert_eq!(all.len(), usize::from(classes));
        let friday = desk.class("2027-01-08", 2);
        let made: BookingMade = read(desk.book(EVE, &friday));
        let week = format!(
            "booking_id={}&from=2027-01-04&to=2027-01-10",
            made.booking_id
        );
        let office = &desk.classes.office;
        office.counts_ask::<ListClassesToChangeTo>(EVE, &week).1
    });
    let mine = [1, 11].map(|lates| {
        let (mut desk, all) = many("2027-01-08", lates);
        let made = all.iter().map(|class| {
            let made: BookingMade = read(desk.book(EVE, class));
            made.booking_id
        });
        let made: Vec<_> = made.collect();
        desk.at("2027-01-08T10:00:00Z");
        for booking in &made {
            desk.cancel(EVE, booking);
        }
        desk.classes.office.counts_ask::<ListMyBookings>(EVE, "").1
    });
    let each = [lists, mine].map(|[few, many]| many.saturating_sub(few) / 10);
    assert_eq!(each, [3, 4]);
}

/// A day of short classes, one after the other.
fn many(day: &str, classes: u8) -> (Desk, Vec<Id<Session>>) {
    let desk = Desk::open();
    desk.give_pass(EVE, 30);
    let made = (8_u8..).take(usize::from(classes)).map(|hour| {
        let mut plan = desk.classes.plan(&format!("{hour:02}:00"));
        (plan.room_id, plan.instructor_id) = (None, None);
        plan.minutes = 30.into();
        let made: SessionCreated = read(desk.act(ANA, &desk.classes.on(day, plan)));
        made.session_id
    });
    let made = made.collect();
    (desk, made)
}
