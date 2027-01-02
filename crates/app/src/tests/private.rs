//! Private sessions: a studio offers them, clients take free times, and nobody else hears of it.

use openmind_contract::appointments::{
    AppointmentOptionCreated, AppointmentOptions, ArchiveAppointmentOption, BookAppointment,
    BookAppointmentForClient, BookableHours, ChangeAppointmentOption, CreateAppointmentOption,
    FreeTimes, GetBookableHours, ListFreeTimes, MoveAppointment, MoveAppointmentForClient,
    OfficeOption, OfficeOptions, OnDays, OpenHours, OptionPlan, OptionStaff, SetBookableHours,
    SetTimeRules,
};
use openmind_contract::bookings::{
    BookForClient, BookingMade, GetBookingOptions, Payment, WhenFull,
};
use openmind_contract::instructors::SetInstructor;
use openmind_contract::problem::Param;
use openmind_contract::schedule::{
    CreateSeries, GetOfficeSchedule, OfficeSchedule, OfficeSession, Repeats, SessionClient,
};
use openmind_contract::services::{ArchiveService, CreateService, ServiceCreated};
use openmind_core::access::{Actor, ApiScope};
use openmind_core::appointment::{HeldAt, NewClients, PaidWhen, TimeRules, Way};
use openmind_core::booking::BookingState;
use openmind_core::id::{AppointmentOption, Booking, Person, Session, Studio as StudioKind};
use openmind_core::schedule::Day;
use openmind_core::service::ServiceKind;

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, CY, Office, wrong};
use super::schedule::{cancel, pairs};
use super::second_factor::read;
use super::*;
use crate::appointments::options::{ListAppointmentOptions, ListOfficeOptions};

/// Bo gives an hour in the big room, with a quarter to clear away, on every day from nine to one.
pub struct Private {
    pub desk: Desk,
    pub plan: OptionPlan,
    pub option: Id<AppointmentOption>,
}

fn every_day(from: &str, until: &str) -> Vec<OpenHours> {
    let days = Day::ALL.into_iter();
    let hours = days.map(|weekday| OpenHours {
        on: OnDays::Every { weekday },
        from: from.to_owned().into(),
        until: until.to_owned().into(),
        open: true,
    });
    hours.collect()
}

impl Private {
    pub fn open() -> Self {
        let desk = Desk::open();
        desk.classes.office.studio.script(
            r#"INSERT INTO products
             VALUES ('prd_00000000020000000000000000', 'mer_00000000010000000000000000', 'drop_in',
               '{"en":{"name":"One hour"}}',
               '{"type":"drop_in","valid":{"starts":"purchase","lasts":{"type":"days","count":60}}}',
               'none', NULL, NULL, 1, 1, NULL);
             INSERT INTO prices (price_id, product_id, amount_cents, audience, from_at)
             VALUES ('prc_00000000010000000000000000', 'prd_00000000020000000000000000', 9000,
               'everyone', 0);"#,
        );
        let service = CreateService {
            kind: ServiceKind::Appointment,
            ..CreateService::example()
        };
        let service: ServiceCreated = read(desk.act(ANA, &service));
        // The pack is for any class, and for this service too.
        let covered = desk.classes.office.studio.store.0.transact(|tx| {
            tx.run(
                "INSERT INTO product_coverage (product_id, line, service_id)
                 VALUES ('prd_00000000010000000000000000', 2, ?)",
                &[service.service_id.as_str().into()],
            )
        });
        assert_eq!(covered, Ok(1));
        let plan = OptionPlan {
            service_id: service.service_id,
            product_id: id(2),
            room_ids: vec![desk.classes.room.clone()],
            staff: vec![OptionStaff {
                person_id: id(BO),
                own_product_id: None,
            }],
            ..CreateAppointmentOption::example().option
        };
        let option = plan.clone();
        let made: AppointmentOptionCreated =
            read(desk.act(ANA, &CreateAppointmentOption { option }));
        let private = Self {
            desk,
            plan,
            option: made.appointment_option_id,
        };
        private.hours(BO, every_day("09:00", "13:00"));
        private.rules(TimeRules::default());
        private
    }

    pub fn told(&self, person: u8) -> BookableHours {
        let (studio, person) = (id::<StudioKind>(1), id::<Person>(person));
        let asked = format!("studio_id={studio}&person_id={person}");
        let office = &self.desk.classes.office;
        read(office.ask::<GetBookableHours>(ANA, pairs(&asked)))
    }

