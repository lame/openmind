//! A booked class is changed to another one in one step, and a late cancel says what it cost.

use openmind_contract::bookings::{
    BookForClient, BookSession, BookingCancelled, BookingMade, CancelBooking, ChangeClass,
    ChangeClassForClient, ClassChanged, ClassesToChangeTo, FeeTerms, GetFeeTerms, LateCost,
    LateLoss, ListClassesToChangeTo, Payment, Visit,
};
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, FeeFor, LateRule, WithoutPass};
use openmind_core::id::{Booking, Session};

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::office::ANA;
use super::products::cents;
use super::schedule::{cancel, pairs};
use super::second_factor::read;
use super::*;

mod costs;

/// Too late for a class at six in the evening of the 8th.
const LATE: &str = "2027-01-08T15:00:00Z";

fn to(booking_id: &Id<Booking>, session_id: &Id<Session>) -> ChangeClass {
    ChangeClass {
        booking_id: booking_id.clone(),
        session_id: session_id.clone(),
        ..ChangeClass::example()
    }
}

impl Desk {
    fn takes(&self, person: u8, class: &Id<Session>) -> Id<Booking> {
        read::<BookingMade>(self.book(person, class)).booking_id
    }

    fn changes(
        &self,
        person: u8,
        booking: &Id<Booking>,
        class: &Id<Session>,
    ) -> Result<ClassChanged, ProblemCode> {
        match self.act(person, &to(booking, class)) {
            Ok(answer) => Ok(read(Ok(answer))),
            Err(failed) => Err(failed.problem.code),
        }
    }

    fn can_change_to(&self, person: u8, booking: &Id<Booking>) -> ClassesToChangeTo {
        let asked = format!("booking_id={booking}&from=2027-01-04&to=2027-01-17");
        let office = &self.classes.office;
        read(office.ask::<ListClassesToChangeTo>(person, pairs(&asked)))
    }

    fn fits(&self, person: u8, booking: &Id<Booking>) -> Vec<Id<Session>> {
        let found = self.can_change_to(person, booking).items.into_iter();
        found.map(|one| one.session_id).collect()
    }

    /// Of each that is to come: which class, and how it stands.
    fn coming(&self, person: u8) -> Vec<(Id<Session>, BookingState)> {
        let coming = self.bookings(person).coming.into_iter();
        coming.map(|one| (one.session_id, one.state)).collect()
    }

    fn late_terms(&self, person: u8, booking: &Id<Booking>) -> Option<LateCost> {
        let asked = format!(
            "studio_id={}&booking_id={booking}",
            id::<openmind_core::id::Studio>(1)
        );
        let office = &self.classes.office;
        let terms: FeeTerms = read(office.ask::<GetFeeTerms>(person, pairs(&asked)));
        terms.late
    }
}

fn loss(visit: &Visit) -> Option<LateLoss> {
    visit.late.as_ref().map(|late| late.loss)
}

fn visit_lost() -> LateCost {
    LateCost {
        loss: LateLoss::Visit,
        fee: None,
    }
}

/// A fee of $15 for everyone.
fn with_a_fee() -> BookingPolicy {
    BookingPolicy {
        late_cancel: LateRule::Fee,
        late_fee: cents(1_500),
        fee_for: FeeFor::Everyone,
        ..BookingPolicy::default()
    }
}

