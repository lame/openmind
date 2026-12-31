//! A booking and the pass that pays for it can change over on different days.

use openmind_core::business::Business;

use super::lines::{BATH, BATH_DAY, BATH_PASS, BOTH_OTHERS, IN_BATH};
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

    /// Fresh files, first all of them and then one reading.
    fn reads(&self, files: &[(ImportPart, &str)]) -> ImportInfo {
        for (part, text) in files {
            self.brings(*part, text);
        }
        self.does(ImportWork::Read);
        self.does(ImportWork::Apply)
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
fn a_split_carries_whether_its_pass_was_unlimited() {
    let count = |moving: &Moving, pattern: &'static str| match pattern {
        "pack-unlimited" => moving.counts(
            "SELECT count(*) AS n FROM entitlements AS e JOIN products AS p USING (product_id)
                 WHERE e.source = 'import' AND p.kind = 'pack'
                   AND e.source_id LIKE 'split/unlimited/%'",
        ),
        "membership-unlimited" => moving.counts(
            "SELECT count(*) AS n FROM entitlements AS e JOIN products AS p USING (product_id)
                 WHERE e.source = 'import' AND p.kind = 'membership'
                   AND e.source_id LIKE 'split/unlimited/%'",
        ),
        _ => moving.counts(
            "SELECT count(*) AS n FROM entitlements AS e JOIN products AS p USING (product_id)
                 WHERE e.source = 'import' AND p.kind = 'pack'
                   AND e.source_id LIKE 'split/%'
                   AND e.source_id NOT LIKE 'split/unlimited/%'",
        ),
    };
    // A pass that came as unlimited from a passes file, whose product is a pack.
    let unlimited_pass = "102,Unlimited,Unlimited,,12/1/2026,3/1/2027,$200.00\n";
    let passes = Moving::read_with(unlimited_pass, EVE_TOO);
    passes.brings_over(true);
    passes.starts(&[Business::Workshops], None);
    assert_eq!(count(&passes, "pack-unlimited"), 1);
    // An unlimited membership.
    let booked = format!("{EVE_TOO}101,Sound bath,1/9/2027,6:00 PM,Booked\n");
    let member = Moving::read_with("", &booked);
    member.brings_over(true);
    member.starts(&[Business::Workshops], None);
    assert_eq!(count(&member, "membership-unlimited"), 1);
    // A ten-visit pack is not unlimited.
    let pack = Moving::with_eve(true);
    pack.starts(&[Business::Workshops], None);
    assert_eq!(count(&pack, "ten-pack"), 1);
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
    // Its files are read again first.
    moving.does(ImportWork::Read);
    moving.does(ImportWork::Apply);
    moving.starts(&BOTH_OTHERS, OFF);
    assert_eq!(moving.view().state, ImportState::Moved);
}

#[test]
fn a_visit_stays_taken_when_the_files_forget_a_class_that_is_over() {
    for (is_taken, left) in [(true, 7), (false, 5)] {
        for passes in [
            PASSES.to_owned(),
            PASSES.replace("7,10,12/1/2026,3/1", "7,10,12/1/2026,1/9"),
        ] {
            let mut moving = Moving::read_with("", EVE_TOO);
            moving.brings(ImportPart::Passes, &passes);
            moving.does(ImportWork::Read);
            moving.brings_over(is_taken);
            moving.starts(&BOTH_OTHERS, OFF);
            moving.at("2027-01-12T14:00:00Z");
            moving.reads(&[
                (
                    ImportPart::Sessions,
                    "Class Name,Class Date,Start Time,End Time,Staff,Capacity\n\
                    Flow,1/20/2027,6:00 PM,7:00 PM,Ana Diaz,12\n",
                ),
                (
                    ImportPart::Bookings,
                    "Client ID,Class Name,Class Date,Start Time,Status\n",
                ),
            ]);
            assert_eq!(moving.worth().0, left);
            assert!(moving.books_are_right());
            moving.starts(&[Business::Workshops], None);
            assert_eq!((moving.worth().0, moving.worth().1), (left, 2));
            assert!(moving.books_are_right());
        }
    }
}

