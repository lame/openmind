//! What goes wrong between two readings: rows that turn bad, families with one address, classes that
//! are called off, and passes that staff made here.

use std::fmt::Write as _;

use openmind_contract::bookings::GoLive;

use super::*;

const FOUR: &str = "Client ID,Membership,Price,Next Billing Date,Billing Cycle,Status,Remaining,Count\n\
    100,Four a month,$60.00,1/20/2027,Monthly,Active,0,4\n";

const MEMBERS_HERE: &str = "SELECT count(*) AS n FROM memberships";
const CLASSES_HERE: &str = "SELECT count(*) AS n FROM sessions";
const PERIODS: &str = "SELECT count(*) AS n FROM billing_periods";

#[test]
fn a_member_who_used_all_visits_of_this_month_stays_a_member() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Memberships, FOUR),
    ];
    let (moving, view) = Moving::with(&files);
    assert_eq!(counted(&view), "People Create 3, Memberships Create 1");
    moving.does(ImportWork::Apply);
    let visits = |moving: &Moving| {
        moving.counts(
            "SELECT sum(uses_granted) - (SELECT sum(uses) FROM entitlement_uses) AS n
             FROM entitlements",
        )
    };
    // None are left of this month, and four are there for the next.
    assert_eq!(visits(&moving), 4);
    moving.catches_up(
        ImportPart::Memberships,
        &FOUR.replace("Active,0", "Active,1"),
    );
    assert_eq!((visits(&moving), moving.counts(MEMBERS_HERE)), (5, 1));
    moving.catches_up(ImportPart::Memberships, FOUR);
    assert_eq!((visits(&moving), moving.counts(MEMBERS_HERE)), (4, 1));
}

#[test]
fn a_membership_whose_row_turns_bad_stays_as_it_came() {
    let moving = Moving::applied();
    let view = moving.catches_up(
        ImportPart::Memberships,
        &MEMBERS.replace("1/20/2027", "soon"),
    );
    assert!(counted(&view).contains("Memberships Problem 1"));
    assert_eq!(
        (moving.counts(MEMBERS_HERE), moving.counts(PERIODS)),
        (1, 1)
    );
    // It is still a member, so the old system must be off.
    let missing = ("autopay_off_on".to_owned(), FieldCode::WrongForm);
    assert_eq!(wrong(moving.cuts_over(Some("Later."), None)), [missing]);
    let view = moving.catches_up(ImportPart::Memberships, MEMBERS);
    assert!(counted(&view).contains("Memberships Same 1"));
    assert!(moving.does_undo());
    assert_eq!(moving.counts(MEMBERS_HERE), 0);
}

#[test]
fn a_step_that_never_works_does_not_keep_anyone_from_taking_it_back() {
    let moving = Moving::applied();
    let script = "UPDATE import_rows SET applied_json = NULL WHERE part = 'memberships'";
    moving.office.studio.script(script);
    assert!(moving.runs(ImportWork::Apply).is_ok());
    let early = moving.runs(ImportWork::Undo);
    assert_eq!(code(early), Some(ProblemCode::WrongMoment));
    moving.works();
    let view = moving.view();
    assert!(view.busy.is_some() && view.fault.is_some());
    assert!(moving.runs(ImportWork::Apply).is_err());
    assert!(moving.does_undo());
}

#[test]
fn of_a_family_with_one_address_the_one_who_came_last_signs_in() {
    let people = "Client ID,First Name,Last Name,Email,Last Visit\n\
        1,Al,Eng,eng@example.com,1/2/2025\n2,Cy,Eng,eng@example.com,12/2/2026\n\
        3,Di,Eng,eng@example.com,3/2/2026\n";
    let (moving, _) = Moving::with(&[(ImportPart::People, people)]);
    moving.does(ImportWork::Apply);
    // Their ids are random, so only the moment they were added tells them apart.
    let order = "SELECT count(DISTINCT created_at) AS n FROM contact_points
                 JOIN people USING (person_id) WHERE value = 'eng@example.com'";
    assert_eq!(moving.counts(order), 3);
    let first = "SELECT given_name = 'Cy' AS n FROM contact_points JOIN people USING (person_id)
                 WHERE value = 'eng@example.com' ORDER BY created_at LIMIT 1";
    assert_eq!(moving.counts(first), 1);
}

