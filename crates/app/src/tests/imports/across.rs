//! A booking and the pass that pays for it can change over on different days.

use openmind_core::business::Business;

use super::lines::{BATH_DAY, BATH_PASS, BOTH_OTHERS};
use super::*;

/// Eve is in the workshop with her ten classes.
const EVE_TOO: &str = "102,Sound bath,1/9/2027,6:00 PM,Booked\n\
    100,Sound bath,1/9/2027,6:00 PM,Booked\n";
const LEFT: &str = "SELECT sum(uses_granted - coalesce((SELECT sum(uses) FROM entitlement_uses AS u
      WHERE u.entitlement_id = e.entitlement_id), 0)) AS n
    FROM entitlements AS e JOIN people USING (person_id) WHERE given_name = 'Eve'";
const PAID: &str = "SELECT count(*) AS n FROM entitlement_uses JOIN bookings USING (booking_id)
      JOIN people ON people.person_id = bookings.person_id
    WHERE given_name = 'Eve' AND uses > 0";
const OFF: Option<&str> = Some("2027-01-05");

impl Moving {
    fn with_eve(taken_when_booked: bool) -> Self {
        let moving = Self::read_with("", EVE_TOO);
        moving.brings_over(taken_when_booked);
        moving
    }

    fn brings_over(&self, taken_when_booked: bool) {
        let run = RunImport {
            import_id: self.import.clone(),
            work: ImportWork::Apply,
            visits_taken_when_booked: Some(taken_when_booked),
        };
        self.office.act(ANA, &run).unwrap();
        self.works();
    }

    /// Fresh files say the same as before.
    fn goes_round(&self) {
        let view = self.catches_up(ImportPart::Passes, PASSES);
        assert!(!counted(&view).contains("Passes Problem"));
    }

    fn worth(&self) -> (i64, i64, i64) {
        let deferred = self.holds("deferred_revenue");
        (self.counts(LEFT), self.counts(PAID), deferred)
    }
}

/// Both parts one after the other, with rounds in between. `whole` is what a move at once gives.
fn in_parts(is_taken: bool, [first, second]: [&[Business]; 2], whole: (i64, i64, i64)) {
    let mut moving = Moving::with_eve(is_taken);
    moving.starts(first, OFF);
    for _ in 0..3 {
        assert_eq!(moving.counts(LEFT), whole.0, "{is_taken} {first:?}");
        assert!(moving.books_are_right());
        moving.goes_round();
    }
    moving.starts(second, OFF);
    assert_eq!(moving.worth(), whole, "{is_taken} {first:?}");
    moving.at("2027-01-12T14:00:00Z");
    assert!(moving.books_are_right());
}

#[test]
fn a_visit_across_two_lines_counts_once_in_whatever_order_they_move() {
    for (is_taken, left) in [(true, 7), (false, 5)] {
        let at_once = Moving::with_eve(is_taken);
        at_once.moves("Gus pays.");
        let whole = at_once.worth();
        assert_eq!((whole.0, whole.1), (left, 2));
        in_parts(is_taken, [&[Business::Workshops], &BOTH_OTHERS], whole);
        in_parts(is_taken, [&BOTH_OTHERS, &[Business::Workshops]], whole);
    }
}

#[test]
fn a_workshop_is_earned_while_the_pass_that_paid_for_it_follows() {
    let mut moving = Moving::with_eve(true);
    moving.starts(&[Business::Workshops], None);
    let before = moving.holds("deferred_revenue");
    moving.at("2027-01-12T14:00:00Z");
    assert!(moving.holds("deferred_revenue") > before);
    assert!(moving.books_are_right());
    moving.goes_round();
    moving.starts(&BOTH_OTHERS, OFF);
    assert!(moving.books_are_right());
}

