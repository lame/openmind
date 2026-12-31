//! Quick readings of the classes of notices, five minutes after they are heard.

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use openmind_contract::imports::{
    DecideImportNames, DecidedName, GetPractice, HearOldSystem, Practice,
};
use openmind_contract::sign_in::Token;
use openmind_core::business::Business;
use openmind_core::import::fetch::{SOON, SOON_A_DAY};
use openmind_core::import::plan::Soon;
use openmind_core::import::{ImportPart, NameDecision, NameKind, Verdict};
use openmind_core::practice::{PracticeAnswer, PracticeQuestion};
use openmind_core::secret::Secret;
use openmind_ports::repos::imports::ImportRow;
use openmind_ports::repos::jobs::JobName;
use openmind_testkit::mindbody::{NEWS_KEY, PASSWORD, Studio, notice as signed_notice};
use serde_json::{Value, json};

use super::direct::{class, opened, pass, said_of, visit};
use super::*;
use crate::action::Ask;
use crate::checkout::news::News;
use crate::imports::heard::Header;
use crate::imports::job;

fn event_data(class: u32, booking: u32, client: &str) -> Value {
    json!({
        "siteId": -99,
        "classId": class,
        "classRosterBookingId": booking,
        "clientId": client,
    })
}

pub(super) fn created(
    message: &str,
    at: &str,
    class: u32,
    booking: u32,
    client: &str,
) -> (String, Vec<u8>) {
    signed_notice(
        message,
        "classRosterBooking.created",
        at,
        event_data(class, booking, client),
    )
}

fn cancelled(message: &str, at: &str, class: u32, booking: u32, client: &str) -> (String, Vec<u8>) {
    signed_notice(
        message,
        "classRosterBooking.cancelled",
        at,
        event_data(class, booking, client),
    )
}

fn status(
    message: &str,
    at: &str,
    word: &str,
    (class, booking, client): (u32, u32, &str),
) -> (String, Vec<u8>) {
    let mut data = event_data(class, booking, client);
    data["signedInStatus"] = json!(word);
    signed_notice(message, "classRosterBookingStatus.updated", at, data)
}

pub(super) fn connection(moving: &Moving) -> String {
    let address = moving.view().account.unwrap().notices.address;
    address.rsplit('/').next().unwrap().to_owned()
}

pub(super) fn deliver(moving: &Moving, name: &str, notice: &(String, Vec<u8>)) -> News {
    let actor = moving.office.person(ANA);
    let ask = Ask {
        now: moving.office.now,
        ..moving.office.studio.ask(&actor)
    };
    let given = Some(notice.0.as_str().to_owned());
    let header = move |_: &str| given.clone();
    let signed: (Header<'_>, &[u8]) = (&header, &notice.1);
    crate::imports::heard::hear(
        &moving.office.studio.store,
        &moving.systems,
        &ask,
        name,
        signed,
    )
    .unwrap()
}

pub(super) fn put_key(moving: &Moving) {
    let command = HearOldSystem {
        import_id: moving.import.clone(),
        key: Some(Token(Secret::new(NEWS_KEY.to_owned()))),
    };
    moving.office.act(ANA, &command).unwrap();
}

pub(super) fn advance(moving: &mut Moving, minutes: i64) {
    let by = SignedDuration::from_mins(minutes);
    moving.office.now = moving.office.now.checked_add(by).unwrap();
}

/// One call of the imports job, which is one step.
pub(super) fn step(moving: &Moving) -> Timestamp {
    let actor = Actor::Job(OwnWork::TimedJobs);
    let ask = Ask {
        now: moving.office.now,
        ..moving.office.studio.ask(&actor)
    };
    let kept = moving.kept();
    job::run_due(kept, &moving.systems, &ask)
        .now_or_never()
        .unwrap()
        .unwrap()
}

fn practice(moving: &Moving) -> Practice {
    let asked = format!("import_id={}", moving.import);
    read(moving.office.ask::<GetPractice>(ANA, pairs(&asked)))
}

fn import_row(moving: &Moving) -> ImportRow {
    let id = moving.import.clone();
    job::change(&moving.office.studio.store, |repos| {
        repos.imports().get(&id)
    })
    .unwrap()
    .unwrap()
}

/// A studio where a class of the next week has a place taken, and read.
pub(super) fn with_studio(change: impl FnOnce(&mut Studio)) -> Moving {
    let moving = opened();
    moving.lets(change);
    moving.connects(PASSWORD).unwrap();
    moving.does(ImportWork::Fetch);
    moving.decides();
    moving.does(ImportWork::Apply);
    moving.old.asked();
    moving
}

/// Gives class 8 a booking of a client we know.
pub(super) fn add_class_eight_visit(moving: &Moving) {
    moving.lets(|studio| {
        studio.classes[2]["TotalBooked"] = json!(1);
        studio
            .visits
            .push(visit(9, (Some(8), "2027-01-13"), "100", false));
    });
}

/// The studio is ready to hear, and time has moved on from the last daily reading.
pub(super) fn ready() -> (Moving, String) {
    let mut moving = Moving::brought();
    put_key(&moving);
    let name = connection(&moving);
    advance(&mut moving, 1);
    (moving, name)
}

#[test]
fn a_notice_reads_its_class_five_minutes_later_and_asks_practice() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let bookings = moving.all()["bookings"].len();
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(moving.old.asked(), ["class/classes", "class/classvisits"]);
    assert_eq!(moving.all()["bookings"].len(), bookings + 1);
    let found = practice(&moving);
    assert_eq!(found.lines.len(), 1);
    assert_eq!(found.lines[0].line, Business::Classes);
    assert!(found.lines[0].asked >= 1);
}

