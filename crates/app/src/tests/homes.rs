//! The instructor travels: the way is in their calendar, and hardly anyone sees the address.

use openmind_contract::appointments::{
    BookAppointment, BookAppointmentForClient, FreeTimes, ListFreeTimes, MoveAppointment,
    OptionPlan,
};
use openmind_contract::bookings::{BookingMade, CheckIn};
use openmind_contract::homes::{
    AddClientPlace, AddMyPlace, Address, ClientPlaces, GetVisitAddress, ListClientPlaces,
    ListMyPlaces, MyPlaces, PlaceAdded, RemoveClientPlace, RemoveMyPlace, SetTravelTime,
    TravelTimeSet, VisitAddress,
};
use openmind_contract::people::SetGuardian;
use openmind_contract::requests::{
    AcceptOffer, AnswerRequest, AppointmentRequested, ListMyRequests, RequestAnswer,
    RequestAppointment, Requests,
};
use openmind_contract::standing::{StandingTimeStarted, StartStandingTime};
use openmind_core::appointment::HeldAt;
use openmind_core::booking::BookingState;
use openmind_core::id::{Booking, ClientPlace, Person, Session, Studio as StudioKind};
use openmind_core::schedule::SessionState;
use openmind_core::secret::Secret;

use super::booking::{EVE, FLO, GUS};
use super::office::{ANA, BO, CY, wrong};
use super::private::{ELEVEN, FRIDAY, NINE, Private};
use super::schedule::{cancel, pairs};
use super::second_factor::read;
use super::*;

const STREET: &str = "7 Made Up Lane\nThe red door";

/// Private sessions are now held at the client's place.
pub fn at_home() -> Private {
    let private = Private::open();
    let option = OptionPlan {
        held_at: HeldAt::Client,
        room_ids: Vec::new(),
        ..private.plan.clone()
    };
    let changed = private.change(option.clone());
    assert!(changed.is_ok(), "{changed:?}");
    private.desk.give_pass(EVE, 5);
    private.desk.give_pass(FLO, 5);
    Private {
        plan: option,
        ..private
    }
}

fn address() -> Address {
    Address(Secret::new(STREET.to_owned()))
}

impl Private {
    /// Half an hour away.
    pub fn home_of(&self, person: u8) -> Id<ClientPlace> {
        let add = AddClientPlace {
            studio_id: id(1),
            person_id: id(person),
            label: "Home".into(),
            address: address(),
            travel_minutes: 30.into(),
        };
        let added: PlaceAdded = read(self.desk.act(CY, &add));
        added.client_place_id
    }

    pub fn visits(&self, person: u8, starts_at: &str, home: &Id<ClientPlace>) -> Outcome {
        let book = BookAppointment {
            client_place_id: Some(home.clone()),
            ..self.asks(starts_at)
        };
        self.desk.act(person, &book)
    }

    fn times_at(&self, person: u8, home: &Id<ClientPlace>) -> Vec<String> {
        let (studio, option) = (id::<StudioKind>(1), &self.option);
        let asked = format!(
            "studio_id={studio}&appointment_option_id={option}&from={FRIDAY}&to={FRIDAY}\
             &client_place_id={home}"
        );
        let office = &self.desk.classes.office;
        let found: FreeTimes = read(office.ask::<ListFreeTimes>(person, pairs(&asked)));
        found.items.into_iter().map(|one| one.when.time).collect()
    }

    fn address_of(&self, person: u8, session: &Id<Session>) -> Outcome {
        let asked = format!("studio_id={}&session_id={session}", id::<StudioKind>(1));
        let office = &self.desk.classes.office;
        office.ask::<GetVisitAddress>(person, pairs(&asked))
    }

    /// The jobs run, and Bo sees them come in.
    fn comes(&mut self, now: &str, booking_id: Id<Booking>) {
        self.desk.at(now);
        self.desk.classes.work();
        let came = CheckIn {
            studio_id: id(1),
            booking_id,
        };
        assert!(self.desk.act(BO, &came).is_ok());
    }