    pub fn hours(&self, person: u8, hours: Vec<OpenHours>) {
        let set = SetBookableHours {
            studio_id: id(1),
            person_id: id(person),
            hours,
            version: self.told(person).hours_version,
        };
        assert!(self.desk.act(ANA, &set).is_ok());
    }

    /// Of Bo, who sets them.
    pub fn rules(&self, rules: TimeRules) {
        let set = SetTimeRules {
            studio_id: id(1),
            person_id: id(BO),
            rules,
            version: self.told(BO).rules_version,
        };
        assert!(self.desk.act(BO, &set).is_ok());
    }

    pub fn office_option(&self) -> OfficeOption {
        let office = &self.desk.classes.office;
        let told: OfficeOptions = read(office.ask::<ListOfficeOptions>(ANA, pairs("")));
        let mut items = told.items.into_iter();
        let found = items.find(|one| one.appointment_option_id == self.option);
        found.expect("the option is there")
    }

    pub fn change(&self, option: OptionPlan) -> Outcome {
        let change = ChangeAppointmentOption {
            appointment_option_id: self.option.clone(),
            option,
            version: self.office_option().version,
        };
        self.desk.act(ANA, &change)
    }

    pub fn times(&self, person: u8, day: &str) -> Vec<String> {
        let found = self.free(person, day);
        found.items.into_iter().map(|one| one.when.time).collect()
    }

    pub fn free(&self, person: u8, day: &str) -> FreeTimes {
        read(self.free_with(person, day, ""))
    }

    fn free_with(&self, person: u8, day: &str, more: &str) -> Outcome {
        let studio = id::<StudioKind>(1);
        let option = &self.option;
        let asked =
            format!("studio_id={studio}&appointment_option_id={option}&from={day}&to={day}{more}");
        let office = &self.desk.classes.office;
        office.ask::<ListFreeTimes>(person, pairs(&asked))
    }

    pub fn asks(&self, starts_at: &str) -> BookAppointment {
        BookAppointment {
            appointment_option_id: self.option.clone(),
            starts_at: starts_at.parse().unwrap(),
            ..BookAppointment::example()
        }
    }

    pub fn book(&self, person: u8, starts_at: &str) -> Outcome {
        self.desk.act(person, &self.asks(starts_at))
    }

    pub fn for_client(&self, person: u8, starts_at: &str) -> BookAppointmentForClient {
        BookAppointmentForClient {
            appointment_option_id: self.option.clone(),
            starts_at: starts_at.parse().unwrap(),
            instructor_id: id(BO),
            person_id: id(person),
            ..BookAppointmentForClient::example()
        }
    }
}

pub const FRIDAY: &str = "2027-01-08";
/// Friday at nine and at eleven, in New York.
pub const NINE: &str = "2027-01-08T14:00:00Z";
pub const ELEVEN: &str = "2027-01-08T16:00:00Z";

fn to(booking_id: &Id<Booking>, starts_at: &str) -> MoveAppointment {
    MoveAppointment {
        booking_id: booking_id.clone(),
        starts_at: starts_at.parse().unwrap(),
        instructor_id: None,
    }
}

#[test]
fn a_booked_time_is_gone_with_the_time_around_it() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    let all = [
        "09:00", "09:30", "10:00", "10:30", "11:00", "11:30", "12:00",
    ];
    assert_eq!(private.times(EVE, FRIDAY), all);
    let made: BookingMade = read(private.book(EVE, "2027-01-08T15:30:00Z"));
    assert_eq!(made.state, BookingState::Booked);
    assert_eq!(private.desk.left(EVE), Some(4));
    // From half past ten to a quarter to twelve.
    assert_eq!(private.times(FLO, FRIDAY), ["09:00", "12:00"]);
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(mine.appointment_option_id, Some(private.option.clone()));
    assert_eq!(mine.payment, Payment::Pass);
}

#[test]
fn two_clients_who_want_the_same_time_get_one_session() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.desk.give_pass(FLO, 5);
    let first: BookingMade = read(private.book(EVE, NINE));
    let again: BookingMade = read(private.book(EVE, NINE));
    assert_eq!(first, again, "a second tap books nothing more");
    let refused = private.book(FLO, NINE).unwrap_err().problem;
    assert_eq!(refused.code, ProblemCode::TimeTaken);
    let close = "2027-01-08T15:30:00Z 2027-01-08T16:00:00Z 2027-01-08T16:30:00Z";
    assert_eq!(refused.params["closest"], Param::Text(close.to_owned()));
    let sessions = "SELECT count(*) AS n FROM sessions";
    assert_eq!(private.desk.classes.office.studio.count(sessions), 1);
    assert_eq!(private.desk.left(FLO), Some(5));
}