#[test]
fn nothing_is_asked_before_five_minutes() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "100");
    deliver(&moving, &name, &message);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    advance(&mut moving, 4);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    advance(&mut moving, 1);
    moving.works();
    assert_eq!(moving.old.asked(), ["class/classes", "class/classvisits"]);
}

#[test]
fn two_classes_heard_within_five_minutes_go_in_one_round() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    for (message, class, booking) in [("m-one", 7, 3), ("m-two", 8, 9)] {
        let notice = created(message, &at, class, booking, "100");
        assert_eq!(deliver(&moving, &name, &notice), News::Taken);
    }
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(
        moving.old.asked(),
        ["class/classes", "class/classvisits", "class/classvisits"]
    );
    let soon = import_row(&moving).fetched.unwrap().soon.unwrap();
    assert_eq!(soon.classes.len(), 2);
}

#[test]
fn more_classes_than_fit_are_not_lost() {
    let (mut moving, name) = {
        let mut moving = with_studio(|studio| {
            for number in 100_u32..126 {
                studio.classes.push(class(number, "2027-02-01", 1));
            }
        });
        put_key(&moving);
        let name = connection(&moving);
        advance(&mut moving, 1);
        (moving, name)
    };
    let at = moving.office.now.to_string();
    for number in 100_u32..126 {
        let message = format!("m-{number}");
        let notice = created(&message, &at, number, number, "100");
        deliver(&moving, &name, &notice);
    }
    advance(&mut moving, 5);
    moving.works();
    let asked = moving.old.asked();
    let classes = asked.iter().filter(|path| *path == "class/classes").count();
    let visits = asked
        .iter()
        .filter(|path| *path == "class/classvisits")
        .count();
    assert_eq!((classes, visits), (2, 26));
}

#[test]
fn a_cancelled_booking_of_the_class_goes_and_other_classes_stay() {
    let mut moving = with_studio(|studio| {
        studio.classes[2]["TotalBooked"] = json!(1);
        studio
            .visits
            .push(visit(9, (Some(8), "2027-01-13"), "100", false));
    });
    put_key(&moving);
    let name = connection(&moving);
    advance(&mut moving, 1);
    // Class 7 still has both of its visits there, except the one that was cancelled.
    moving.lets(|studio| studio.visits.retain(|one| one["Id"] != json!(3)));
    let at = moving.office.now.to_string();
    let message = cancelled("m-cancel", &at, 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    advance(&mut moving, 5);
    moving.works();
    let of = |external: &'static str| {
        let sql = match external {
            "3" => {
                "SELECT count(*) AS n FROM import_rows WHERE part = 'bookings' AND outside_id = '3'"
            }
            _ => {
                "SELECT count(*) AS n FROM import_rows WHERE part = 'bookings' AND outside_id = '9'"
            }
        };
        moving.counts(sql)
    };
    assert_eq!(of("3"), 0);
    assert_eq!(of("9"), 1);
}

