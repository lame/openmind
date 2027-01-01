//! How many statements the commonest actions send. With a database elsewhere each one is a way there
//! and back (`docs/design/29-data-store.md`), so a new feature may not add one without a word.

use openmind_contract::bookings::{
    BookForClient, BookingMade, CancelBooking, CheckIn, GetBookingOptions, GetRoster,
    ListMyBookings,
};
use openmind_contract::people::ListPeople;
use openmind_contract::sales::PaySale;
use openmind_contract::schedule::GetSchedule;
use openmind_core::id::{Session, Studio as StudioKind};

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::office::{ANA, CY, Office};
use super::sales;
use super::schedule::pairs;
use super::*;

/// Two of each that writes are for the ledger: it looks whether someone wrote by hand, and ends the
/// change.
///
/// For an owner or an admin, one is for where the instance is: the links in emails need it.
///
/// Fewer is always welcome: then the number here goes down with it. One more needs a good reason.
const BUDGET: [(&str, usize); 10] = [
    ("get_schedule", 6),
    ("get_booking_options", 20),
    ("book_session", 44),
    ("list_my_bookings", 8),
    ("cancel_booking", 38),
    ("book_for_client", 40),
    ("get_roster", 9),
    ("check_in", 17),
    ("list_people", 1),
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
        studio_id: studio,
        booking_id: made.booking_id,
    };
    let (checks, _) = office.counts_act(CY, &check_in);
    let people = office.counts_ask::<ListPeople>(ANA, "");
    vec![books, roster, checks, people]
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
    vec![schedule, options, books, mine, cancels]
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
