//! Private sessions and substitutes, as those who work there see them.

use openmind_contract::appointments::MoveAppointmentForClient;
use openmind_contract::bookings::BookingMade;
use openmind_contract::homes::{
    AddClientPlace, GetVisitAddress, ListClientPlaces, PlaceAdded, SetTravelTime,
};
use openmind_contract::requests::{AnswerRequest, AppointmentRequested, RequestAnswer};
use openmind_contract::standing::EndStandingTime;
use openmind_contract::substitutes::{
    AnswerSubstitute, AskForSubstitute, StopSubstitute, SubstituteAsked,
};
use openmind_core::id::{Person, Session};

use super::super::booking::{EVE, FLO};
use super::super::homes::at_home;
use super::super::office::{ANA, BO, CY};
use super::super::private::{NINE, Private};
use super::super::second_factor::read;
use super::super::*;
use super::{Case, EVERYONE, Scene, missing, staff_command, staff_query};

/// Bo teaches Eve. Flo teaches classes too.
pub fn scene() -> Scene {
    let private = Private::open();
    let office = &private.desk.classes.office;
    office.give(ANA, FLO, Role::Instructor, Some(1)).unwrap();
    office.studio.script(
        r#"INSERT INTO staff_profiles
         VALUES ('per_00000000020000000000000000', 'bo', '{"en":{"name":"Bo"}}', NULL, 0, 1);"#,
    );
    let mut cases = requests(&private);
    cases.extend(sessions(&private));
    cases.extend(homes(&private));
    cases.extend(substitutes(&private));
    Scene {
        office: private.desk.classes.office,
        cases,
        who: EVERYONE,
    }
}

/// Bo goes to Eve. Flo teaches too, and has nothing to do there.
pub fn visit_scene() -> Scene {
    let private = at_home();
    let office = &private.desk.classes.office;
    office.give(ANA, FLO, Role::Instructor, Some(1)).unwrap();
    let home = private.home_of(EVE);
    assert!(private.visits(EVE, NINE, &home).is_ok());
    let session_id = private.desk.bookings(EVE).coming[0].session_id.clone();
    let address = |studio| {
        staff_query(&GetVisitAddress {
            studio_id: id(studio),
            session_id: session_id.clone(),
        })
    };
    let cases = vec![address(1), missing(address(11))];
    Scene {
        office: private.desk.classes.office,
        cases,
        who: EVERYONE,
    }
}

fn offers(instructor: u8) -> RequestAnswer {
    RequestAnswer::Offer {
        starts_at: "2027-01-12T15:00:00Z".parse().unwrap(),
        instructor_id: id(instructor),
    }
}

/// One for anyone, and one for Bo, in this studio and asked for in another.
fn requests(private: &Private) -> Vec<Case> {
    let mut cases = Vec::new();
    let instructors: [Option<Id<Person>>; 2] = [None, Some(id(BO))];
    for instructor_id in instructors {
        let asks = private.asks_for(&["2027-01-15T20:00:00Z"], "After work");
        let asks = openmind_contract::requests::RequestAppointment {
            instructor_id,
            ..asks
        };
        let made: AppointmentRequested = read(private.desk.act(EVE, &asks));
        for answer in [offers(BO), offers(FLO), RequestAnswer::Decline] {
            let answers = AnswerRequest {
                studio_id: id(1),
                request_id: made.request_id.clone(),
                answer,
                note: String::new().into(),
            };
            cases.push(staff_command(&answers));
            let studio_id = id(11);
            cases.push(missing(staff_command(&AnswerRequest {
                studio_id,
                ..answers
            })));
        }
    }
    cases
}

fn sessions(private: &Private) -> Vec<Case> {
    let of_eve = private.for_client(EVE, "2027-01-13T14:00:00Z");
    let made: BookingMade = read(private.desk.act(CY, &of_eve));
    let mut cases = Vec::new();
    for instructor in [None, Some(BO), Some(FLO)] {
        cases.push(staff_command(&MoveAppointmentForClient {
            studio_id: id(1),
            booking_id: made.booking_id.clone(),
            starts_at: "2027-01-14T14:00:00Z".parse().unwrap(),
            instructor_id: instructor.map(id),
            version: None,
        }));
    }
    let started = private.start(EVE);
    for studio in [1, 11] {
        let end = staff_command(&EndStandingTime {
            studio_id: id(studio),
            standing_id: started.standing_id.clone(),
            last_day: "2027-01-20".into(),
            version: 1,
        });
        cases.push(if studio == 1 { end } else { missing(end) });
    }
    cases
}

fn homes(private: &Private) -> Vec<Case> {
    let mut cases = Vec::new();
    for client in [EVE, FLO] {
        let add = AddClientPlace {
            person_id: id(client),
            ..AddClientPlace::example()
        };
        let added: PlaceAdded = read(private.desk.act(CY, &add));
        cases.push(staff_query(&ListClientPlaces {
            studio_id: id(1),
            person_id: id(client),
        }));
        cases.push(staff_command(&SetTravelTime {
            studio_id: id(1),
            client_place_id: added.client_place_id,
            travel_minutes: 10.into(),
        }));
    }
    cases
}

fn substitutes(private: &Private) -> Vec<Case> {
    let class: Id<Session> = private.desk.class("2027-01-11", 3);
    let sought: Id<Session> = private.desk.class("2027-01-12", 3);
    let asks = |session: &Id<Session>, studio: u8| AskForSubstitute {
        studio_id: id(studio),
        session_id: session.clone(),
        note: String::new().into(),
    };
    let asked: SubstituteAsked = read(private.desk.act(BO, &asks(&sought, 1)));
    let substitution_id = asked.substitution_id;
    let mut cases = vec![
        staff_command(&asks(&class, 1)),
        missing(staff_command(&asks(&class, 11))),
        // It is no session at a client's place, so there is no address.
        missing(staff_query(&GetVisitAddress {
            studio_id: id(1),
            session_id: class,
        })),
        staff_command(&StopSubstitute {
            studio_id: id(1),
            substitution_id: substitution_id.clone(),
        }),
        missing(staff_command(&StopSubstitute {
            studio_id: id(11),
            substitution_id: substitution_id.clone(),
        })),
    ];
    for yes in [true, false] {
        cases.push(staff_command(&AnswerSubstitute {
            studio_id: id(1),
            substitution_id: substitution_id.clone(),
            yes,
            version: 1,
        }));
    }
    cases
}