#[test]
fn a_quick_reading_leaves_the_daily_one_due_and_whole() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let old_at = moving.view().fetched_at.unwrap();
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "100");
    deliver(&moving, &name, &message);
    advance(&mut moving, 5);
    moving.works();
    let row = import_row(&moving);
    let fetched = row.fetched.clone().unwrap();
    assert_eq!(fetched.at, old_at);
    assert!(fetched.soon.is_some());
    assert_eq!(moving.view().fetched_at, Some(old_at));
    // The daily reading is due when a day has passed since it, and covers everything.
    let daily_at = old_at.checked_add(SignedDuration::from_hours(24)).unwrap();
    let wait = daily_at.duration_since(moving.office.now).as_mins();
    advance(&mut moving, wait);
    moving.works();
    let view = moving.view();
    assert_eq!(view.fetched_at, Some(moving.office.now));
    let row = import_row(&moving);
    let fetched = row.fetched.unwrap();
    for part in [
        ImportPart::People,
        ImportPart::Sessions,
        ImportPart::Bookings,
        ImportPart::PastVisits,
        ImportPart::PastSales,
    ] {
        assert!(fetched.covers.contains(&part), "{part:?}");
    }
    assert_eq!(fetched.round, row.round);
}

fn used_quick_day(moving: &Moving, asked: u32) {
    let id = moving.import.clone();
    let now = moving.office.now;
    let day = Date::constant(2027, 1, 5);
    job::change(&moving.office.studio.store, |repos| {
        let mut row = repos.imports().get(&id)?.unwrap();
        let mut fetched = row.fetched.clone().unwrap();
        fetched.soon = Some(Soon {
            at: now,
            began_at: now,
            round: row.round,
            classes: Vec::new(),
            left: Vec::new(),
            goes_on: true,
            day,
            asked,
            is_over: false,
            stopped: false,
        });
        row.fetched = Some(fetched);
        repos.imports().change(&row)?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn over_the_days_limit_nothing_is_asked_and_the_daily_reading_finds_it() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    used_quick_day(&moving, SOON_A_DAY);
    let bookings = moving.all()["bookings"].len();
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "100");
    deliver(&moving, &name, &message);
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    assert_eq!(moving.all()["bookings"].len(), bookings);
    // The daily reading the next day still finds it.
    advance(&mut moving, 1435);
    moving.works();
    assert!(
        moving
            .old
            .asked()
            .iter()
            .any(|path| path == "class/classvisits")
    );
    assert_eq!(moving.all()["bookings"].len(), bookings + 1);
}

#[test]
fn with_something_waiting_for_a_person_no_quick_reading_begins() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let people = "Client ID,First Name,Last Name,Email,Mobile Phone,Birth Date,Tags\n\
        104,Ida,Lee,ida@example.com,,,\n";
    moving.brings(ImportPart::People, people);
    moving.does(ImportWork::Read);
    assert!(
        moving
            .view()
            .counts
            .iter()
            .any(|count| count.verdict == Verdict::Create)
    );
    let bookings = moving.all()["bookings"].len();
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "100");
    deliver(&moving, &name, &message);
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    assert_eq!(moving.all()["bookings"].len(), bookings);
}

#[test]
fn no_email_and_no_money_move_with_a_quick_reading() {
    let (mut moving, name) = ready();
    let snapshot = |moving: &Moving| {
        let all = moving.all();
        ["effects", "orders", "journal_entries", "journal_lines"]
            .map(|table| all.get(table).cloned().unwrap_or_default())
    };
    let before = snapshot(&moving);
    add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    let message = created("m-safe", &at, 8, 9, "100");
    deliver(&moving, &name, &message);
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(snapshot(&moving), before);
}

