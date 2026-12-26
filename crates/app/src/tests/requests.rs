//! A client asks for a time, and the studio offers one that is kept for a day.

use openmind_contract::bookings::BookingMade;
use openmind_contract::requests::{
    AcceptOffer, AnswerRequest, AppointmentRequested, ListMyRequests, ListOpenRequests,
    OpenRequests, RequestAnswer, RequestAppointment, RequestInfo, Requests, WithdrawRequest,
};
use openmind_core::appointment::request::RequestState;
use openmind_core::id::{AppointmentRequest, Person, Studio as StudioKind};

use super::booking::{EVE, FLO};
use super::office::{ANA, BO, CY, wrong};
use super::private::{ELEVEN, FRIDAY, NINE, Private};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::live::{newest, news};

/// Friday at three in the afternoon, when nobody can be booked.
const THREE: &str = "2027-01-08T20:00:00Z";

impl Private {
    fn asks_for(&self, times: &[&str], message: &str) -> RequestAppointment {
        RequestAppointment {
            appointment_option_id: self.option.clone(),
            times: times.iter().map(|time| time.parse().unwrap()).collect(),
            message: message.to_owned(),
            ..RequestAppointment::example()
        }
    }

    fn request(&self, person: u8) -> Id<AppointmentRequest> {
        let asked = self.asks_for(&[THREE], "After work is best");
        let made: AppointmentRequested = read(self.desk.act(person, &asked));
        made.request_id
    }

    fn answer(&self, who: u8, request: &Id<AppointmentRequest>, answer: RequestAnswer) -> Outcome {
        let answer = AnswerRequest {
            studio_id: id(1),
            request_id: request.clone(),
            answer,
            note: "See you then".to_owned(),
        };
        self.desk.act(who, &answer)
    }

    fn accept(&self, person: u8, request: &Id<AppointmentRequest>) -> Outcome {
        let accept = AcceptOffer {
            request_id: request.clone(),
            pass_id: None,
        };
        self.desk.act(person, &accept)
    }

    fn withdraw(&self, person: u8, request: &Id<AppointmentRequest>) -> Outcome {
        let request_id = request.clone();
        self.desk.act(person, &WithdrawRequest { request_id })
    }

    fn mine(&self, person: u8) -> Vec<RequestInfo> {
        let office = &self.desk.classes.office;
        let mine: Requests = read(office.look::<ListMyRequests>(person));
        mine.items
    }

    fn unsettled(&self, person: u8) -> OpenRequests {
        let asked = format!("studio_id={}", id::<StudioKind>(1));
        let office = &self.desk.classes.office;
        read(office.ask::<ListOpenRequests>(person, pairs(&asked)))
    }
}

fn at(starts_at: &str) -> RequestAnswer {
    RequestAnswer::Offer {
        starts_at: starts_at.parse().unwrap(),
        instructor_id: id(BO),
    }
}

#[test]
fn an_offer_tells_the_time_on_the_clock_of_the_studio() {
    let private = Private::open();
    let request = private.request(EVE);
    assert_eq!(private.mine(EVE)[0].state, RequestState::New);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());

    let mine = &private.mine(EVE)[0];
    assert_eq!(mine.state, RequestState::Offered);
    assert_eq!(mine.note, "See you then");
    let offer = mine.offer.as_ref().unwrap();
    assert_eq!(
        (&*offer.when.day.to_string(), &*offer.when.time),
        (FRIDAY, "09:00")
    );
}

#[test]
fn nobody_else_gets_the_time_while_it_is_offered() {
    let private = Private::open();
    private.desk.give_pass(FLO, 2);
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    assert!(!private.times(FLO, FRIDAY).contains(&"09:00".to_owned()));
    let taken = private.book(FLO, NINE);
    assert_eq!(code(taken), Some(ProblemCode::TimeTaken));
    let taken = private.desk.act(CY, &private.for_client(FLO, NINE));
    assert_eq!(code(taken), Some(ProblemCode::RoomTaken));
}

#[test]
fn the_yes_books_it_once() {
    let private = Private::open();
    private.desk.give_pass(EVE, 2);
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    let made: BookingMade = read(private.accept(EVE, &request));
    let coming = private.desk.bookings(EVE).coming;
    assert_eq!(coming.len(), 1);
    assert_eq!(coming[0].booking_id, made.booking_id);
    assert_eq!(private.desk.left(EVE), Some(1));
    assert_eq!(private.mine(EVE)[0].state, RequestState::Agreed);
    let twice = private.accept(EVE, &request);
    assert_eq!(code(twice), Some(ProblemCode::WrongMoment));
    assert_eq!(private.unsettled(CY).items, []);
}

