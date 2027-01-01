//! What is said before a late cancel is what it does, and who can't change a class.

use openmind_contract::bookings::{GetLateCost, LateCostNow};
use openmind_contract::sales::{DeskPayment, DeskTender, PaySale};
use openmind_contract::schedule::{CreateSession, SessionCreated};
use openmind_contract::services::{CreateService, ServiceCreated};
use openmind_contract::standing::StartStandingTime;
use openmind_core::access::ApiScope;
use openmind_core::appointment::PaidWhen;
use openmind_core::service::ServiceKind;

use super::super::bills::Room;
use super::super::courses::Course;
use super::super::office::{BO, CY, on_website};
use super::super::private::Private;
use super::*;

impl Desk {
    fn desk_says(&self, booking: &Id<Booking>) -> Option<LateCost> {
        let asked = format!(
            "studio_id={}&booking_id={booking}",
            id::<openmind_core::id::Studio>(1)
        );
        let office = &self.classes.office;
        let now: LateCostNow = read(office.ask::<GetLateCost>(CY, pairs(&asked)));
        now.late
    }

    fn pauses(&self) {
        let studio = &self.classes.office.studio;
        studio.script("UPDATE merchants SET state = 'paused';");
    }
}

/// Of a class, and of a standing time, which takes its visit only now.
#[test]
fn what_is_said_before_a_late_cancel_is_what_it_costs() {
    for (late_cancel, fee_for, with_five, with_no_limit) in [
        (
            LateRule::KeepUse,
            FeeFor::NoLimit,
            LateLoss::Visit,
            LateLoss::Visit,
        ),
        (
            LateRule::GiveBack,
            FeeFor::NoLimit,
            LateLoss::Nothing,
            LateLoss::Nothing,
        ),
        (
            LateRule::Fee,
            FeeFor::Everyone,
            LateLoss::Fee,
            LateLoss::Fee,
        ),
        (
            LateRule::Fee,
            FeeFor::NoLimit,
            LateLoss::Visit,
            LateLoss::Fee,
        ),
    ] {
        let is_fee = late_cancel == LateRule::Fee;
        let rules = BookingPolicy {
            late_cancel,
            fee_for,
            late_fee: cents(if is_fee { 1_500 } else { 0 }),
            ..BookingPolicy::default()
        };
        for is_standing in [false, true] {
            let losses = [false, true]
                .map(|has_no_limit| costs_what_it_says(rules, has_no_limit, is_standing));
            assert_eq!(losses, [with_five, with_no_limit], "{rules:?}");
        }
    }
}

fn costs_what_it_says(rules: BookingPolicy, has_no_limit: bool, is_standing: bool) -> LateLoss {
    let (desk, booking) = late_with(rules, has_no_limit, is_standing);
    let told = desk.late_terms(EVE, &booking);
    assert_eq!(desk.desk_says(&booking), told);
    desk.cancel(EVE, &booking);
    assert_eq!(desk.bookings(EVE).coming.remove(0).late, told);
    told.unwrap().loss
}

/// Eve has a place, and it is too late to cancel it for free.
fn late_with(rules: BookingPolicy, has_no_limit: bool, is_standing: bool) -> (Desk, Id<Booking>) {
    let private = Private::open();
    let option = private.option.clone();
    let mut desk = private.desk;
    desk.give_pass(EVE, 5);
    if has_no_limit {
        desk.classes
            .office
            .studio
            .script("UPDATE entitlements SET uses_granted = NULL;");
    }

    assert!(desk.rules(rules).is_ok());
    if is_standing {
        let weekly = StartStandingTime {
            appointment_option_id: option,
            instructor_id: id(BO),
            person_id: id(EVE),
            from: "2027-01-08".to_owned().into(),
            ..StartStandingTime::example()
        };
        assert!(desk.act(CY, &weekly).is_ok());
    } else {
        let friday = desk.class("2027-01-08", 2);
        desk.takes(EVE, &friday);
    }
    let booking = desk.bookings(EVE).coming.remove(0).booking_id;
    assert_eq!(desk.late_terms(EVE, &booking), None, "it is free still");
    assert_eq!(desk.desk_says(&booking), None);
    desk.at(if is_standing {
        "2027-01-08T05:00:00Z"
    } else {
        LATE
    });
    (desk, booking)
}

#[test]
fn a_bill_for_a_late_cancel_is_still_the_price_once_it_is_paid() {
    let mut room = Room::booked(FLO, (PaidWhen::After, None));
    room.private.desk.at("2027-01-08T12:00:00Z");
    let booking = room.booking.clone();
    let price = Some(LateCost {
        loss: LateLoss::Price,
        fee: None,
    });
    let desk = &room.private.desk;
    assert_eq!(desk.late_terms(FLO, &booking), price);
    desk.cancel(FLO, &booking);
    assert_eq!(desk.bookings(FLO).coming[0].late, price);
    let bill = room.bills(FLO).remove(0);
    let pay = PaySale {
        order_id: bill.order_id,
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: bill.total,
        }],
    };
    assert!(room.office().act(ANA, &pay).is_ok());
    assert_eq!(room.private.desk.bookings(FLO).coming[0].late, price);
}

#[test]
fn who_waits_for_the_class_again_still_sees_the_late_cancel() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 3);
    desk.give_pass(FLO, 3);
    let friday = desk.class("2027-01-08", 1);
    let before = desk.takes(EVE, &friday);
    desk.at(LATE);
    desk.cancel(EVE, &before);
    desk.takes(FLO, &friday);
    desk.wait(EVE, &friday);
    let mut states: Vec<_> = desk.coming(EVE).into_iter().map(|one| one.1).collect();
    states.sort();
    assert_eq!(
        states,
        [BookingState::Waitlisted, BookingState::LateCancelled]
    );
}