    fn my_places(&self, person: u8) -> MyPlaces {
        read(self.desk.classes.office.look::<ListMyPlaces>(person))
    }
}

#[test]
fn the_way_there_and_back_is_in_the_calendar() {
    let private = at_home();
    let (eve, flo) = (private.home_of(EVE), private.home_of(FLO));
    assert!(private.visits(EVE, NINE, &eve).is_ok());
    // Till ten, a quarter to clear away, half an hour back, and half an hour to the next.
    assert_eq!(private.times_at(FLO, &flo), ["11:30", "12:00"]);
    assert!(private.visits(FLO, ELEVEN, &flo).is_err());
    let staff = BookAppointmentForClient {
        client_place_id: Some(flo.clone()),
        ..private.for_client(FLO, ELEVEN)
    };
    let staff = private.desk.act(CY, &staff);
    assert_eq!(code(staff), Some(ProblemCode::InstructorTaken));
    // A class of the same instructor waits for the way back too.
    let classes = &private.desk.classes;
    let class = private
        .desk
        .act(ANA, &classes.on(FRIDAY, classes.plan("10:30")));
    assert_eq!(code(class), Some(ProblemCode::InstructorTaken));
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(mine.client_place_id, Some(eve));
}

#[test]
fn a_place_is_needed_at_home_and_only_there_and_only_ones_own() {
    let private = at_home();
    let flo = private.home_of(FLO);
    let field = |outcome| wrong(outcome)[0].0.clone();
    assert_eq!(field(private.book(EVE, NINE)), "client_place_id");
    assert_eq!(field(private.visits(EVE, NINE, &flo)), "client_place_id");
    let request = RequestAppointment {
        appointment_option_id: private.option.clone(),
        client_place_id: Some(flo.clone()),
        ..RequestAppointment::example()
    };
    assert_eq!(field(private.desk.act(EVE, &request)), "client_place_id");
    let studio = Private::open();
    studio.desk.give_pass(FLO, 5);
    let flo = studio.home_of(FLO);
    assert_eq!(field(studio.visits(FLO, NINE, &flo)), "client_place_id");
}

#[test]
fn the_address_is_sealed_and_only_who_goes_there_reads_it() {
    let mut private = at_home();
    let home = private.home_of(EVE);
    assert!(private.visits(EVE, NINE, &home).is_ok());
    let session = private.desk.bookings(EVE).coming[0].session_id.clone();
    let seen: VisitAddress = read(private.address_of(BO, &session));
    assert_eq!(seen.address, address());
    assert!(private.address_of(CY, &session).is_ok());
    let client = private.address_of(FLO, &session);
    assert_eq!(code(client), Some(ProblemCode::NotAllowed));
    let stored = "SELECT count(*) AS n FROM client_places WHERE address_sealed LIKE '%Made Up%'";
    assert_eq!(private.desk.classes.office.studio.count(stored), 0);
    // No list has it, for staff or for clients.
    let asked = format!(
        "studio_id={}&person_id={}",
        id::<StudioKind>(1),
        id::<Person>(EVE)
    );
    let office = &private.desk.classes.office;
    let listed: ClientPlaces = read(office.ask::<ListClientPlaces>(BO, pairs(&asked)));
    assert_eq!(listed.items[0].travel_minutes, 30);
    for text in [
        format!("{listed:?}"),
        format!("{:?}", private.desk.classes.all(FRIDAY, FRIDAY)),
        format!("{:?}", private.desk.bookings(EVE)),
        format!("{seen:?}"),
    ] {
        assert!(!text.contains("Made Up"), "{text}");
    }
    // A day after it, nobody needs it any more.
    private.desk.at("2027-01-09T15:00:01Z");
    assert_eq!(
        code(private.address_of(BO, &session)),
        Some(ProblemCode::NotOpen)
    );
}