#[test]
fn a_change_in_time_costs_nothing_and_needs_no_other_visit() {
    let desk = Desk::open();
    desk.give_pass(EVE, 1);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 1));
    let before = desk.takes(EVE, &friday);
    assert!(desk.bookings(EVE).coming[0].can_change);
    let listed = desk.can_change_to(EVE, &before);
    assert_eq!((listed.late, listed.items.len()), (None, 1));
    assert_eq!(listed.items[0].pass_id, Some(id(EVE)));
    assert_eq!(
        desk.coming(EVE),
        [(friday, BookingState::Booked)],
        "asking changes nothing"
    );

    let changed = desk.changes(EVE, &before, &saturday).unwrap();
    let BookingCancelled { state, .. } = changed.before;
    let returned = changed.before.visit_returned;
    assert_eq!((state, returned), (BookingState::Cancelled, true));
    assert_eq!(desk.left(EVE), Some(0));
    assert_eq!(desk.coming(EVE), [(saturday.clone(), BookingState::Booked)]);
    // Pressed twice, the first press counts.
    assert_eq!(
        desk.changes(EVE, &before, &saturday),
        Err(ProblemCode::NotOpen)
    );
    assert_eq!(desk.coming(EVE).len(), 1);
}

#[test]
fn either_both_happen_or_neither() {
    let desk = Desk::open();
    desk.give_pass(EVE, 3);
    desk.give_pass(FLO, 3);
    let [friday, full] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 1));
    let before = desk.takes(EVE, &friday);
    desk.takes(FLO, &full);
    desk.wait(FLO, &friday);
    let events = "SELECT count(*) AS n FROM events";
    let studio = &desk.classes.office.studio;
    let count = studio.count(events);
    assert_eq!(
        desk.changes(EVE, &before, &full),
        Err(ProblemCode::SessionFull)
    );
    assert_eq!(studio.count(events), count);
    assert_eq!(desk.coming(EVE), [(friday.clone(), BookingState::Booked)]);
    assert_eq!(desk.left(EVE), Some(2));
    let of_flo = [
        (friday, BookingState::Waitlisted),
        (full, BookingState::Booked),
    ];
    assert_eq!(desk.coming(FLO), of_flo, "nobody moved up");
    assert_eq!(desk.fits(EVE, &before), []);
}

#[test]
fn the_first_in_line_gets_the_place_that_was_given_up() {
    let desk = Desk::open();
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 3);
    }
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 1));
    let before = desk.takes(EVE, &friday);
    desk.wait(FLO, &friday);
    desk.wait(GUS, &friday);
    assert!(desk.changes(EVE, &before, &saturday).is_ok());
    assert_eq!(desk.state(FLO), Some(BookingState::Booked));
    assert_eq!(desk.state(GUS), Some(BookingState::Waitlisted));
}

#[test]
fn a_late_change_costs_what_a_late_cancel_costs_and_says_so_before() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 2);
    let [friday, saturday, sunday] =
        ["2027-01-08", "2027-01-09", "2027-01-10"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    desk.at(LATE);
    assert_eq!(desk.late_terms(EVE, &before), Some(visit_lost()));
    assert_eq!(desk.can_change_to(EVE, &before).late, Some(visit_lost()));
    // No website can cost someone a visit.
    let on_site = desk
        .classes
        .office
        .act_on_site(EVE, &to(&before, &saturday));
    assert_eq!(code(on_site), Some(ProblemCode::OnOurPagesOnly));

    let changed = desk.changes(EVE, &before, &saturday).unwrap();
    assert_eq!(changed.before.state, BookingState::LateCancelled);
    assert_eq!(desk.left(EVE), Some(0));
    let coming = desk.bookings(EVE).coming;
    assert_eq!(
        [loss(&coming[0]), loss(&coming[1])],
        [Some(LateLoss::Visit), None]
    );

    // Early enough for the next, so that costs nothing, and there is no visit for a third.
    desk.at("2027-01-09T02:00:00Z");
    assert!(desk.changes(EVE, &changed.booking_id, &sunday).is_ok());
    assert_eq!(desk.left(EVE), Some(0));
}

#[test]
fn a_late_change_without_a_visit_left_is_refused() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    desk.at(LATE);
    assert_eq!(desk.fits(EVE, &before), []);
    assert_eq!(
        desk.changes(EVE, &before, &saturday),
        Err(ProblemCode::NoUsablePass)
    );
    assert_eq!(desk.coming(EVE), [(friday, BookingState::Booked)]);
}

