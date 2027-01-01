//! Visits and passes that are over stay so after a restore.

use super::*;

impl Desk {
    fn goes_back_to(&self, copy: &super::super::restore::Copy) {
        let office = &self.classes.office;
        office.studio.put_back(copy, office.now);
    }

    fn copy(&self) -> super::super::restore::Copy {
        let office = &self.classes.office;
        office.studio.copy(office.now)
    }
}

/// Eve came to one class, cancelled another, and has a place in a third. The copy has none of them.
#[test]
fn a_visit_that_took_place_is_used_and_one_to_come_is_not() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 10);
    let copy = desk.copy();
    desk.booking(EVE, "2027-01-08");
    let other = desk.booking(EVE, "2027-01-09");
    desk.cancel(EVE, &other);
    desk.booking(EVE, "2027-01-20");
    desk.at("2027-01-12T14:00:00Z");
    desk.classes.office.run_jobs();
    let income = desk.holds("revenue_classes");
    assert_ne!(income, 0);
    for _ in 0..2 {
        desk.goes_back_to(&copy);
        assert_eq!(desk.left(EVE), Some(9));
        assert_eq!(desk.holds("revenue_classes"), income);
    }
}

#[test]
fn a_pass_that_was_ended_since_has_ended() {
    let desk = Desk::open();
    desk.give_pass(EVE, 10);
    let booked = desk.booking(EVE, "2027-01-08");
    let copy = desk.copy();
    desk.cancel(EVE, &booked);
    let end = EndPass { pass_id: id(EVE) };
    assert!(desk.act(ANA, &end).is_ok());
    let income = desk.holds("breakage_income");
    desk.goes_back_to(&copy);
    assert_eq!(desk.passes(EVE).len(), 0);
    assert_eq!(desk.bookings(EVE).coming.len(), 0);
    assert_eq!(desk.holds("breakage_income"), income);
}

/// The copy does not know the owner at whose studio the visit was.
#[test]
fn a_visit_at_the_studio_of_a_new_owner_is_used() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 10);
    let copy = desk.copy();
    desk.booking(EVE, "2027-01-08");
    desk.classes.office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
           'America/New_York', 'none', 'live', 1, 1);
         UPDATE studios SET merchant_id = 'mer_00000000020000000000000000';",
    );
    desk.works_at("2027-01-12T14:00:00Z");
    let shared = "SELECT count(*) AS n FROM journal_lines WHERE other_merchant_id IS NOT NULL";
    assert_ne!(desk.counts(shared), 0);
    desk.goes_back_to(&copy);
    assert_eq!((desk.left(EVE), desk.counts(shared)), (Some(9), 0));
}

/// Flo was in line when the copy was made, so it has the booking and no visit for it.
#[test]
fn a_visit_that_came_from_the_waitlist_is_used() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    let copy = desk.copy();
    desk.cancel(EVE, &made.booking_id);
    desk.works_at("2027-01-12T14:00:00Z");
    for _ in 0..2 {
        desk.goes_back_to(&copy);
        assert_eq!(desk.left(FLO), Some(4));
    }
}

/// Nobody earns it later, because the copy has no booking of it.
#[test]
fn a_visit_that_was_not_earned_yet_is_income() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 10);
    let copy = desk.copy();
    desk.booking(EVE, "2027-01-08");
    desk.at("2027-01-08T23:30:00Z");
    let came = "UPDATE bookings SET state = 'attended';";
    desk.classes.office.studio.script(came);
    assert_eq!(desk.income(), (0, 0));
    let worth = desk.counts("SELECT sum(value_cents) AS n FROM entitlement_uses");
    assert_ne!(worth, 0);
    desk.goes_back_to(&copy);
    assert_eq!((desk.left(EVE), desk.income()), (Some(9), (0, worth)));
}

#[test]
fn visits_that_were_taken_off_a_pass_stay_off() {
    let desk = Desk::open();
    desk.give_pass(EVE, 10);
    let copy = desk.copy();
    assert!(desk.more(EVE, -10).is_ok());
    let income = desk.income();
    assert_ne!(income, (0, 0));
    desk.goes_back_to(&copy);
    assert_eq!((desk.left(EVE), desk.income()), (Some(0), income));
}