#[test]
fn a_pass_that_staff_made_here_keeps_its_visits() {
    let moving = Moving::applied();
    moving.office.studio.script(
        "INSERT INTO entitlements SELECT 'pas_00000000990000000000000000', person_id, product_id,
           merchant_id, 'courtesy', NULL, 5, 0, starts_on, expires_on, 'active', created_at
         FROM entitlements WHERE source = 'import' AND value_cents > 0;",
    );
    // Now only the pass that staff made is there.
    moving.catches_up(
        ImportPart::Passes,
        &PASSES.replace("100,Ten classes,7", "102,Ten classes,7"),
    );
    moving.does(ImportWork::Apply);
    let granted = "SELECT uses_granted AS n FROM entitlements WHERE source = 'courtesy'";
    let used = "SELECT count(*) AS n FROM entitlement_uses
                WHERE entitlement_id = 'pas_00000000990000000000000000'";
    assert_eq!((moving.counts(granted), moving.counts(used)), (5, 1));
    assert!(moving.does_undo());
    assert_eq!((moving.counts(granted), moving.counts(used)), (5, 0));
}

#[test]
fn a_class_of_the_next_month_is_taken_from_that_month() {
    let classes = CLASSES.replace("1/13/2027", "1/27/2027");
    let files = [
        (ImportPart::People, PEOPLE),
        (
            ImportPart::Memberships,
            &FOUR.replace("Active,0", "Active,1"),
        ),
        (ImportPart::Sessions, &classes),
        (
            ImportPart::Bookings,
            "Client ID,Class Name,Class Date,Start Time,Status\n\
             100,Flow,1/6/2027,6:00 PM,Booked\n100,Flow,1/27/2027,6:00 PM,Booked\n",
        ),
    ];
    let (moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    let left = "SELECT uses_granted - (SELECT coalesce(sum(uses), 0) FROM entitlement_uses AS u
                  WHERE u.entitlement_id = e.entitlement_id) AS n
                FROM entitlements AS e ORDER BY starts_on";
    // The visit of this month was off already.
    assert_eq!(moving.counts(left), 1);
    let next = "SELECT uses_granted - (SELECT coalesce(sum(uses), 0) FROM entitlement_uses AS u
                  WHERE u.entitlement_id = e.entitlement_id) AS n
                FROM entitlements AS e ORDER BY starts_on DESC";
    assert_eq!(moving.counts(next), 3);
}

#[test]
fn a_class_that_was_called_off_takes_its_bookings_along() {
    let moving = Moving::applied();
    let fewer = CLASSES.replace("Flow,1/6/2027,6:00 PM,7:00 PM,Ana Diaz,12\n", "");
    moving.brings(ImportPart::Sessions, &fewer);
    let view = counted(&moving.does(ImportWork::Read));
    assert!(view.contains("Sessions Gone 1") && view.contains("Bookings Gone 2"));
    moving.does(ImportWork::Apply);
    let bookings = "SELECT count(*) AS n FROM bookings";
    assert_eq!(
        (moving.counts(CLASSES_HERE), moving.counts(bookings)),
        (1, 0)
    );
    assert!(moving.does_undo());
    assert_eq!(moving.counts(CLASSES_HERE), 0);
}

#[test]
fn a_class_that_someone_is_in_stays_and_is_named() {
    let moving = Moving::applied();
    moving.office.studio.script(
        "INSERT INTO bookings SELECT 'bkg_00000000990000000000000000', session_id,
           'per_00000000020000000000000000', NULL, NULL, attendance_mode, state, 'staff',
           NULL, NULL, NULL, NULL, NULL, created_at, 1 FROM bookings LIMIT 1;",
    );
    let fewer = CLASSES.replace("Flow,1/6/2027,6:00 PM,7:00 PM,Ana Diaz,12\n", "");
    let view = moving.catches_up(ImportPart::Sessions, &fewer);
    assert!(counted(&view).contains("Sessions Same 1, Sessions Problem 1"));
    let conflict = (TroubleKind::Conflict, Field::SessionId);
    assert_eq!(found(&moving.rows(ImportPart::Sessions)), [conflict]);
    assert_eq!(moving.counts(CLASSES_HERE), 2);
    assert!(moving.does_undo());
}