#[test]
fn a_place_that_changes_or_goes_there_changes_what_our_pass_paid() {
    for (is_taken, left) in [(true, 7), (false, 5)] {
        let moving = Moving::with_eve(is_taken);
        moving.starts(&BOTH_OTHERS, OFF);
        let later = |text: &str| text.replace("1/9/2027,6:00 PM", "1/9/2027,7:00 PM");
        let class = later(&format!("{CLASSES}{BATH}")).replace("7:00 PM,7:30", "7:00 PM,8:30");
        let places = later(&format!("{BOOKINGS}{EVE_TOO}"));
        moving.reads(&[
            (ImportPart::Sessions, &class),
            (ImportPart::Bookings, &places),
        ]);
        assert_eq!((moving.worth().0, moving.worth().1), (left, 2));
        assert!(moving.books_are_right());
        let without = later(&format!("{BOOKINGS}{IN_BATH}"));
        moving.reads(&[(ImportPart::Bookings, &without)]);
        assert_eq!((moving.worth().0, moving.worth().1), (left + 1, 1));
        assert!(moving.books_are_right());
    }
}

#[test]
fn a_visit_is_held_back_until_the_old_system_took_it() {
    let six = PASSES.replace("classes,7", "classes,6");
    for is_taken in [true, false] {
        let at_once = Moving::with_eve(is_taken);
        at_once.reads(&[(ImportPart::Passes, &six)]);
        at_once.moves("Gus pays.");
        let moving = Moving::with_eve(is_taken);
        moving.starts(&[Business::Workshops], None);
        moving.reads(&[(ImportPart::Passes, &six)]);
        moving.starts(&BOTH_OTHERS, OFF);
        assert_eq!(moving.worth().0, at_once.worth().0, "{is_taken}");
        assert!(moving.books_are_right());
    }
}

#[test]
fn nothing_changes_over_with_files_that_nobody_looked_at() {
    let moving = Moving::with_workshop("");
    moving.starts(&[Business::Workshops], None);
    moving.brings(
        ImportPart::Passes,
        &PASSES.replace("classes,7", "classes,6"),
    );
    moving.does(ImportWork::Read);
    let stuck = "UPDATE import_rows SET verdict = 'unchecked' WHERE part = 'passes';
        UPDATE imports SET step_json = '\"check\"', fault = 'lost'";
    moving.office.studio.script(stuck);
    assert!(moving.runs(ImportWork::Stop).is_ok());
    let early = moving.cuts(&BOTH_OTHERS, OFF);
    assert_eq!(code(early), Some(ProblemCode::WrongMoment));
    moving.does(ImportWork::Read);
    moving.does(ImportWork::Apply);
    moving.starts(&BOTH_OTHERS, OFF);
    assert_eq!(moving.counts(LEFT), 6);
}

#[test]
fn a_member_with_so_many_visits_a_month_has_them_once() {
    let members = "Client ID,Membership,Price,Next Billing Date,Billing Cycle,Status,Remaining,Count\n\
        101,Four a month,$80.00,1/20/2027,Monthly,Active,3,4\n";
    let left = "SELECT sum(uses_granted - coalesce((SELECT sum(uses) FROM entitlement_uses AS u
          WHERE u.entitlement_id = e.entitlement_id), 0)) AS n
        FROM entitlements AS e WHERE source = 'membership'";
    for (is_taken, day) in [
        (true, "1/9/2027"),
        (false, "1/9/2027"),
        (true, "1/22/2027"),
        (false, "1/22/2027"),
    ] {
        let begin = || {
            let moving = Moving::begin();
            moving.office.studio.script(super::lines::WORKSHOP);
            let bath = BATH.replace("1/9/2027", day);
            let place = format!("101,Sound bath,{day},6:00 PM,Booked\n");
            moving.brings(ImportPart::People, PEOPLE);
            moving.brings(ImportPart::Memberships, members);
            moving.brings(ImportPart::Sessions, &format!("{CLASSES}{bath}"));
            moving.brings(ImportPart::Bookings, &format!("{BOOKINGS}{place}"));
            moving.does(ImportWork::Read);
            moving.decides();
            moving.brings_over(is_taken);
            moving
        };
        let at_once = begin();
        at_once.moves("Fine.");
        let moving = begin();
        moving.starts(&[Business::Workshops], None);
        moving.reads(&[(ImportPart::Memberships, members)]);
        moving.starts(&BOTH_OTHERS, OFF);
        assert_eq!(
            moving.counts(left),
            at_once.counts(left),
            "{is_taken} {day}"
        );
        assert!(moving.books_are_right());
    }
}