#[test]
fn no_public_answer_shows_a_private_session() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    assert!(private.book(EVE, NINE).is_ok());
    let session = private.desk.bookings(EVE).coming[0].session_id.clone();
    assert_eq!(private.desk.classes.public("").items, []);
    let refused = private.desk.book(FLO, &session);
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    let asked = format!("session_id={session}");
    let office = &private.desk.classes.office;
    let refused = office.ask::<GetBookingOptions>(FLO, pairs(&asked));
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    let staff = private.desk.classes.all("2027-01-04", "2027-01-10");
    assert_eq!(staff[0].appointment_option_id, Some(private.option.clone()));
    // Bo is not shown to clients, so neither is who gives it.
    assert_eq!(private.free(EVE, FRIDAY).items[0].instructor_id, None);
}

#[test]
fn who_cancels_gives_the_time_back() {
    let private = Private::open();
    private.desk.give_pass(EVE, 1);
    private.desk.give_pass(FLO, 1);
    let made: BookingMade = read(private.book(EVE, NINE));
    let over = private.desk.cancel(EVE, &made.booking_id);
    assert!(over.visit_returned);
    assert_eq!(private.desk.left(EVE), Some(1));
    assert_eq!(private.desk.bookings(EVE).coming, []);
    assert!(private.book(FLO, NINE).is_ok());
    // The studio cancels: the client still sees that, and gets the visit back.
    let session = private.desk.bookings(FLO).coming[0].session_id.clone();
    assert!(private.desk.act(ANA, &cancel(session)).is_ok());
    let told = &private.desk.bookings(FLO).coming[0];
    assert!(told.session_cancelled);
    assert_eq!(private.desk.left(FLO), Some(1));
}

#[test]
fn a_late_cancel_costs_the_visit_and_still_gives_the_time_back() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 1);
    let made: BookingMade = read(private.book(EVE, ELEVEN));
    private.desk.at("2027-01-08T12:00:00Z");
    let over = private.desk.cancel(EVE, &made.booking_id);
    assert_eq!(over.state, BookingState::LateCancelled);
    assert_eq!(private.desk.left(EVE), Some(0));
    // Whoever takes the same time again after all pays once.
    let again = private.for_client(EVE, ELEVEN);
    let again: BookingMade = read(private.desk.act(CY, &again));
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(mine.payment, Payment::Pass);
    assert_eq!(private.desk.left(EVE), Some(0));
    private.desk.cancel(EVE, &again.booking_id);
    let other = private.for_client(FLO, ELEVEN);
    assert!(private.desk.act(CY, &other).is_ok());
}

#[test]
fn a_late_cancel_does_not_read_as_if_the_studio_had_cancelled() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 1);
    let made: BookingMade = read(private.book(EVE, ELEVEN));
    private.desk.at("2027-01-08T12:00:00Z");
    private.desk.cancel(EVE, &made.booking_id);
    private.desk.at("2027-01-09T12:00:00Z");
    let past = &private.desk.bookings(EVE).past[0];
    assert_eq!(past.state, BookingState::LateCancelled);
    assert!(!past.session_cancelled);
}

#[test]
fn the_times_to_move_to_count_its_own_as_free() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 1);
    let made: BookingMade = read(private.book(EVE, NINE));
    let can_move = |private: &Private| private.desk.bookings(EVE).coming[0].can_move;
    assert!(can_move(&private));
    let asked = format!("&moving={}", made.booking_id);
    let free: FreeTimes = read(private.free_with(EVE, FRIDAY, &asked));
    assert_eq!(free.items[1].when.time, "09:30");
    assert_ne!(private.times(EVE, FRIDAY)[0], "09:00");
    let stranger = private.free_with(FLO, FRIDAY, &asked);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    private.desk.at("2027-01-08T03:00:00Z");
    assert!(!can_move(&private));
}