#[test]
fn a_private_session_that_cannot_move_stays_where_it_was() {
    let moving = Moving::begin();
    moving.has_private_sessions();
    // The old system has a number for each, so one that moves is the same one.
    let near = PRIVATE.replace("Client ID", "Booking ID,Client ID");
    let near = near.replace("100,", "1,100,").replace("101,", "2,101,");
    let apart = near.replace("10:30 AM", "11:30 AM");
    moving.brings(ImportPart::People, PEOPLE);
    moving.brings(ImportPart::Appointments, &apart);
    moving.does(ImportWork::Read);
    moving.decides();
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(CLASSES_HERE), 2);
    let view = moving.catches_up(ImportPart::Appointments, &near);
    assert!(counted(&view).contains("Appointments Same 1, Appointments Problem 1"));
    assert_eq!(moving.counts(CLASSES_HERE), 2);
    let view = moving.catches_up(ImportPart::Appointments, &apart);
    assert!(counted(&view).contains("Appointments Same 2"));
    assert_eq!(moving.counts(CLASSES_HERE), 2);
    // And one that can move does.
    moving.catches_up(
        ImportPart::Appointments,
        &near.replace("10:30 AM", "1:30 PM"),
    );
    assert_eq!(moving.counts(CLASSES_HERE), 2);
}

#[test]
fn nobody_goes_live_past_an_open_import() {
    let moving = Moving::begin();
    let early = moving.office.act(ANA, &GoLive::example());
    assert_eq!(code(early), Some(ProblemCode::InUse));
    assert!(moving.does_undo());
    assert!(moving.office.act(ANA, &GoLive::example()).is_ok());
}

#[test]
fn what_we_chose_is_still_said_after_the_same_files_are_read_again() {
    let classes = CLASSES.replace(",Capacity", "").replace("Diaz,12", "Diaz");
    let files = [(ImportPart::Sessions, &*classes)];
    let (moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    let said = found(&moving.rows(ImportPart::Sessions));
    assert_eq!(said, [(TroubleKind::Assumed, Field::Capacity); 2]);
    let view = moving.catches_up(ImportPart::Sessions, &classes);
    assert_eq!(counted(&view), "Sessions Same 2");
    assert_eq!(found(&moving.rows(ImportPart::Sessions)), said);
    // So it needs a reason.
    let missing = ("note".to_owned(), FieldCode::WrongForm);
    assert_eq!(wrong(moving.cuts_over(None, None)), [missing]);
}

#[test]
fn a_shorter_list_of_clients_takes_nothing_away() {
    let moving = Moving::applied();
    let shorter = "Client ID,First Name,Last Name,Email\n100,Eve,Hill,eve@example.com\n";
    let view = moving.catches_up(ImportPart::People, shorter);
    assert!(counted(&view).contains("People Same 3"));
    let phones = "SELECT count(*) AS n FROM contact_points WHERE kind = 'phone'";
    let born = "SELECT count(*) AS n FROM people WHERE born_on = '1990-03-14'";
    assert_eq!((moving.counts(phones), moving.counts(born)), (1, 1));
    // An empty cell says that there is none.
    let without = PEOPLE.replace("(305) 555-0101,3/14/1990", ",");
    moving.catches_up(ImportPart::People, &without);
    assert_eq!((moving.counts(phones), moving.counts(born)), (0, 0));
}

#[test]
fn who_is_behind_has_no_paid_days_whatever_the_next_day_is() {
    let behind = "Client ID,Membership,Price,Next Billing Date,Billing Cycle,Status\n\
        102,Unlimited,$100.00,1/20/2027,Monthly,Past due\n";
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Memberships, behind),
    ];
    let (mut moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    assert_eq!(
        (moving.counts(MEMBERS_HERE), moving.counts(PERIODS)),
        (1, 0)
    );
    moving.moves("Gus pays.");
    assert_eq!(moving.holds("deferred_revenue"), 0);
    // Who was behind is still known when the bills begin late.
    moving.at("2027-04-05T14:00:00Z");
    assert!(moving.runs(ImportWork::StartBilling).is_ok());
    let held = "SELECT count(*) AS n FROM memberships WHERE billing_hold = 'staff'";
    assert_eq!(moving.counts(held), 1);
    moving.at("2027-04-05T16:00:00Z");
    assert!(!moving.words("import_rows").contains("past_due"));
}