#[test]
fn a_notice_of_a_class_we_do_not_know_asks_nothing() {
    let (mut moving, name) = ready();
    let at = moving.office.now.to_string();
    let message = created("m-nowhere", &at, 999, 1, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
}

#[test]
fn a_kept_notice_wakes_the_job_sooner_and_never_later() {
    let (moving, name) = ready();
    let next_of = || {
        job::change(&moving.office.studio.store, |repos| {
            repos.jobs().next(&[JobName::BringOver])
        })
        .unwrap()
    };
    let before = next_of();
    let at = moving.office.now.to_string();
    let message = created("m-wake", &at, 999, 1, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    let woke = next_of();
    let soon = moving.office.now.checked_add(SOON).unwrap();
    assert_eq!(woke, Some(soon));
    assert!(woke < before);
    // A later wake leaves it where it is.
    let far = moving
        .office
        .now
        .checked_add(SignedDuration::from_hours(2))
        .unwrap();
    job::change(&moving.office.studio.store, |repos| {
        repos.jobs().wake(JobName::BringOver, far)
    })
    .unwrap();
    assert_eq!(next_of(), woke);
}

#[test]
fn a_pass_has_the_right_visits_left_after_a_quick_reading_and_after_the_daily_one() {
    let (mut moving, name) = ready();
    let left = "SELECT uses_granted - (SELECT sum(uses) FROM entitlement_uses AS u
                  WHERE u.entitlement_id = e.entitlement_id) AS n
                FROM entitlements AS e
                WHERE e.entitlement_id IN (SELECT our_id FROM import_rows
                  WHERE part = 'passes' AND outside_id = '55')";
    let before = moving.counts(left);
    assert_eq!(before, 7);
    add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "100");
    deliver(&moving, &name, &message);
    advance(&mut moving, 5);
    moving.works();
    // The quick reading does not look at the pass again, so what it said stays.
    assert_eq!(moving.counts(left), before);
    // The old system says that the new booking took one, and the daily reading picks it up.
    moving.lets(|studio| studio.services[0]["Remaining"] = json!(6));
    advance(&mut moving, 1435);
    moving.works();
    assert_eq!(moving.counts(left), 6);
    assert_eq!(
        said_of(&moving, ImportPart::Bookings, "9")["session_id"],
        json!("8")
    );
}

#[test]
fn the_last_client_of_a_class_cancels_and_the_quick_reading_still_sweeps_it() {
    let mut moving = with_studio(|studio| {
        studio.classes[2]["TotalBooked"] = json!(1);
        studio
            .visits
            .push(visit(9, (Some(8), "2027-01-13"), "100", false));
    });
    put_key(&moving);
    let name = connection(&moving);
    advance(&mut moving, 1);
    moving.lets(|studio| {
        studio.classes[2]["TotalBooked"] = json!(0);
        studio.visits.retain(|one| one["Id"] != json!(9));
    });
    let at = moving.office.now.to_string();
    let bare = cancelled("m-cancel", &at, 8, 9, "100");
    let late = status("m-late", &at, "LateCancelled", (8, 9, "100"));
    assert_eq!(deliver(&moving, &name, &bare), News::Taken);
    assert_eq!(deliver(&moving, &name, &late), News::Taken);
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(moving.old.asked(), ["class/classes"]);
    let gone = "SELECT count(*) AS n FROM import_rows WHERE part = 'bookings' AND outside_id = '9'";
    assert_eq!(moving.counts(gone), 0);
    let found = practice(&moving);
    let cancel = found
        .differences
        .iter()
        .find(|one| one.question == PracticeQuestion::Cancel)
        .unwrap();
    assert_eq!(cancel.theirs, PracticeAnswer::CancelledLate);
}

#[test]
fn a_class_called_off_with_two_clients_is_swept_and_asks_no_cancel() {
    let (mut moving, name) = ready();
    moving.lets(|studio| {
        studio.classes[1]["IsCanceled"] = json!(true);
        studio.classes[1]["TotalBooked"] = json!(0);
        studio.visits.retain(|one| one["ClassId"] != json!(7));
    });
    let at = moving.office.now.to_string();
    for (message, booking, client) in [("m-eve", 3, "100"), ("m-flo", 4, "101")] {
        let notice = status(message, &at, "LateCancelled", (7, booking, client));
        assert_eq!(deliver(&moving, &name, &notice), News::Taken);
    }
    advance(&mut moving, 5);
    moving.works();
    assert_eq!(moving.old.asked(), ["class/classes"]);
    let sessions = "SELECT count(*) AS n FROM sessions WHERE local_on = '2027-01-06'";
    let bookings = "SELECT count(*) AS n FROM bookings";
    let view = moving.view();
    assert_eq!((view.busy, view.fault), (None, None));
    assert_eq!((moving.counts(sessions), moving.counts(bookings)), (0, 0));
    let cancels = |moving: &Moving| {
        practice(moving)
            .differences
            .iter()
            .any(|one| one.question == PracticeQuestion::Cancel)
    };
    assert!(!cancels(&moving));
    // The daily reading afterwards changes nothing more.
    advance(&mut moving, 1436);
    moving.works();
    let view = moving.view();
    assert_eq!((view.busy, view.fault), (None, None));
    assert_eq!((moving.counts(sessions), moving.counts(bookings)), (0, 0));
    assert!(!cancels(&moving));
}