#[test]
fn a_client_moves_a_session_until_the_limit_and_the_visit_stays_with_it() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 1);
    let made: BookingMade = read(private.book(EVE, NINE));
    // Half an hour later overlaps only itself.
    let later = to(&made.booking_id, "2027-01-08T14:30:00Z");
    assert!(private.desk.act(EVE, &later).is_ok());
    let stranger = private.desk.act(FLO, &later);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    assert_eq!(private.times(FLO, FRIDAY), ["11:00", "11:30", "12:00"]);
    assert_eq!(private.desk.left(EVE), Some(0));
    // The pass ends with January.
    let too_far = private
        .desk
        .act(EVE, &to(&made.booking_id, "2027-02-02T14:00:00Z"));
    assert_eq!(code(too_far), Some(ProblemCode::NoUsablePass));
    private.desk.at("2027-01-08T03:00:00Z");
    let late = private.desk.act(EVE, &to(&made.booking_id, ELEVEN));
    assert_eq!(code(late), Some(ProblemCode::BookingClosed));
    let by_staff = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id,
        starts_at: "2027-01-08T20:00:00Z".parse().unwrap(),
        instructor_id: None,
        version: None,
    };
    assert!(private.desk.act(BO, &by_staff).is_ok());
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(mine.when.time, "15:00");
}

#[test]
fn a_move_names_the_version_it_was_read_in_and_a_stale_one_is_refused() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    let made: BookingMade = read(private.book(EVE, NINE));
    let session = private.desk.bookings(EVE).coming[0].session_id.clone();
    let version = |private: &Private| -> u32 {
        let items = private.desk.classes.all(FRIDAY, FRIDAY);
        let found = items.iter().find(|one| one.session_id == session);
        found.expect("the session is there").version
    };
    let seen = version(&private);
    let first = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id.clone(),
        starts_at: ELEVEN.parse().unwrap(),
        instructor_id: None,
        version: Some(seen),
    };
    assert!(private.desk.act(BO, &first).is_ok());
    assert_eq!(version(&private), seen + 1);
    let second = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id.clone(),
        starts_at: "2027-01-08T17:00:00Z".parse().unwrap(),
        instructor_id: None,
        version: Some(seen + 1),
    };
    assert!(private.desk.act(ANA, &second).is_ok());
    assert_eq!(private.desk.bookings(EVE).coming[0].when.time, "12:00");
    let undo = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id.clone(),
        starts_at: NINE.parse().unwrap(),
        instructor_id: None,
        version: Some(seen + 1),
    };
    let refused = private.desk.act(BO, &undo);
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(private.desk.bookings(EVE).coming[0].when.time, "12:00");
    // Without a version it goes through as before.
    let without = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id,
        starts_at: NINE.parse().unwrap(),
        instructor_id: None,
        version: None,
    };
    assert!(private.desk.act(BO, &without).is_ok());
    assert_eq!(private.desk.bookings(EVE).coming[0].when.time, "09:00");
}

#[test]
fn a_class_and_a_private_session_never_meet() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.desk.classes.planned(FRIDAY, "10:00");
    assert_eq!(private.times(EVE, FRIDAY), ["11:00", "11:30", "12:00"]);
    assert!(private.book(EVE, ELEVEN).is_ok());
    // The quarter to clear away counts for the class too.
    let classes = &private.desk.classes;
    let plan = classes.plan("12:10");
    let taken = private.desk.act(ANA, &classes.on(FRIDAY, plan));
    assert_eq!(code(taken), Some(ProblemCode::RoomTaken));
    // At quarter past ten the class is still on.
    let staff = private.for_client(FLO, "2027-01-08T15:15:00Z");
    let taken = private.desk.act(CY, &staff);
    assert_eq!(code(taken), Some(ProblemCode::RoomTaken));
}

#[test]
fn a_series_keeps_its_time_beyond_the_days_that_are_made() {
    let private = Private::open();
    let far = TimeRules {
        days_ahead: 365,
        ..TimeRules::default()
    };
    private.rules(far);
    let classes = &private.desk.classes;
    let series = CreateSeries {
        studio_id: id(1),
        service_id: classes.service.clone(),
        from: "2027-01-06".into(),
        repeats: Repeats {
            days: vec![Day::Wednesday],
            every_weeks: 1.into(),
            until: None,
        },
        plan: classes.plan("10:00"),
    };
    assert!(private.desk.act(ANA, &series).is_ok());
    // Both are Wednesdays. Only the first has a session yet.
    let free = ["11:00", "11:30", "12:00"];
    assert_eq!(private.times(EVE, "2027-01-13"), free);
    assert_eq!(private.times(EVE, "2027-09-15"), free);
}