#[test]
fn nobody_changes_to_a_class_that_the_old_system_still_keeps() {
    let desk = Desk::open();
    desk.give_pass(EVE, 3);
    let workshop = CreateService {
        kind: ServiceKind::Workshop,
        ..CreateService::example()
    };
    let workshop: ServiceCreated = read(desk.act(ANA, &workshop));
    let friday = desk.class("2027-01-08", 2);
    let plan = desk.classes.plan("18:00");
    let other = CreateSession {
        service_id: workshop.service_id,
        ..desk.classes.on("2027-01-09", plan)
    };
    let other: SessionCreated = read(desk.act(ANA, &other));
    let before = desk.takes(EVE, &friday);
    assert_eq!(
        desk.fits(EVE, &before),
        std::slice::from_ref(&other.session_id)
    );
    desk.classes.office.studio.script(
        "INSERT INTO merchant_lines
         VALUES ('mer_00000000010000000000000000', 'workshops', NULL, NULL);",
    );
    assert_eq!(desk.fits(EVE, &before), []);
    assert_eq!(
        desk.changes(EVE, &before, &other.session_id),
        Err(ProblemCode::NotLive)
    );
    assert!(desk.bookings(EVE).coming[0].can_change);
}

#[test]
fn a_paused_studio_offers_no_change() {
    let desk = Desk::open();
    desk.give_pass(EVE, 3);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    desk.pauses();
    assert!(!desk.bookings(EVE).coming[0].can_change);
    assert_eq!(
        desk.changes(EVE, &before, &saturday),
        Err(ProblemCode::NotLive)
    );
}

#[test]
fn staff_need_not_say_that_the_new_class_is_online() {
    let desk = Desk::open();
    desk.give_pass(EVE, 3);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let booking_id = desk.takes(EVE, &friday);
    desk.classes.office.studio.script(
        "UPDATE sessions SET capacity = 0, online_capacity = 5 WHERE local_on = '2027-01-09';",
    );
    let change = ChangeClassForClient {
        booking_id,
        session_id: saturday,
        ..ChangeClassForClient::example()
    };
    assert!(desk.act(ANA, &change).is_ok());
    let now = desk.bookings(EVE).coming.remove(0);
    assert_eq!(now.attendance, openmind_core::booking::Attendance::Online);
}

#[test]
fn a_refused_late_change_leaves_no_fee() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    desk.give_pass(FLO, 1);
    assert!(desk.rules(with_a_fee()).is_ok());
    let [friday, full] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 1));
    let before = desk.takes(EVE, &friday);
    desk.takes(FLO, &full);
    desk.at(LATE);
    assert_eq!(
        desk.changes(EVE, &before, &full),
        Err(ProblemCode::SessionFull)
    );
    let studio = &desk.classes.office.studio;
    assert_eq!(studio.count("SELECT count(*) AS n FROM fees_due"), 0);
    assert_eq!(desk.left(EVE), Some(0));
}

#[test]
fn a_website_says_what_a_late_change_costs_and_leaves_it_to_our_pages() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 2);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    desk.at(LATE);
    let office = &desk.classes.office;
    let (actor, page) = on_website(EVE);
    let ask = Ask {
        now: office.now,
        page: Some(&page),
        ..office.studio.ask(&actor)
    };
    let asked = format!("booking_id={before}&from=2027-01-04&to=2027-01-17");
    let store = &office.studio.store;
    let listed: ClassesToChangeTo =
        read(answer::<ListClassesToChangeTo>(store, &ask, pairs(&asked)));
    assert_eq!(listed.late, Some(visit_lost()));
    assert_eq!(listed.items.len(), 1);
    let on_site = office.act_on_site(EVE, &to(&before, &saturday));
    assert_eq!(code(on_site), Some(ProblemCode::OnOurPagesOnly));
}

#[test]
fn an_agent_changes_the_class_of_its_owner_by_the_same_rules() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 3);
    let [friday, saturday] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 2));
    let before = desk.takes(EVE, &friday);
    let by_agent = |desk: &Desk, change: &ChangeClass, key: &str| {
        let office = &desk.classes.office;
        let agent = Actor::Agent {
            person: id(EVE),
            roles: Vec::new(),
            held_back: Vec::new(),
            grant: id(1),
            scopes: vec![ApiScope::BookForMe],
        };
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(change).unwrap()),
            idempotency_key: Some(key),
        };
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&agent)
        };
        execute::<ChangeClass>(&office.studio.store, &ask, sent)
    };
    let done = by_agent(&desk, &to(&before, &saturday), "press-number-agent-1");
    let changed: ClassChanged = read(done);
    assert_eq!(desk.left(EVE), Some(2));
    desk.at("2027-01-09T15:00:00Z");
    let sunday = desk.class("2027-01-10", 2);
    let late = to(&changed.booking_id, &sunday);
    assert!(by_agent(&desk, &late, "press-number-agent-2").is_ok());
    assert_eq!(desk.left(EVE), Some(1));
}

#[test]
fn who_joined_a_course_keeps_its_classes() {
    let course = Course::open();
    course.joins(EVE);
    let desk = &course.desk;
    let booked = desk.bookings(EVE).coming.remove(0);
    assert!(!booked.can_change);
    let other = desk.class("2027-01-08", 2);
    assert_eq!(
        desk.changes(EVE, &booked.booking_id, &other),
        Err(ProblemCode::NotOpen)
    );
}