#[test]
fn a_notice_during_a_quick_reading_is_read_by_the_next_one() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    for (message, class, booking) in [("m-7", 7, 3), ("m-8", 8, 9)] {
        let notice = created(message, &at, class, booking, "100");
        assert_eq!(deliver(&moving, &name, &notice), News::Taken);
    }
    advance(&mut moving, 5);
    // Begin, ask the classes, and read the bookings of class 7.
    for _ in 0..3 {
        step(&moving);
    }
    // Class 7 gets a new booking after its bookings were read, while class 8 waits.
    advance(&mut moving, 1);
    moving.lets(|studio| {
        studio
            .visits
            .push(visit(10, (Some(7), "2027-01-06"), "101", false));
    });
    let later = moving.office.now.to_string();
    let notice = created("m-late", &later, 7, 10, "101");
    assert_eq!(deliver(&moving, &name, &notice), News::Taken);
    advance(&mut moving, 1);
    step(&moving);
    moving.works();
    // Five minutes after the notice, the next quick reading reads class 7 again.
    advance(&mut moving, 4);
    moving.works();
    let found =
        "SELECT count(*) AS n FROM import_rows WHERE part = 'bookings' AND outside_id = '10'";
    assert_eq!(moving.counts(found), 1);
    let asked = moving.old.asked();
    assert_eq!(
        asked.iter().filter(|path| *path == "class/classes").count(),
        2
    );
    assert_eq!(
        asked
            .iter()
            .filter(|path| *path == "class/classvisits")
            .count(),
        3
    );
}