#[test]
fn staff_book_at_any_time_and_the_client_pays_there() {
    let mut private = Private::open();
    private.desk.at("2027-01-08T21:00:00Z");
    // At half past four, in half an hour, outside the usual hours.
    let soon = private.for_client(EVE, "2027-01-08T21:30:00Z");
    let stranger = private.desk.act(FLO, &soon);
    assert_eq!(code(stranger), Some(ProblemCode::NotAllowed));
    assert!(private.desk.act(BO, &soon).is_ok());
    assert_eq!(private.desk.bookings(EVE).coming[0].payment, Payment::Open);
    let not_theirs = BookAppointmentForClient {
        instructor_id: id(CY),
        ..private.for_client(FLO, "2027-01-08T23:00:00Z")
    };
    let refused = wrong(private.desk.act(CY, &not_theirs));
    assert_eq!(refused[0].0, "instructor_id");
}

#[test]
fn who_pays_after_the_session_needs_no_pass() {
    let private = Private::open();
    let refused = private.book(EVE, NINE);
    assert_eq!(code(refused), Some(ProblemCode::NoUsablePass));
    let after = OptionPlan {
        paid: PaidWhen::After,
        ..private.plan.clone()
    };
    assert!(private.change(after).is_ok());
    assert!(private.book(EVE, NINE).is_ok());
    assert_eq!(private.desk.bookings(EVE).coming[0].payment, Payment::Open);
}

#[test]
fn an_instructor_decides_about_new_clients() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.desk.give_pass(FLO, 5);
    assert!(private.book(EVE, "2027-01-06T14:00:00Z").is_ok());
    private.desk.at("2027-01-06T20:00:00Z");
    let rules = |new_clients| TimeRules {
        new_clients,
        ..TimeRules::default()
    };
    private.rules(rules(NewClients::AskFirst));
    let way = |person| private.free(person, FRIDAY).items[0].way;
    assert_eq!([way(EVE), way(FLO)], [Way::AtOnce, Way::AskFirst]);
    let asks = private.book(FLO, NINE);
    assert_eq!(code(asks), Some(ProblemCode::AskFirst));
    private.rules(rules(NewClients::Closed));
    assert_eq!(private.free(FLO, FRIDAY).items, []);
    assert!(private.book(EVE, NINE).is_ok());
}

#[test]
fn clients_choose_among_the_instructors_that_are_shown() {
    let private = Private::open();
    let list = || -> AppointmentOptions {
        read(
            private
                .desk
                .classes
                .office
                .look::<ListAppointmentOptions>(4),
        )
    };
    let one = &list().items[0];
    assert_eq!(one.price.map(openmind_core::money::Cents::get), Some(9000));
    assert_eq!((one.currency.as_str(), one.instructors.len()), ("USD", 0));
    let with_bo = BookAppointment {
        instructor_id: Some(id(BO)),
        ..private.asks(NINE)
    };
    let hidden = private.desk.act(EVE, &with_bo);
    assert_eq!(code(hidden), Some(ProblemCode::NotFound));
    let shown = SetInstructor {
        person_id: id(BO),
        ..SetInstructor::example()
    };
    assert!(private.desk.act(ANA, &shown).is_ok());
    assert_eq!(list().items[0].instructors[0].instructor_id, id(BO));
    private.desk.give_pass(EVE, 1);
    assert!(private.desk.act(EVE, &with_bo).is_ok());
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(mine.instructor_id, Some(id::<Person>(BO)));
}

#[test]
fn an_option_that_is_gone_or_only_for_staff_is_not_there_for_clients() {
    let private = Private::open();
    let staff_only = OptionPlan {
        way: Way::StaffOnly,
        ..private.plan.clone()
    };
    assert!(private.change(staff_only).is_ok());
    let refused = private.book(EVE, NINE);
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    let by_staff = private.for_client(EVE, NINE);
    assert!(private.desk.act(CY, &by_staff).is_ok());
    let archive = ArchiveAppointmentOption {
        appointment_option_id: private.option.clone(),
    };
    assert!(private.desk.act(ANA, &archive).is_ok());
    let refused = private.desk.act(CY, &private.for_client(FLO, ELEVEN));
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    // What is booked can still be cancelled.
    let booking = private.desk.bookings(EVE).coming[0].booking_id.clone();
    assert_eq!(
        private.desk.cancel(EVE, &booking).state,
        BookingState::Cancelled
    );
}

