//! Classes: what clients book, and who sees who comes.

use openmind_contract::bookings::{
    BookSession, BookingMade, CancelBooking, ChangeClass, CheckIn, CheckMyselfIn,
    GetBookingOptions, GetRoster, ListClassesToChangeTo, ListMyBookings, MarkNoShow, UndoCheckIn,
};
use openmind_core::booking::policy::{BookingPolicy, OwnCheckIn};
use openmind_core::id::{Booking, Session};

use super::super::booking::{Desk, EVE, FLO, GUS, booking};
use super::super::second_factor::read;
use super::super::*;
use super::{Case, EVERYONE, Scene, command, look_after, missing, query};

/// A class in studio 1 that Bo teaches, with Eve, her child Gus, and Flo in it.
pub fn scene() -> Scene {
    let mut desk = Desk::open();
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 5);
    }
    look_after(&desk);
    let rules = BookingPolicy {
        own_check_in: OwnCheckIn::On,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(rules).is_ok());
    let class = desk.class("2027-01-08", 9);
    let of_eve: BookingMade = read(desk.book(EVE, &class));
    let for_gus = BookSession {
        person_id: Some(id(GUS)),
        ..booking(&class)
    };
    let of_gus: BookingMade = read(desk.act(EVE, &for_gus));
    // Late enough to check people in and to miss them.
    desk.at("2027-01-08T23:10:00Z");
    let of_eve = of_eve.booking_id;
    let of_gus = of_gus.booking_id;
    let cases = cases(&class, &of_eve, &of_gus);
    Scene {
        office: desk.classes.office,
        cases,
        who: EVERYONE,
    }
}

fn cases(class: &Id<Session>, of_eve: &Id<Booking>, of_gus: &Id<Booking>) -> Vec<Case> {
    let mut cases = Vec::new();
    for person_id in [None, Some(id(EVE)), Some(id(GUS))] {
        cases.push(query(&ListMyBookings {
            person_id: person_id.clone(),
        }));
        cases.push(query(&GetBookingOptions {
            session_id: class.clone(),
            person_id: person_id.clone(),
            attendance: None,
        }));
        cases.push(command(&BookSession {
            person_id,
            ..booking(class)
        }));
    }
    for booking_id in [of_eve, of_gus] {
        let booking_id = booking_id.clone();
        cases.push(query(&ListClassesToChangeTo {
            booking_id: booking_id.clone(),
            ..ListClassesToChangeTo::example()
        }));
        cases.push(command(&ChangeClass {
            booking_id: booking_id.clone(),
            // Of whom it is comes before whether it fits.
            session_id: class.clone(),
            ..ChangeClass::example()
        }));
        cases.push(command(&CheckMyselfIn {
            booking_id: booking_id.clone(),
        }));
        cases.push(command(&CancelBooking { booking_id }));
    }
    let nothing = id(99);
    cases.push(missing(command(&CancelBooking {
        booking_id: nothing,
    })));
    for studio in [1, 11] {
        let of_class = |case: Case| if studio == 1 { case } else { missing(case) };
        let (studio_id, booking_id) = (id(studio), of_eve.clone());
        cases.push(of_class(query(&GetRoster {
            studio_id: id(studio),
            session_id: class.clone(),
        })));
        cases.push(of_class(command(&CheckIn {
            studio_id: id(studio),
            booking_id: booking_id.clone(),
        })));
        cases.push(of_class(command(&UndoCheckIn {
            studio_id: id(studio),
            booking_id: booking_id.clone(),
        })));
        cases.push(of_class(command(&MarkNoShow {
            studio_id,
            booking_id,
        })));
    }
    cases
}