#[test]
fn an_instructor_does_not_read_the_address_of_a_colleagues_visit() {
    let private = at_home();
    let home = private.home_of(EVE);
    assert!(private.visits(EVE, NINE, &home).is_ok());
    let session = private.desk.bookings(EVE).coming[0].session_id.clone();
    private
        .desk
        .classes
        .office
        .studio
        .script("UPDATE session_staff SET person_id = 'per_00000000010000000000000000';");
    let refused = private.address_of(BO, &session);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_cancelled_visit_shows_no_address() {
    let private = at_home();
    let home = private.home_of(EVE);
    assert!(private.visits(EVE, NINE, &home).is_ok());
    let session = private.desk.bookings(EVE).coming[0].session_id.clone();
    assert!(private.desk.act(ANA, &cancel(session.clone())).is_ok());
    let gone = private.address_of(BO, &session);
    assert_eq!(code(gone), Some(ProblemCode::NotOpen));
}

#[test]
fn a_client_keeps_and_removes_their_own_places() {
    let private = at_home();
    let add = AddMyPlace {
        address: address(),
        ..AddMyPlace::example()
    };
    let added: PlaceAdded = read(private.desk.act(EVE, &add));
    let home = added.client_place_id;
    assert_eq!(private.my_places(EVE).items[0].address, address());
    assert_eq!(private.my_places(FLO).items, []);
    let remove = RemoveMyPlace {
        client_place_id: home.clone(),
    };
    let stranger = private.desk.act(FLO, &remove);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    let made: BookingMade = read(private.visits(EVE, NINE, &home));
    let booked = private.desk.act(EVE, &remove);
    assert_eq!(code(booked), Some(ProblemCode::InUse));
    private.desk.cancel(EVE, &made.booking_id);
    assert!(private.desk.act(EVE, &remove).is_ok());
    assert_eq!(private.my_places(EVE).items, []);
    let left = "SELECT count(*) AS n FROM client_places WHERE address_sealed <> ''";
    assert_eq!(private.desk.classes.office.studio.count(left), 0);
    let empty = AddMyPlace {
        address: Address(Secret::new("  ".to_owned())),
        ..AddMyPlace::example()
    };
    assert_eq!(wrong(private.desk.act(EVE, &empty))[0].0, "address");
}

#[test]
fn a_guardian_keeps_the_place_of_a_child() {
    let private = at_home();
    let guardian = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        ..SetGuardian::example()
    };
    assert!(private.desk.act(ANA, &guardian).is_ok());
    let add = AddMyPlace {
        person_id: Some(id(GUS)),
        ..AddMyPlace::example()
    };
    let added: PlaceAdded = read(private.desk.act(EVE, &add));
    private.desk.give_pass(GUS, 1);
    let book = BookAppointment {
        person_id: Some(id(GUS)),
        client_place_id: Some(added.client_place_id),
        ..private.asks(NINE)
    };
    assert!(private.desk.act(EVE, &book).is_ok());
    let stranger = private.desk.act(FLO, &add);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
}

#[test]
fn moving_a_visit_keeps_its_place_and_a_new_way_counts_from_then() {
    let private = at_home();
    let home = private.home_of(EVE);
    let made: BookingMade = read(private.visits(EVE, NINE, &home));
    let far = SetTravelTime {
        studio_id: id(1),
        client_place_id: home.clone(),
        travel_minutes: 60.into(),
    };
    assert!(private.desk.act(BO, &far).is_ok());
    let flo = private.home_of(FLO);
    assert_eq!(private.times_at(FLO, &flo), ["11:30", "12:00"]);
    let later = MoveAppointment {
        booking_id: made.booking_id,
        starts_at: "2027-01-08T14:30:00Z".parse().unwrap(),
        instructor_id: None,
    };
    assert!(private.desk.act(EVE, &later).is_ok());
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(
        (&mine.when.time[..], &mine.client_place_id),
        ("09:30", &Some(home))
    );
    // Till half past ten, a quarter, an hour back and half an hour to Flo.
    assert_eq!(private.times_at(FLO, &flo), Vec::<String>::new());
}