#[test]
fn an_option_names_only_what_is_there() {
    let private = Private::open();
    let odd = OptionPlan {
        service_id: private.desk.classes.service.clone(),
        product_id: id(1),
        room_ids: vec![id(99)],
        staff: vec![],
        ..private.plan.clone()
    };
    let fields: Vec<_> = wrong(private.change(odd))
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    let expected = [
        "option.service_id",
        "option.product_id",
        "option.room_ids",
        "option.staff",
    ];
    assert_eq!(fields, expected);
    let short = OptionPlan {
        minutes: 2.into(),
        ..private.plan.clone()
    };
    assert_eq!(wrong(private.change(short))[0].0, "option.minutes");
    let by_desk = CreateAppointmentOption {
        option: private.plan.clone(),
    };
    let refused = private.desk.act(CY, &by_desk);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn hours_are_ones_own_or_the_planners_and_only_for_who_works_there() {
    let private = Private::open();
    let mut hours = every_day("10:00", "00:00");
    hours.push(OpenHours {
        on: OnDays::Only {
            day: FRIDAY.to_owned().into(),
        },
        from: "00:00".into(),
        until: "00:00".into(),
        open: false,
    });
    let set = |person: u8, hours: &[OpenHours]| SetBookableHours {
        studio_id: id(1),
        person_id: id(person),
        hours: hours.to_vec(),
        version: private.told(BO).hours_version,
    };
    assert!(private.desk.act(BO, &set(BO, &hours)).is_ok());
    assert_eq!(private.times(EVE, FRIDAY), Vec::<String>::new());
    let late = private.times(EVE, "2027-01-09");
    assert_eq!(late.last().map(String::as_str), Some("23:00"));
    let asked = format!(
        "studio_id={}&person_id={}",
        id::<StudioKind>(1),
        id::<Person>(BO)
    );
    let office = &private.desk.classes.office;
    let told: BookableHours = read(office.ask::<GetBookableHours>(CY, pairs(&asked)));
    assert_eq!(told.hours.len(), 8);

    let others = private.desk.act(CY, &set(BO, &hours));
    assert_eq!(code(others), Some(ProblemCode::NotAllowed));
    let client = private.desk.act(GUS, &set(GUS, &hours));
    assert_eq!(code(client), Some(ProblemCode::NotFound));
    let mut closed = every_day("10:00", "09:00");
    closed.truncate(1);
    closed[0].open = false;
    let fields: Vec<_> = wrong(private.desk.act(BO, &set(BO, &closed)))
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    assert_eq!(fields, ["hours.open", "hours.until"]);
}

#[test]
fn a_pack_for_any_class_does_not_pay_for_a_private_hour() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    let office = &private.desk.classes.office;
    office
        .studio
        .script("DELETE FROM product_coverage WHERE line = 2");
    let refused = private.book(EVE, NINE);
    assert_eq!(code(refused), Some(ProblemCode::NoUsablePass));
    let class = private.desk.class(FRIDAY, 3);
    assert!(private.desk.book(EVE, &class).is_ok());
}

#[test]
fn a_session_stays_with_its_client_and_is_never_moved_into_the_past() {
    let mut private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.desk.give_pass(FLO, 5);
    let made: BookingMade = read(private.book(EVE, NINE));
    let session_id = private.desk.bookings(EVE).coming[0].session_id.clone();
    let squeezed = BookForClient {
        session_id,
        person_id: id(FLO),
        when_full: WhenFull::AddPlace,
        ..BookForClient::example()
    };
    let refused = private.desk.act(CY, &squeezed);
    assert_eq!(code(refused), Some(ProblemCode::NotFound));
    private.desk.at("2027-01-07T20:00:00Z");
    let back = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id,
        starts_at: "2027-01-06T14:00:00Z".parse().unwrap(),
        instructor_id: None,
        version: None,
    };
    let refused = private.desk.act(CY, &back);
    assert_eq!(code(refused), Some(ProblemCode::BookingClosed));
}