#[test]
fn after_a_day_the_time_is_free_again_and_the_studio_can_offer_another() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 1);
    private.desk.give_pass(FLO, 1);
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    private.desk.at("2027-01-07T10:00:00Z");
    let late = private.accept(EVE, &request);
    assert_eq!(code(late), Some(ProblemCode::WrongMoment));
    let mine = &private.mine(EVE)[0];
    assert_eq!((mine.state, &mine.offer), (RequestState::Expired, &None));
    assert!(private.book(FLO, NINE).is_ok());

    assert_eq!(private.unsettled(CY).items.len(), 1);
    let gone = private.answer(CY, &request, at(NINE));
    assert_eq!(code(gone), Some(ProblemCode::RoomTaken));
    assert!(private.answer(CY, &request, at(ELEVEN)).is_ok());
    assert!(private.accept(EVE, &request).is_ok());
}

#[test]
fn a_new_answer_gives_the_last_time_back() {
    let private = Private::open();
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    assert!(private.answer(CY, &request, at(ELEVEN)).is_ok());
    let times = private.times(FLO, FRIDAY);
    assert!(times.contains(&"09:00".to_owned()));
    assert!(!times.contains(&"11:00".to_owned()));
    assert!(private.answer(CY, &request, RequestAnswer::Decline).is_ok());
    assert!(private.times(FLO, FRIDAY).contains(&"11:00".to_owned()));
    assert_eq!(private.mine(EVE)[0].state, RequestState::Declined);
    let over = private.answer(CY, &request, at(NINE));
    assert_eq!(code(over), Some(ProblemCode::WrongMoment));
}

#[test]
fn asking_again_replaces_what_was_asked() {
    let private = Private::open();
    let first = private.request(EVE);
    assert_eq!(private.request(EVE), first);
    let other = private.asks_for(&[], "Any morning");
    let again: AppointmentRequested = read(private.desk.act(EVE, &other));
    assert_eq!(again.request_id, first);
    let mine = private.mine(EVE);
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].message, "Any morning");
}

#[test]
fn an_offer_waits_for_an_answer_and_a_no_frees_the_time() {
    let private = Private::open();
    let first = private.request(EVE);
    let other = private.asks_for(&[], "Any morning");
    assert!(private.answer(CY, &first, at(NINE)).is_ok());
    let refused = private.desk.act(EVE, &other);
    assert_eq!(code(refused), Some(ProblemCode::AlreadyThere));
    assert!(private.withdraw(EVE, &first).is_ok());
    assert!(private.withdraw(EVE, &first).is_ok());
    assert!(private.times(FLO, FRIDAY).contains(&"09:00".to_owned()));
    assert_ne!(private.request(EVE), first);
}

#[test]
fn a_request_says_when() {
    let private = Private::open();
    let fields = |asked: &RequestAppointment| {
        let wrong = wrong(private.desk.act(EVE, asked));
        wrong
            .into_iter()
            .map(|(field, _)| field)
            .collect::<Vec<_>>()
    };
    assert_eq!(fields(&private.asks_for(&[], " ")), ["message"]);
    assert_eq!(
        fields(&private.asks_for(&["2026-12-01T10:00:00Z"], "")),
        ["times"]
    );
    assert_eq!(
        fields(&private.asks_for(&["2029-01-01T10:00:00Z"], "")),
        ["times"]
    );
    assert_eq!(fields(&private.asks_for(&[NINE; 6], "")), ["times"]);
}

#[test]
fn only_those_it_concerns_see_and_answer_a_request() {
    let private = Private::open();
    let request = private.request(EVE);
    assert_eq!(private.mine(FLO), []);
    for refused in [
        private.accept(FLO, &request),
        private.withdraw(FLO, &request),
        private.answer(EVE, &request, at(NINE)),
    ] {
        assert!(matches!(
            code(refused),
            Some(ProblemCode::NotAllowed | ProblemCode::NotFound)
        ));
    }
    // Bo gives these sessions, and offers their own time but not that of someone else.
    assert_eq!(private.unsettled(BO).items[0].person_id, id::<Person>(EVE));
    let for_ana = RequestAnswer::Offer {
        starts_at: NINE.parse().unwrap(),
        instructor_id: id(ANA),
    };
    let refused = private.answer(BO, &request, for_ana);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(private.answer(BO, &request, at(THREE)).is_ok());
}

#[test]
fn both_sides_hear_that_a_request_moved() {
    let private = Private::open();
    let store = &private.desk.classes.office.studio.store;
    let before = newest(store).unwrap();
    private.request(EVE);
    let heard = news(store, before).unwrap();
    let eve = format!("person:{}", id::<Person>(EVE));
    assert_eq!(heard.tell, [eve, "schedule".to_owned()].into());
}

#[test]
fn a_yes_without_a_pass_changes_nothing() {
    let private = Private::open();
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    let refused = private.accept(EVE, &request);
    assert_eq!(code(refused), Some(ProblemCode::NoUsablePass));
    assert_eq!(private.mine(EVE)[0].state, RequestState::Offered);
    assert!(!private.times(FLO, FRIDAY).contains(&"09:00".to_owned()));
}