#[test]
fn a_standing_time_at_home_keeps_the_way_free_for_months() {
    let private = at_home();
    let (eve, flo) = (private.home_of(EVE), private.home_of(FLO));
    let start = StartStandingTime {
        appointment_option_id: private.option.clone(),
        instructor_id: id(BO),
        person_id: id(EVE),
        from: FRIDAY.to_owned().into(),
        time: "09:00".into(),
        client_place_id: Some(eve.clone()),
        ..StartStandingTime::example()
    };
    let started: StandingTimeStarted = read(private.desk.act(CY, &start));
    assert_eq!((started.sessions, started.not_free), (4, vec![]));
    let classes = &private.desk.classes;
    let class = |time| {
        let plan = openmind_contract::schedule::Plan {
            room_id: None,
            ..classes.plan(time)
        };
        private.desk.act(ANA, &classes.on("2027-04-02", plan))
    };
    assert_eq!(code(class("10:30")), Some(ProblemCode::InstructorTaken));
    assert!(class("10:45").is_ok());
    assert_eq!(private.times_at(FLO, &flo), ["11:30", "12:00"]);
    // The option cannot leave the standing time without a place.
    let studio = OptionPlan {
        held_at: HeldAt::Studio,
        ..private.plan.clone()
    };
    assert_eq!(code(private.change(studio)), Some(ProblemCode::InUse));
    let remove = RemoveMyPlace {
        client_place_id: eve,
    };
    assert_eq!(
        code(private.desk.act(EVE, &remove)),
        Some(ProblemCode::InUse)
    );
}

#[test]
fn no_program_ever_gets_an_address() {
    for facts in [
        AddMyPlace::FACTS,
        ListMyPlaces::FACTS,
        AddClientPlace::FACTS,
        GetVisitAddress::FACTS,
    ] {
        assert_eq!(facts.scope, None, "{}", facts.name);
    }
}

#[test]
fn an_offer_for_a_visit_keeps_the_way_free_too() {
    let private = at_home();
    let (eve, flo) = (private.home_of(EVE), private.home_of(FLO));
    let ask = RequestAppointment {
        appointment_option_id: private.option.clone(),
        times: vec![NINE.parse().unwrap()],
        client_place_id: Some(eve.clone()),
        ..RequestAppointment::example()
    };
    let asked: AppointmentRequested = read(private.desk.act(EVE, &ask));
    let answer = AnswerRequest {
        studio_id: id(1),
        request_id: asked.request_id.clone(),
        answer: RequestAnswer::Offer {
            starts_at: NINE.parse().unwrap(),
            instructor_id: id(BO),
        },
        note: String::new().into(),
    };
    assert!(private.desk.act(CY, &answer).is_ok());
    assert_eq!(private.times_at(FLO, &flo), ["11:30", "12:00"]);
    let remove = RemoveMyPlace {
        client_place_id: eve.clone(),
    };
    let held = private.desk.act(EVE, &remove);
    assert_eq!(code(held), Some(ProblemCode::InUse));
    let accept = AcceptOffer {
        request_id: asked.request_id,
        version: 2,
        pass_id: None,
    };
    let accepted = private.desk.act(EVE, &accept);
    assert!(accepted.is_ok(), "{accepted:?}");
    let mine = &private.desk.bookings(EVE).coming[0];
    assert_eq!(mine.client_place_id, Some(eve));
}

/// Eve every Monday, Flo moves from Monday to Tuesday, and of Gus's two one is cancelled. Answers with
/// the one that Flo has.
fn book_the_week(private: &Private, monday: &str) -> Id<Booking> {
    let weekly = StartStandingTime {
        appointment_option_id: private.option.clone(),
        instructor_id: id(BO),
        person_id: id(EVE),
        from: monday.to_owned().into(),
        time: "09:00".into(),
        ..StartStandingTime::example()
    };
    assert!(private.desk.act(BO, &weekly).is_ok());
    let flo: BookingMade = read(private.book(FLO, "2027-01-11T16:00:00Z"));
    let gus: BookingMade = read(private.book(GUS, "2027-01-13T15:00:00Z"));
    assert!(private.book(GUS, "2027-01-14T15:00:00Z").is_ok());
    assert_eq!(
        code(private.book(EVE, "2027-01-13T15:00:00Z")),
        Some(ProblemCode::TimeTaken)
    );
    let to_tuesday = MoveAppointment {
        booking_id: flo.booking_id.clone(),
        starts_at: "2027-01-12T16:00:00Z".parse().unwrap(),
        instructor_id: None,
    };
    assert!(private.desk.act(FLO, &to_tuesday).is_ok());
    assert!(private.desk.cancel(GUS, &gus.booking_id).visit_returned);
    flo.booking_id
}

