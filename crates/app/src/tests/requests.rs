//! A client asks for a time, and the studio offers one that is kept for a day.

use openmind_contract::appointments::{OptionPlan, OptionStaff};
use openmind_contract::bookings::BookingMade;
use openmind_contract::places::ArchiveRoom;
use openmind_contract::requests::{
    AcceptOffer, AnswerRequest, AppointmentRequested, ListMyRequests, ListOpenRequests,
    OpenRequests, RequestAnswer, RequestAppointment, RequestInfo, Requests, WithdrawRequest,
};
use openmind_contract::schedule::{CreateSeries, Repeats};
use openmind_core::appointment::request::RequestState;
use openmind_core::id::{AppointmentRequest, Person, Studio as StudioKind};
use openmind_core::schedule::Day;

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
    pub fn asks_for(&self, times: &[&str], message: &str) -> RequestAppointment {
        RequestAppointment {
            appointment_option_id: self.option.clone(),
            times: times.iter().map(|time| time.parse().unwrap()).collect(),
            message: message.to_owned().into(),
            ..RequestAppointment::example()
        }
    }

    pub fn request(&self, person: u8) -> Id<AppointmentRequest> {
        let asked = self.asks_for(&[THREE], "After work is best");
        let made: AppointmentRequested = read(self.desk.act(person, &asked));
        made.request_id
    }

    pub fn answer(
        &self,
        who: u8,
        request: &Id<AppointmentRequest>,
        answer: RequestAnswer,
    ) -> Outcome {
        let answer = AnswerRequest {
            studio_id: id(1),
            request_id: request.clone(),
            answer,
            note: "See you then".into(),
        };
        self.desk.act(who, &answer)
    }

    fn accept(&self, person: u8, request: &Id<AppointmentRequest>) -> Outcome {
        let seen = self.mine(person).into_iter();
        let seen = seen.map(|one| one.version).next();
        self.accept_as(person, request, seen.unwrap_or(1))
    }

    fn accept_as(&self, person: u8, request: &Id<AppointmentRequest>, version: u32) -> Outcome {
        let accept = AcceptOffer {
            version,
            request_id: request.clone(),
            pass_id: None,
        };
        self.desk.act(person, &accept)
    }

    fn withdraw(&self, person: u8, request: &Id<AppointmentRequest>) -> Outcome {
        let request_id = request.clone();
        self.desk.act(person, &WithdrawRequest { request_id })
    }

    pub fn mine(&self, person: u8) -> Vec<RequestInfo> {
        let office = &self.desk.classes.office;
        let mine: Requests = read(office.look::<ListMyRequests>(person));
        mine.items
    }

    fn every_wednesday(&self) -> CreateSeries {
        let classes = &self.desk.classes;
        CreateSeries {
            repeats: Repeats {
                days: vec![Day::Wednesday],
                every_weeks: 1.into(),
                until: None,
            },
            plan: classes.plan("10:00"),
            from: "2027-01-06".into(),
            studio_id: id(1),
            service_id: classes.service.clone(),
        }
    }

    fn unsettled(&self, person: u8) -> OpenRequests {
        let asked = format!("studio_id={}", id::<StudioKind>(1));
        let office = &self.desk.classes.office;
        read(office.ask::<ListOpenRequests>(person, pairs(&asked)))
    }
}