#[test]
fn a_fee_is_told_before_and_stays_with_the_class_that_was_given_up() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    assert!(desk.rules(with_a_fee()).is_ok());
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    desk.at(LATE);
    let told = desk.can_change_to(EVE, &before).late.unwrap();
    assert_eq!(told.loss, LateLoss::Fee);
    assert_eq!(told.fee.as_ref().unwrap().amount, cents(1_500));
    assert_eq!(desk.late_terms(EVE, &before), Some(told.clone()));
    // The fee is instead of the visit, so the only visit pays for the other class.
    let changed = desk.changes(EVE, &before, &saturday).unwrap();
    assert_eq!(changed.before.fee, Some(cents(1_500)));
    let visit = desk.bookings(EVE).coming.remove(0);
    assert_eq!((visit.session_id, visit.late), (friday, Some(told)));
}

#[test]
fn a_late_cancel_stays_in_both_lists_until_they_have_the_place_again() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 2);
    let friday = desk.class("2027-01-08", 2);
    let before = desk.takes(EVE, &friday);
    desk.at(LATE);
    desk.cancel(EVE, &before);
    let mine = desk.bookings(EVE).coming;
    assert_eq!(
        (mine.len(), mine[0].state),
        (1, BookingState::LateCancelled)
    );
    assert_eq!(
        (loss(&mine[0]), mine[0].can_change),
        (Some(LateLoss::Visit), false)
    );
    let asked = format!("person_id={}", id::<openmind_core::id::Person>(EVE));
    let office = &desk.classes.office;
    let staff: openmind_contract::bookings::Bookings =
        read(office.ask::<openmind_contract::bookings::ListClientBookings>(ANA, pairs(&asked)));
    assert_eq!(staff.coming, mine);
    desk.takes(EVE, &friday);
    assert_eq!(desk.coming(EVE), [(friday.clone(), BookingState::Booked)]);

    // If the studio calls it off, nothing is lost any more.
    let again = desk.bookings(EVE).coming.remove(0).booking_id;
    desk.cancel(EVE, &again);
    assert!(desk.act(ANA, &cancel(friday)).is_ok());
    let off = desk.bookings(EVE).coming.remove(0);
    assert!(off.session_cancelled);
    assert_eq!(loss(&off), Some(LateLoss::Nothing));
}

#[test]
fn who_pays_at_the_desk_still_does_and_a_pass_is_not_swapped_for_that() {
    let desk = Desk::open();
    let at_desk = BookingPolicy {
        without_pass: WithoutPass::AtDesk,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(at_desk).is_ok());
    let [friday, saturday, february] =
        ["2027-01-08", "2027-01-09", "2027-02-03"].map(|day| desk.class(day, 2));
    let open = desk.takes(FLO, &friday);
    assert!(desk.changes(FLO, &open, &saturday).is_ok());
    assert_eq!(desk.bookings(FLO).coming[0].payment, Payment::Open);
    // The pass ends in January.
    desk.give_pass(EVE, 3);
    let paid = desk.takes(EVE, &friday);
    assert_eq!(
        desk.changes(EVE, &paid, &february),
        Err(ProblemCode::NoUsablePass)
    );
}