#[test]
fn a_private_session_stays_paid_by_the_membership_that_follows() {
    let mut moving = Moving::begin();
    moving.has_private_sessions();
    let private =
        "Client ID,Service,Staff,Date,Start Time\n101,Private,Ana Diaz,1/8/2027,10:00 AM\n";
    for (part, text) in ALL {
        moving.brings(*part, text);
    }
    moving.brings(ImportPart::Appointments, private);
    moving.does(ImportWork::Read);
    moving.decides();
    moving.does(ImportWork::Apply);
    // Someone says here that the membership is good for private sessions too.
    let covers = "INSERT INTO product_coverage (product_id, line, appointment_option_id)
        SELECT product_id, 9, 'opt_00000000090000000000000000' FROM products WHERE kind = 'membership'";
    moving.office.studio.script(covers);
    moving.goes_round();
    let paid = "SELECT coalesce(sum(uses), 0) AS n FROM entitlement_uses JOIN bookings
        USING (booking_id) JOIN sessions USING (session_id) WHERE appointment_option_id IS NOT NULL";
    assert_eq!(moving.counts(paid), 1);
    moving.starts(&[Business::PrivateSessions], None);
    for _ in 0..2 {
        moving.goes_round();
        assert_eq!(moving.counts(paid), 1);
    }
    moving.at("2027-01-10T14:00:00Z");
    let bills = "SELECT count(*) AS n FROM orders WHERE channel <> 'import'";
    assert_eq!((moving.counts(paid), moving.counts(bills)), (1, 0));
    assert!(moving.books_are_right());
}

#[test]
fn what_is_not_sold_any_more_moves_with_its_line() {
    for order in [
        [Business::Workshops, Business::Classes],
        [Business::Classes, Business::Workshops],
    ] {
        let moving = Moving::with_workshop(BATH_PASS);
        moving.starts(&order[..1], OFF);
        let script = "UPDATE products SET archived_at = 1
            WHERE product_id = 'prd_00000000900000000000000000'";
        moving.office.studio.script(script);
        moving.starts(&order[1..], OFF);
        let view = moving.starts(&[Business::PrivateSessions], None);
        assert_eq!(view.state, ImportState::Moved);
        let followed = "SELECT count(*) AS n FROM import_rows
            WHERE part = 'passes' AND our_id IS NOT NULL AND ours_since IS NULL";
        assert_eq!(moving.counts(followed), 0);
        assert!(moving.books_are_right(), "{order:?}");
    }
}

#[test]
fn the_last_class_of_an_archived_service_still_ends_here() {
    let mut moving = Moving::with_workshop(BATH_PASS);
    moving.starts(&[Business::Workshops], None);
    assert!(moving.books_eve(BATH_DAY).is_ok());
    let script = "UPDATE services SET archived_at = 1
        WHERE service_id = 'svc_00000000900000000000000000'";
    moving.office.studio.script(script);
    moving.at("2027-01-12T14:00:00Z");
    let open = "SELECT count(*) AS n FROM bookings JOIN sessions USING (session_id)
        WHERE service_id = 'svc_00000000900000000000000000' AND bookings.state = 'booked'";
    assert_eq!(moving.counts(open), 0);
}

#[test]
fn a_step_that_does_not_work_can_be_given_up_once_a_line_runs_here() {
    let moving = Moving::with_workshop("");
    let early = moving.runs(ImportWork::Stop);
    assert_eq!(code(early), Some(ProblemCode::WrongMoment));
    moving.starts(&[Business::Workshops], None);
    let stuck = "UPDATE imports SET step_json = '\"check\"', fault = 'lost'";
    moving.office.studio.script(stuck);
    let undone = moving.runs(ImportWork::Undo);
    assert_eq!(code(undone), Some(ProblemCode::NotOpen));
    assert!(moving.runs(ImportWork::Stop).is_ok());
    assert!(moving.view().busy.is_none());
    moving.starts(&BOTH_OTHERS, OFF);
    assert_eq!(moving.view().state, ImportState::Moved);
}