pub fn at(starts_at: &str) -> RequestAnswer {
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

#[test]
fn nobody_says_yes_to_a_time_they_did_not_see() {
    let private = Private::open();
    private.desk.give_pass(EVE, 1);
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    let seen = private.mine(EVE)[0].version;
    assert!(private.answer(CY, &request, at(ELEVEN)).is_ok());
    let refused = private.accept_as(EVE, &request, seen);
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    let made: BookingMade = read(private.accept(EVE, &request));
    let coming = &private.desk.bookings(EVE).coming[0];
    assert_eq!(coming.booking_id, made.booking_id);
    assert_eq!(coming.when.time, "11:00");
}

#[test]
fn staff_cannot_give_away_a_time_that_a_series_will_need() {
    let private = Private::open();
    let series = private.every_wednesday();
    assert!(private.desk.act(ANA, &series).is_ok());
    let request = private.request(EVE);
    // A Wednesday in September, for which no session is made yet.
    let refused = private.answer(CY, &request, at("2027-09-15T14:00:00Z"));
    assert_eq!(code(refused), Some(ProblemCode::RoomTaken));
    let refused = private
        .desk
        .act(CY, &private.for_client(EVE, "2027-09-15T14:00:00Z"));
    assert_eq!(code(refused), Some(ProblemCode::RoomTaken));
    let later = private.answer(CY, &request, at("2027-09-15T17:00:00Z"));
    assert!(later.is_ok());
}

#[test]
fn an_offer_that_ran_out_is_in_nobodys_way() {
    let mut private = Private::open();
    let request = private.request(EVE);
    assert!(
        private
            .answer(CY, &request, at("2027-06-04T14:00:00Z"))
            .is_ok()
    );
    let room = ArchiveRoom {
        studio_id: id(1),
        room_id: private.desk.classes.room.clone(),
    };
    let refused = private.desk.act(ANA, &room);
    assert_eq!(code(refused), Some(ProblemCode::InUse));
    private.desk.at("2027-01-09T10:00:00Z");
    assert!(private.desk.act(ANA, &room).is_ok());
}

#[test]
fn a_request_for_anyone_stays_so_and_only_the_desk_says_no() {
    let private = Private::open();
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    let open = &private.unsettled(BO).items[0].request;
    assert_eq!(open.instructor_id, None);
    let offer = open.offer.as_ref().unwrap();
    assert_eq!(offer.instructor_id, Some(id(BO)));
    let no = private.answer(BO, &request, RequestAnswer::Decline);
    assert_eq!(code(no), Some(ProblemCode::NotAllowed));
}

#[test]
fn an_offer_keeps_its_length_and_one_that_cannot_be_kept_says_so() {
    let private = Private::open();
    private.desk.give_pass(EVE, 2);
    let request = private.request(EVE);
    assert!(private.answer(CY, &request, at(NINE)).is_ok());
    let longer = OptionPlan {
        minutes: 90.into(),
        ..private.plan.clone()
    };
    assert!(private.change(longer).is_ok());
    let offer = private.mine(EVE).remove(0).offer.unwrap();
    assert_eq!(offer.when.ends_at, "2027-01-08T15:00:00Z".parse().unwrap());
    let by_ana = OptionPlan {
        staff: vec![OptionStaff {
            person_id: id(ANA),
            own_product_id: None,
        }],
        ..private.plan.clone()
    };
    assert!(private.change(by_ana).is_ok());
    let refused = private.accept(EVE, &request);
    assert_eq!(code(refused), Some(ProblemCode::TimeTaken));
}

#[test]
fn nothing_is_offered_to_someone_who_left() {
    let private = Private::open();
    let request = private.request(EVE);
    let studio = &private.desk.classes.office.studio;
    studio.script("UPDATE people SET state = 'archived' WHERE person_id LIKE '%05%'");
    let refused = private.answer(CY, &request, at(NINE));
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
}

#[test]
fn asking_and_taking_back_has_an_end() {
    let private = Private::open();
    for _ in 0..19 {
        let request = private.request(EVE);
        assert!(private.withdraw(EVE, &request).is_ok());
    }
    // A second tap on the last one is no new request.
    let last = private.request(EVE);
    assert_eq!(private.request(EVE), last);
    assert!(private.withdraw(EVE, &last).is_ok());
    let asked = private.asks_for(&[THREE], "");
    let refused = private.desk.act(EVE, &asked);
    assert_eq!(code(refused), Some(ProblemCode::TooManyRequests));
}

#[test]
fn what_was_offered_first_is_not_lost_to_a_later_series() {
    let private = Private::open();
    private.desk.give_pass(EVE, 1);
    let studio = &private.desk.classes.office.studio;
    studio.script("UPDATE entitlements SET expires_on = '2027-12-31'");
    let request = private.request(EVE);
    let offer = private.answer(CY, &request, at("2027-09-15T14:00:00Z"));
    assert!(offer.is_ok());
    assert!(private.desk.act(ANA, &private.every_wednesday()).is_ok());
    assert!(private.accept(EVE, &request).is_ok());
}

#[test]
fn an_offer_with_someone_else_is_not_ones_own_to_change() {
    let private = Private::open();
    let mut both = private.plan.clone();
    both.staff.push(OptionStaff {
        person_id: id(ANA),
        own_product_id: None,
    });
    assert!(private.change(both).is_ok());
    let request = private.request(EVE);
    let with_ana = RequestAnswer::Offer {
        starts_at: NINE.parse().unwrap(),
        instructor_id: id(ANA),
    };
    assert!(private.answer(CY, &request, with_ana).is_ok());
    let refused = private.answer(BO, &request, at(ELEVEN));
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    assert_eq!(private.unsettled(BO).items, []);
}