#[test]
fn a_client_moves_what_staff_booked_though_the_instructor_takes_nobody_new() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    private.rules(TimeRules {
        new_clients: NewClients::Closed,
        ..TimeRules::default()
    });
    let made: BookingMade = read(private.desk.act(CY, &private.for_client(EVE, NINE)));
    let moved = private.desk.act(EVE, &to(&made.booking_id, ELEVEN));
    assert!(moved.is_ok());
    let staff_only = OptionPlan {
        way: Way::StaffOnly,
        ..private.plan.clone()
    };
    assert!(private.change(staff_only).is_ok());
    let refused = private.desk.act(EVE, &to(&made.booking_id, NINE));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn what_was_booked_at_the_studio_keeps_a_room_when_it_moves() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    let made: BookingMade = read(private.book(EVE, NINE));
    let studio = &private.desk.classes.office.studio;
    studio.script("UPDATE services SET delivery = 'hybrid'");
    let online = OptionPlan {
        held_at: HeldAt::Online,
        room_ids: Vec::new(),
        ..private.plan.clone()
    };
    assert!(private.change(online).is_ok());
    let moved = private.desk.act(EVE, &to(&made.booking_id, ELEVEN));
    assert!(moved.is_ok());
    let sql = "SELECT room_id FROM sessions WHERE appointment_option_id IS NOT NULL
               AND capacity = 1";
    let rooms = studio
        .store
        .0
        .transact(|tx| tx.rows(sql, &[], |row| row.maybe_text("room_id")));
    assert!(matches!(rooms.as_deref(), Ok([Some(_)])));
}

#[test]
fn a_day_far_away_costs_no_work_and_has_no_times() {
    let private = Private::open();
    assert_eq!(private.free(EVE, "9990-01-01").items, []);
    assert_eq!(private.free(EVE, "2020-01-01").items, []);
}

#[test]
fn an_option_can_go_after_its_service() {
    let private = Private::open();
    let service = ArchiveService {
        service_id: private.plan.service_id.clone(),
    };
    assert!(private.desk.act(ANA, &service).is_ok());
    let option = ArchiveAppointmentOption {
        appointment_option_id: private.option.clone(),
    };
    assert!(private.desk.act(ANA, &option).is_ok());
}

#[test]
fn the_same_time_with_someone_else_is_not_the_same_booking() {
    let private = Private::open();
    let cy = OptionStaff {
        person_id: id(CY),
        own_product_id: None,
    };
    let mut both = OptionPlan {
        room_ids: Vec::new(),
        ..private.plan.clone()
    };
    both.staff.push(cy);
    assert!(private.change(both).is_ok());
    for person in [BO, CY] {
        let shown = SetInstructor {
            person_id: id(person),
            ..SetInstructor::example()
        };
        assert!(private.desk.act(ANA, &shown).is_ok());
    }
    private.desk.give_pass(EVE, 5);
    let with = |person| BookAppointment {
        instructor_id: Some(id(person)),
        ..private.asks(NINE)
    };
    let first: BookingMade = read(private.desk.act(EVE, &with(BO)));
    let again: BookingMade = read(private.desk.act(EVE, &with(BO)));
    assert_eq!(first.booking_id, again.booking_id);
    let all_day = OpenHours {
        on: OnDays::Only {
            day: FRIDAY.to_owned().into(),
        },
        from: "00:00".into(),
        until: "00:00".into(),
        open: true,
    };
    private.hours(CY, vec![all_day]);
    let refused = private.desk.act(EVE, &with(CY));
    assert_eq!(code(refused), Some(ProblemCode::BookedElsewhere));
}

#[test]
fn nobody_undoes_a_change_that_they_have_not_seen() {
    let private = Private::open();
    let seen = private.office_option();
    let mut dearer = seen.option.clone();
    dearer.minutes = 75.into();
    assert!(private.change(dearer).is_ok());
    let old = ChangeAppointmentOption {
        appointment_option_id: seen.appointment_option_id,
        option: seen.option,
        version: seen.version,
    };
    let refused = private.desk.act(ANA, &old);
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(private.office_option().option.minutes, 75.into());

    let seen = private.told(BO);
    private.hours(BO, every_day("10:00", "12:00"));
    let hours = SetBookableHours {
        studio_id: id(1),
        person_id: id(BO),
        hours: seen.hours,
        version: seen.hours_version,
    };
    let refused = private.desk.act(ANA, &hours);
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));

    let mut other = seen.rules;
    other.days_ahead = 10;
    private.rules(other);
    let rules = SetTimeRules {
        studio_id: id(1),
        person_id: id(BO),
        rules: seen.rules,
        version: seen.rules_version,
    };
    let refused = private.desk.act(ANA, &rules);
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(private.told(BO).rules.days_ahead, 10);
}

fn items_as(office: &Office, asked: &str, person: u8) -> Vec<OfficeSession> {
    let schedule: OfficeSchedule = read(office.ask::<GetOfficeSchedule>(person, pairs(asked)));
    schedule.items
}

fn session_client(
    items: &[OfficeSession],
    option: &Id<AppointmentOption>,
) -> Option<SessionClient> {
    let found = items
        .iter()
        .find(|one| one.appointment_option_id.as_ref() == Some(option));
    found.expect("the private session is there").client.clone()
}