#[test]
fn another_pass_pays_where_the_first_one_is_over() {
    let desk = Desk::open();
    desk.give_pass(EVE, 3);
    desk.classes.office.studio.script(
        "INSERT INTO entitlements
         VALUES ('pas_00000000090000000000000000', 'per_00000000050000000000000000',
           'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
           'order', NULL, 3, 3000, '2027-02-01', '2027-02-28', 'active', 1);",
    );
    let [friday, february] = ["2027-01-08", "2027-02-03"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    assert!(desk.changes(EVE, &before, &february).is_ok());
    let mut left: Vec<_> = desk.passes(EVE).iter().map(|pass| pass.left).collect();
    left.sort();
    assert_eq!(left, [Some(2), Some(3)]);
}

#[test]
fn only_a_class_that_they_have_a_place_in_is_changed_to_one_they_do_not() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    let [friday, saturday, sunday] =
        ["2027-01-08", "2027-01-09", "2027-01-10"].map(|day| desk.class(day, 1));
    let before = desk.takes(EVE, &friday);
    let other = desk.takes(EVE, &saturday);
    assert_eq!(desk.fits(EVE, &before), std::slice::from_ref(&sunday));
    for (person, booking, class, why) in [
        (EVE, &before, &friday, ProblemCode::DoesNotFit),
        (EVE, &before, &saturday, ProblemCode::BookedElsewhere),
        (FLO, &before, &sunday, ProblemCode::NotFound),
        (EVE, &id(99), &sunday, ProblemCode::NotFound),
    ] {
        assert_eq!(desk.changes(person, booking, class), Err(why));
    }
    let waiting = desk.wait(FLO, &friday).booking_id;
    assert_eq!(
        desk.changes(FLO, &waiting, &sunday),
        Err(ProblemCode::NotOpen)
    );
    assert!(!desk.bookings(FLO).coming[0].can_change);
    let booking_id = other;
    assert!(desk.act(EVE, &CancelBooking { booking_id }).is_ok());
}

#[test]
fn two_classes_at_the_same_time_can_be_swapped() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    let friday = desk.class("2027-01-08", 2);
    let mut plan = desk.classes.plan("18:30");
    (plan.room_id, plan.instructor_id) = (None, None);
    let other: openmind_contract::schedule::SessionCreated =
        read(desk.act(ANA, &desk.classes.on("2027-01-08", plan)));
    let before = desk.takes(EVE, &friday);
    let fits = desk.fits(EVE, &before);
    assert_eq!(fits, std::slice::from_ref(&other.session_id));
    assert!(desk.changes(EVE, &before, &other.session_id).is_ok());
}

#[test]
fn staff_change_it_by_the_rules_or_without_any_cost() {
    for (forgive, left) in [(false, 1), (true, 2)] {
        let mut desk = Desk::open();
        desk.give_pass(EVE, 3);
        let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
        let before = desk.takes(EVE, &friday);
        desk.at(LATE);
        let change = ChangeClassForClient {
            booking_id: before,
            session_id: saturday,
            forgive,
            ..ChangeClassForClient::example()
        };
        let by_a_client = desk.act(FLO, &change);
        assert_eq!(code(by_a_client), Some(ProblemCode::NotAllowed));
        assert!(desk.act(ANA, &change).is_ok());
        assert_eq!(desk.left(EVE), Some(left));
    }
}

#[test]
fn staff_move_someone_who_pays_at_the_desk_where_clients_cannot_book_so() {
    let desk = Desk::open();
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let for_eve = BookForClient {
        session_id: friday,
        person_id: id(EVE),
        ..BookForClient::example()
    };
    let made: BookingMade = read(desk.act(ANA, &for_eve));
    let change = ChangeClassForClient {
        booking_id: made.booking_id,
        session_id: saturday,
        ..ChangeClassForClient::example()
    };
    assert!(desk.act(ANA, &change).is_ok());
    assert_eq!(desk.bookings(EVE).coming[0].payment, Payment::Open);
}

#[test]
fn a_guardian_changes_the_class_of_a_child() {
    let desk = Desk::open();
    desk.give_pass(GUS, 2);
    super::about::look_after(&desk);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let for_gus = BookSession {
        person_id: Some(id(GUS)),
        ..booking(&friday)
    };
    let made: BookingMade = read(desk.act(EVE, &for_gus));
    assert!(desk.changes(EVE, &made.booking_id, &saturday).is_ok());
    assert_eq!(desk.coming(GUS), [(saturday, BookingState::Booked)]);
}