/// Nobody ever plans a class here. The week has clients at the studio and at home, one who comes
/// every week, one who moves, one who cancels and one who does not come.
#[test]
fn a_business_with_only_private_sessions_runs_a_week() {
    let mut private = Private::open();
    for person in [EVE, FLO, GUS] {
        private.desk.give_pass(person, 5);
    }
    let monday = "2027-01-11";
    private.desk.at("2027-01-10T15:00:00Z");
    let flo = book_the_week(&private, monday);
    // The week goes by. Eve and Flo come, Gus does not.
    let eve = private.desk.bookings(EVE).coming[0].booking_id.clone();
    private.comes("2027-01-11T14:00:00Z", eve);
    private.comes("2027-01-12T16:00:00Z", flo);
    private.desk.at("2027-01-16T15:00:00Z");
    private.desk.classes.work();
    let left = [EVE, FLO, GUS].map(|person| private.desk.left(person));
    assert_eq!(left, [Some(4), Some(4), Some(4)]);
    let gus = &private.desk.bookings(GUS).past;
    assert_eq!(gus[0].state, BookingState::NoShow);
    let week = private.desk.classes.all(monday, "2027-01-17");
    let held = week
        .iter()
        .filter(|one| one.state == SessionState::Finished);
    assert_eq!(held.count(), 3);
    assert_eq!(private.desk.classes.public("").items, []);
}

impl Private {
    fn asks_at(&self, home: Option<&Id<ClientPlace>>) -> Outcome {
        let ask = RequestAppointment {
            appointment_option_id: self.option.clone(),
            times: vec![NINE.parse().unwrap()],
            client_place_id: home.cloned(),
            ..RequestAppointment::example()
        };
        self.desk.act(EVE, &ask)
    }

    fn offers(&self, asked: &AppointmentRequested) -> Outcome {
        let answer = AnswerRequest {
            studio_id: id(1),
            request_id: asked.request_id.clone(),
            answer: RequestAnswer::Offer {
                starts_at: NINE.parse().unwrap(),
                instructor_id: id(BO),
            },
            note: String::new().into(),
        };
        self.desk.act(CY, &answer)
    }

    fn way(&self, who: u8, home: &Id<ClientPlace>, travel_minutes: u16) -> Outcome {
        let way = SetTravelTime {
            studio_id: id(1),
            client_place_id: home.clone(),
            travel_minutes: travel_minutes.into(),
        };
        self.desk.act(who, &way)
    }

    fn requested_home(&self) -> Option<Id<ClientPlace>> {
        let mine: Requests = read(self.desk.classes.office.look::<ListMyRequests>(EVE));
        mine.items[0].client_place_id.clone()
    }
}

#[test]
fn a_visit_at_home_is_booked_on_our_own_pages_only() {
    let private = at_home();
    let home = private.home_of(EVE);
    let elsewhere = |outcome| assert_eq!(code(outcome), Some(ProblemCode::OnOurPagesOnly));
    let office = &private.desk.classes.office;
    let book = BookAppointment {
        client_place_id: Some(home.clone()),
        ..private.asks(NINE)
    };
    elsewhere(office.act_on_site(EVE, &book));
    let asked: AppointmentRequested = read(private.asks_at(Some(&home)));
    let ask = RequestAppointment {
        appointment_option_id: private.option.clone(),
        client_place_id: None,
        ..RequestAppointment::example()
    };
    elsewhere(office.act_on_site(EVE, &ask));
    assert!(private.offers(&asked).is_ok());
    let accept = AcceptOffer {
        request_id: asked.request_id,
        version: 2,
        pass_id: None,
    };
    elsewhere(office.act_on_site(EVE, &accept));
    let made: BookingMade = read(private.desk.act(EVE, &accept));
    let move_it = MoveAppointment {
        booking_id: made.booking_id,
        ..MoveAppointment::example()
    };
    elsewhere(office.act_on_site(EVE, &move_it));
}