fn class_client(items: &[OfficeSession], id: &Id<Session>) -> Option<SessionClient> {
    let found = items.iter().find(|one| one.session_id == *id);
    found.expect("the class is there").client.clone()
}

fn office_seen(office: &Office, asked: &str, actor: &Actor) -> OfficeSchedule {
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(actor)
    };
    read(answer::<GetOfficeSchedule>(
        &office.studio.store,
        &ask,
        pairs(asked),
    ))
}

fn agent_of(office: &Office, scopes: Vec<ApiScope>) -> Actor {
    let Actor::Person { roles, .. } = office.person(ANA) else {
        panic!("a person")
    };
    Actor::Agent {
        person: id(ANA),
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes,
    }
}

fn assert_client_shown(
    items: &[OfficeSession],
    option: &Id<AppointmentOption>,
    class_id: &Id<Session>,
    made: &BookingMade,
) {
    let client = session_client(items, option).expect("the client is shown");
    assert_eq!(client.booking_id, made.booking_id);
    assert_eq!(client.person_id, id::<Person>(EVE));
    let names = (client.given_name.as_str(), client.family_name.as_str());
    assert_eq!(names, ("Eve", "Hill"));
    assert_eq!(class_client(items, class_id), None);
}

#[test]
fn a_private_sessions_client_is_shown_only_to_who_may_see_them() {
    let private = Private::open();
    private.desk.give_pass(EVE, 5);
    let made: BookingMade = read(private.book(EVE, NINE));
    let class_id = private.desk.class(FRIDAY, 5);
    let office = &private.desk.classes.office;
    office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000080000000000000000', 'Ed', 'Jo', 'active', 0, 0);",
    );
    assert!(office.give(ANA, 8, Role::Instructor, Some(1)).is_ok());
    let asked = format!(
        "studio_id={}&from={FRIDAY}&to={FRIDAY}",
        id::<StudioKind>(1)
    );
    for person in [ANA, CY, BO] {
        let items = items_as(office, &asked, person);
        assert_client_shown(&items, &private.option, &class_id, &made);
    }
    let items = items_as(office, &asked, 8);
    assert_eq!(session_client(&items, &private.option), None);
    let actor = agent_of(office, vec![ApiScope::ReadStudio]);
    let schedule = office_seen(office, &asked, &actor);
    assert_eq!(session_client(&schedule.items, &private.option), None);
    let actor = agent_of(office, vec![ApiScope::ReadStudio, ApiScope::ReadPeople]);
    let schedule = office_seen(office, &asked, &actor);
    assert!(session_client(&schedule.items, &private.option).is_some());
    private.desk.cancel(EVE, &made.booking_id);
    let schedule = office_seen(office, &asked, &office.person(ANA));
    assert_eq!(session_client(&schedule.items, &private.option), None);
}

#[test]
fn who_leads_one_private_session_is_not_told_who_has_the_others() {
    let private = Private::open();
    for person in [EVE, FLO] {
        private.desk.give_pass(person, 5);
    }
    let office = &private.desk.classes.office;
    office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000080000000000000000', 'Ed', 'Jo', 'active', 0, 0);",
    );
    assert!(office.give(ANA, 8, Role::Instructor, Some(1)).is_ok());
    let mut plan = private.plan.clone();
    plan.staff.push(OptionStaff {
        person_id: id(8),
        own_product_id: None,
    });
    assert!(private.change(plan).is_ok());
    let eves: BookingMade = read(private.book(EVE, NINE));
    let flos: BookingMade = read(private.book(FLO, ELEVEN));
    let to_ed = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: flos.booking_id.clone(),
        starts_at: ELEVEN.parse().unwrap(),
        instructor_id: Some(id(8)),
        version: None,
    };
    assert!(private.desk.act(ANA, &to_ed).is_ok());
    let asked = format!(
        "studio_id={}&from={FRIDAY}&to={FRIDAY}",
        id::<StudioKind>(1)
    );
    let seen = |person| -> Vec<_> {
        let items = items_as(office, &asked, person).into_iter();
        let clients = items.map(|one| one.client.map(|client| client.booking_id));
        clients.collect()
    };
    let (eves, flos) = (Some(eves.booking_id), Some(flos.booking_id));
    assert_eq!(seen(ANA), [eves.clone(), flos.clone()]);
    assert_eq!(seen(BO), [eves, None]);
    assert_eq!(seen(8), [None, flos]);
}