#[test]
fn names_decided_after_a_quick_reading_check_the_rows_again() {
    let mut moving = Moving::brought();
    put_key(&moving);
    let name = connection(&moving);
    let mut extra = pass(57, "100", 4);
    extra["Name"] = json!("Five classes");
    moving.lets(|studio| studio.services.push(extra));
    moving.does(ImportWork::Fetch);
    let pass_row = "SELECT count(*) AS n FROM import_rows
        WHERE part = 'passes' AND outside_id = '57' AND verdict = 'problem'";
    assert_eq!(moving.counts(pass_row), 1);
    moving.old.asked();
    add_class_eight_visit(&moving);
    advance(&mut moving, 1);
    let at = moving.office.now.to_string();
    let message = created("m-book-quick", &at, 8, 9, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    advance(&mut moving, 5);
    moving.works();
    let asked = moving.old.asked();
    assert!(asked.iter().any(|path| path == "class/classes"));
    assert!(asked.iter().any(|path| path == "class/classvisits"));
    let decide = DecideImportNames {
        import_id: moving.import.clone(),
        names: vec![DecidedName {
            kind: NameKind::Pass,
            plain: "five classes".to_owned(),
            decision: NameDecision::Create,
            our_id: None,
        }],
    };
    assert!(moving.office.act(ANA, &decide).is_ok());
    moving.works();
    let rows = moving.rows(ImportPart::Passes);
    let row = rows.items.into_iter().find(|row| row.outside_id == "57");
    let row = row.unwrap();
    assert_eq!(row.verdict, Verdict::Create);
    let brought = "SELECT count(*) AS n FROM import_rows
        WHERE part = 'passes' AND outside_id = '57' AND our_id IS NOT NULL";
    assert_eq!(moving.counts(brought), 0);
    let view = moving.view();
    assert_eq!((view.busy, view.fault), (None, None));
}

#[test]
fn a_quick_reading_that_stopped_leaves_its_unread_classes_for_the_next_one() {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    let at = moving.office.now.to_string();
    let notice = created("m-8", &at, 8, 9, "100");
    assert_eq!(deliver(&moving, &name, &notice), News::Taken);
    advance(&mut moving, 5);
    // Begin, and ask the classes.
    step(&moving);
    step(&moving);
    let before = import_row(&moving).fetched.unwrap().soon.unwrap();
    assert_eq!(before.classes, ["8"]);
    moving.old.changes_password();
    step(&moving);
    let row = import_row(&moving);
    assert_eq!(row.fault.as_deref(), Some("signed_out_there"));
    let soon = row.fetched.unwrap().soon.unwrap();
    assert_eq!(soon.classes.len(), 0);
    assert_eq!(soon.left, [("8".to_owned(), before.began_at)]);
    assert_eq!(soon.asked, 1);
    moving.connects("another").unwrap();
    advance(&mut moving, 5);
    moving.works();
    let found =
        "SELECT count(*) AS n FROM import_rows WHERE part = 'bookings' AND outside_id = '9'";
    assert_eq!(moving.counts(found), 1);
    let after = import_row(&moving).fetched.unwrap().soon.unwrap();
    assert_eq!(after.classes, ["8"]);
    assert_eq!(after.asked, 3);
}

fn waiting_rows(moving: &Moving) -> i64 {
    moving.counts(
        "SELECT count(*) AS n FROM import_rows
         WHERE verdict IN ('unchecked','create','link','update','gone')",
    )
}

fn assert_midway_stop_is_applied(moving: &Moving) {
    let arrived = "SELECT count(*) AS n FROM import_rows AS r
        JOIN bookings AS b ON b.booking_id = r.our_id
        WHERE r.part = 'bookings' AND r.outside_id = '10'";
    assert_eq!(moving.counts(arrived), 1);
    let cancelled = "SELECT count(*) AS n FROM import_rows
        WHERE part = 'bookings' AND outside_id = '3'";
    assert_eq!(moving.counts(cancelled), 0);
    assert_eq!(waiting_rows(moving), 0);
    let view = moving.view();
    assert_eq!((view.busy, view.fault), (None, None));
}

fn stopped_midway_with_two_classes() -> Moving {
    let (mut moving, name) = ready();
    add_class_eight_visit(&moving);
    moving.lets(|studio| {
        studio.visits[2]["Cancelled"] = json!(true);
        studio
            .visits
            .push(visit(10, (Some(7), "2027-01-06"), "102", false));
    });
    let at = moving.office.now.to_string();
    let seven = created("m-seven", &at, 7, 10, "102");
    let eight = created("m-eight", &at, 8, 9, "100");
    assert_eq!(deliver(&moving, &name, &seven), News::Taken);
    assert_eq!(deliver(&moving, &name, &eight), News::Taken);
    advance(&mut moving, 5);
    // Begin, ask the classes, and read the bookings of class 7.
    step(&moving);
    step(&moving);
    step(&moving);
    moving.old.changes_password();
    step(&moving);
    let row = import_row(&moving);
    assert_eq!(row.fault.as_deref(), Some("signed_out_there"));
    let soon = row.fetched.unwrap().soon.unwrap();
    assert_eq!(soon.classes.len(), 0);
    assert_eq!(
        soon.left,
        [
            ("7".to_owned(), soon.began_at),
            ("8".to_owned(), soon.began_at)
        ]
    );
    assert_eq!(soon.asked, 2);
    moving
}

#[test]
fn a_stopped_quick_reading_goes_on_by_itself_after_signing_in() {
    let mut moving = stopped_midway_with_two_classes();
    moving.connects("another").unwrap();
    advance(&mut moving, 5);
    moving.old.asked();
    moving.works();
    let asked = moving.old.asked();
    assert!(asked.iter().any(|path| path == "class/classes"));
    assert_eq!(
        asked
            .iter()
            .filter(|path| *path == "class/classvisits")
            .count(),
        2
    );
    assert_midway_stop_is_applied(&moving);
}

#[test]
fn a_stopped_quick_reading_lets_the_daily_one_go_on_by_itself() {
    let mut moving = stopped_midway_with_two_classes();
    moving.connects("another").unwrap();
    advance(&mut moving, 24 * 60);
    moving.old.asked();
    moving.works();
    let asked = moving.old.asked();
    assert!(asked.iter().any(|path| path == "client/clients"));
    assert_midway_stop_is_applied(&moving);
}