#[test]
fn asking_or_booking_again_for_another_place_is_not_the_same_thing() {
    let private = at_home();
    let (home, work) = (private.home_of(EVE), private.home_of(EVE));
    assert!(private.asks_at(Some(&home)).is_ok());
    assert!(private.asks_at(Some(&work)).is_ok());
    assert_eq!(private.requested_home(), Some(work.clone()));
    assert!(private.visits(EVE, NINE, &home).is_ok());
    assert!(private.visits(EVE, NINE, &home).is_ok());
    let other = private.visits(EVE, NINE, &work);
    assert_eq!(code(other), Some(ProblemCode::TimeTaken));
}

#[test]
fn a_request_from_before_the_option_moved_is_asked_again() {
    let private = Private::open();
    let asked: AppointmentRequested = read(private.asks_at(None));
    let home = OptionPlan {
        held_at: HeldAt::Client,
        room_ids: Vec::new(),
        ..private.plan.clone()
    };
    assert!(private.change(home).is_ok());
    let offer = private.offers(&asked);
    assert_eq!(code(offer), Some(ProblemCode::NotOpen));
    let home = private.home_of(EVE);
    let asked: AppointmentRequested = read(private.asks_at(Some(&home)));
    assert!(private.offers(&asked).is_ok());
    // The way stays as it was offered.
    let longer = private.way(CY, &home, 60);
    assert_eq!(code(longer), Some(ProblemCode::InUse));
}

#[test]
fn an_instructor_handles_the_places_of_their_own_clients() {
    let private = at_home();
    let home = private.home_of(EVE);
    let list = |who| {
        let (studio, eve) = (id::<StudioKind>(1), id::<Person>(EVE));
        let asked = format!("studio_id={studio}&person_id={eve}");
        let office = &private.desk.classes.office;
        office.ask::<ListClientPlaces>(who, pairs(&asked))
    };
    assert_eq!(code(list(BO)), Some(ProblemCode::NotFound));
    let stranger = private.way(BO, &home, 5);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    assert!(list(CY).is_ok());
    assert!(private.visits(EVE, NINE, &home).is_ok());
    assert!(list(BO).is_ok());
    assert!(private.way(BO, &home, 5).is_ok());
}

#[test]
fn a_longer_way_tells_on_which_days_it_no_longer_fits() {
    let private = at_home();
    let home = private.home_of(EVE);
    let start = StartStandingTime {
        appointment_option_id: private.option.clone(),
        instructor_id: id(BO),
        person_id: id(EVE),
        from: FRIDAY.to_owned().into(),
        time: "09:00".into(),
        client_place_id: Some(home.clone()),
        ..StartStandingTime::example()
    };
    assert!(private.desk.act(CY, &start).is_ok());
    private.desk.classes.planned("2027-02-12", "10:45");
    let same: TravelTimeSet = read(private.way(CY, &home, 30));
    assert_eq!(same.not_free, vec![]);
    let longer: TravelTimeSet = read(private.way(CY, &home, 60));
    let days: Vec<_> = longer.not_free.iter().map(ToString::to_string).collect();
    assert_eq!(days, ["2027-02-12"]);
}

#[test]
fn a_new_place_has_the_longest_way_that_is_known() {
    let private = at_home();
    let home = private.home_of(EVE);
    let remove = RemoveClientPlace {
        studio_id: id(1),
        client_place_id: home,
    };
    let instructor = private.desk.act(BO, &remove);
    assert_eq!(code(instructor), Some(ProblemCode::NotAllowed));
    assert!(private.desk.act(CY, &remove).is_ok());
    let add = AddMyPlace::example();
    let added: PlaceAdded = read(private.desk.act(EVE, &add));
    assert!(private.visits(EVE, NINE, &added.client_place_id).is_ok());
    let flo = private.home_of(FLO);
    assert_eq!(private.times_at(FLO, &flo), ["11:30", "12:00"]);
}