#[test]
fn a_member_who_ended_with_paid_days_is_looked_at() {
    let ended = MEMBERS.replace("Active", "Cancelled");
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Memberships, &ended),
    ];
    let (moving, _) = Moving::with(&files);
    let missing = (TroubleKind::Missing, Field::EndsOn);
    assert_eq!(found(&moving.rows(ImportPart::Memberships)), [missing]);
}

#[test]
fn a_membership_that_says_no_number_of_visits_is_named() {
    let vague = MEMBERS.replace("Unlimited", "Studio member");
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Memberships, &vague),
    ];
    let (moving, _) = Moving::with(&files);
    let assumed = (TroubleKind::Assumed, Field::VisitsTotal);
    assert_eq!(found(&moving.rows(ImportPart::Memberships)), [assumed]);
}

#[test]
fn a_visit_known_only_by_a_shared_address_goes_to_nobody() {
    let people = "Client ID,First Name,Last Name,Email\n\
        1,Al,Eng,eng@example.com\n2,Cy,Eng,eng@example.com\n";
    let visits = "Email,Class Name,Visit Date,Visit Status\n\
        eng@example.com,Flow,12/2/2026,Attended\nno@example.com,Flow,12/2/2026,Attended\n";
    let files = [
        (ImportPart::People, people),
        (ImportPart::PastVisits, visits),
    ];
    let (moving, view) = Moving::with(&files);
    assert_eq!(counted(&view), "People Create 2, PastVisits Problem 2");
    let mut why = found(&moving.rows(ImportPart::PastVisits));
    why.sort();
    let of = |kind| (kind, Field::PersonId);
    assert_eq!(why, [of(TroubleKind::Unknown), of(TroubleKind::Conflict)]);
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts("SELECT count(*) AS n FROM past_visits"), 0);
}

#[test]
fn more_of_one_kind_than_anyone_buys_is_a_mistake() {
    let passes = "Client ID,Pricing Option,Remaining,Expiration Date\n".to_owned()
        + &"100,Ten,7,3/1/2027\n".repeat(230);
    let files = [(ImportPart::People, PEOPLE), (ImportPart::Passes, &passes)];
    let (moving, _) = Moving::with(&files);
    let repeated = (TroubleKind::Repeated, Field::PassId);
    assert!(found(&moving.rows(ImportPart::Passes)).contains(&repeated));
}

#[test]
fn a_visit_is_not_lost_when_its_client_cannot_come_over_after_all() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::PastVisits, VISITS),
    ];
    let (moving, view) = Moving::with(&files);
    assert!(counted(&view).contains("PastVisits Create 1"));
    let refused =
        "UPDATE import_rows SET verdict = 'problem' WHERE part = 'people' AND outside_id = '100'";
    moving.office.studio.script(refused);
    let view = moving.does(ImportWork::Apply);
    assert!(counted(&view).contains("PastVisits Problem 1"), "{view:?}");
    let why = found(&moving.rows(ImportPart::PastVisits));
    assert_eq!(why, [(TroubleKind::Unknown, Field::PersonId)]);
}

#[test]
fn more_visits_than_fit_in_a_step_come_over_once_and_go_away_again() {
    let mut visits = "Client ID,Class Name,Visit Date,Booking ID\n".to_owned();
    for number in 0..1_300 {
        writeln!(visits, "100,Flow,12/2/2026,{number}").unwrap();
    }
    let moving = Moving::begin();
    let before = moving.all();
    let kept = "SELECT count(*) AS n FROM past_visits";
    for _ in 0..2 {
        moving.brings(ImportPart::People, PEOPLE);
        moving.brings(ImportPart::PastVisits, &visits);
        moving.does(ImportWork::Read);
        let view = moving.does(ImportWork::Apply);
        assert_eq!(counted(&view), "People Same 3, PastVisits Same 1300");
        assert_eq!(moving.counts(kept), 1_300);
    }
    assert!(moving.does_undo());
    assert_eq!(moving.counts(kept), 0);
    assert_eq!(moving.all().get("people"), before.get("people"));
}

#[test]
fn a_visit_waits_for_a_person_when_a_later_list_shares_its_address() {
    let one = "Client ID,First Name,Last Name,Email\n1,Al,Eng,eng@example.com\n";
    let visits = "Email,Class Name,Visit Date,Visit Status\n\
        eng@example.com,Flow,12/2/2026,Attended\n";
    let files = [(ImportPart::People, one), (ImportPart::PastVisits, visits)];
    let (moving, view) = Moving::with(&files);
    assert_eq!(counted(&view), "People Create 1, PastVisits Create 1");
    let both = format!("{one}2,Cy,Eng,eng@example.com\n");
    let view = moving.catches_up(ImportPart::People, &both);
    assert_eq!(counted(&view), "People Same 2, PastVisits Problem 1");
    let shared = (TroubleKind::Conflict, Field::PersonId);
    assert_eq!(found(&moving.rows(ImportPart::PastVisits)), [shared]);
    // The address is only of one again.
    let apart = both.replace("2,Cy,Eng,eng", "2,Cy,Eng,cy");
    moving.brings(ImportPart::People, &apart);
    let view = moving.does(ImportWork::Read);
    assert!(counted(&view).contains("PastVisits Create 1"), "{view:?}");
    assert_eq!(found(&moving.rows(ImportPart::PastVisits)), []);
}

#[test]
fn a_visit_without_a_readable_day_says_so_however_often_it_is_read() {
    let visits = "Client ID,Class Name,Visit Date,Visit Status\n100,Flow,sometime,Attended\n";
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::PastVisits, visits),
    ];
    let (moving, _) = Moving::with(&files);
    let before = found(&moving.rows(ImportPart::PastVisits));
    assert!(before.contains(&(TroubleKind::Unreadable, Field::Day)));
    let view = moving.catches_up(ImportPart::People, PEOPLE);
    assert!(counted(&view).contains("PastVisits Problem 1"), "{view:?}");
    assert_eq!(found(&moving.rows(ImportPart::PastVisits)), before);
}

#[test]
fn a_client_we_had_put_away_is_back_with_what_they_have() {
    let moving = Moving::begin();
    moving.office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary, verified_at)
         VALUES ('cnt_00000000090000000000000000',
           'per_00000000020000000000000000', 'email', 'bo@example.com', 1, 1, 0);
         UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000020000000000000000';",
    );
    let text = "Client ID,First Name,Last Name,Email\n7,Bo,Eng,bo@example.com\n";
    moving.brings(ImportPart::People, text);
    assert_eq!(counted(&moving.does(ImportWork::Read)), "People Link 1");
    let hidden = "SELECT count(*) AS n FROM people
                  WHERE state = 'archived' AND given_name = 'Bo'";
    assert_eq!(moving.counts(hidden), 1);
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(hidden), 0);
}

#[test]
fn an_import_at_rest_before_the_release_that_keeps_counts_has_them() {
    let (moving, view) = Moving::all_read();
    // The last lines of the step, which are only for what was there before it.
    let step = include_str!("../../../../store/migrations/0082_import_speed.sql");
    let (_, counts) = step.split_once("UPDATE imports").unwrap();
    let counts: &'static str = Box::leak(format!("UPDATE imports{counts}").into_boxed_str());
    moving
        .office
        .studio
        .script("UPDATE imports SET counts_json = NULL");
    assert_eq!(counted(&moving.view()), "");
    moving.office.studio.script(counts);
    assert_eq!(moving.view().counts, view.counts);
}
