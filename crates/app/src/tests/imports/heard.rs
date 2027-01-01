//! The notices that the old system sends of bookings and cancels.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::imports::{
    ConnectOldSystem, DisconnectOldSystem, GetPractice, HearOldSystem, OldNotices, Practice,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::business::Business;
use openmind_core::id::{Connection, Id};
use openmind_core::import::notice::{Notice, NoticeKind};
use openmind_core::linked::LinkState;
use openmind_core::practice::{PracticeAnswer, PracticeQuestion};
use openmind_core::secret::Secret;
use openmind_core::signed::sign_text_in_base64;
use openmind_ports::repos::old_notices::{HeardSums, OldBooking};
use openmind_testkit::mindbody::{NEWS_KEY, PASSWORD, notice as signed_notice};
use serde_json::{Value, json};

use super::direct::{client, pass, said_of, visit};
use super::*;
use crate::action::Said;
use crate::checkout::news::News;
use crate::imports::heard::Header;
use crate::run::execute;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn notice(kind: NoticeKind, at: Timestamp, booking: &str) -> Notice {
    Notice {
        kind,
        class: Some("c1".to_owned()),
        person: Some("p1".to_owned()),
        booking: Some(booking.to_owned()),
        at,
        late: None,
        places: Some(12),
        taken: Some(5),
    }
}

/// Keeps a booked notice of this class and client, heard at that moment.
pub(super) fn keep_for(moving: &Moving, class: &str, person: &str, now: Timestamp) -> bool {
    let notice = Notice {
        kind: NoticeKind::Booked,
        class: Some(class.to_owned()),
        person: Some(person.to_owned()),
        booking: Some("b-answer".to_owned()),
        at: now,
        late: None,
        places: None,
        taken: None,
    };
    job::change(&moving.office.studio.store, |repos| {
        repos
            .old_notices()
            .keep(&moving.import, ("m-answer", &notice), now)
    })
    .unwrap()
}

fn keep(moving: &Moving, message: &str, notice: &Notice, now: &str) -> bool {
    let now = at(now);
    let store = &moving.office.studio.store;
    job::change(store, |repos| {
        repos
            .old_notices()
            .keep(&moving.import, (message, notice), now)
    })
    .unwrap()
}

fn keep_unknown(moving: &Moving, message: &str, fields: &[String], now: &str) -> bool {
    let now = at(now);
    let store = &moving.office.studio.store;
    job::change(store, |repos| {
        repos
            .old_notices()
            .keep_unknown(&moving.import, (message, fields), now)
    })
    .unwrap()
}

fn of(moving: &Moving, booking: &OldBooking<'_>) -> Vec<Notice> {
    let store = &moving.office.studio.store;
    job::change(store, |repos| {
        repos.old_notices().of(&moving.import, booking)
    })
    .unwrap()
}

fn sums(moving: &Moving) -> HeardSums {
    let store = &moving.office.studio.store;
    job::change(store, |repos| repos.old_notices().sums(&moving.import)).unwrap()
}

fn forget(moving: &Moving, most: u32) -> bool {
    let store = &moving.office.studio.store;
    job::change(store, |repos| {
        repos.old_notices().forget(&moving.import, most)
    })
    .unwrap()
}

fn marks(moving: &Moving, outside_id: &str, now: &str) {
    let now = at(now);
    let store = &moving.office.studio.store;
    job::change(store, |repos| {
        repos.old_notices().miss(&moving.import, outside_id, now)
    })
    .unwrap();
}

fn finds(moving: &Moving, outside_id: &str) {
    let store = &moving.office.studio.store;
    job::change(store, |repos| {
        repos.old_notices().found(&moving.import, outside_id)
    })
    .unwrap();
}

#[test]
fn the_same_message_twice_counts_once() {
    let moving = Moving::begin();
    let first = notice(NoticeKind::Booked, at("2027-01-05T10:00:00Z"), "b1");
    let second = notice(NoticeKind::Booked, at("2027-01-05T11:00:00Z"), "b1");
    assert!(keep(&moving, "m1", &first, "2027-01-05T12:00:00Z"));
    assert!(!keep(&moving, "m1", &second, "2027-01-05T12:05:00Z"));
    let found = of(
        &moving,
        &OldBooking {
            id: "b1",
            class: Some("c1"),
            person: Some("p1"),
        },
    );
    assert_eq!(found, [first]);
    assert_eq!(sums(&moving).last_at, Some(at("2027-01-05T12:00:00Z")));
}

#[test]
fn a_booking_finds_its_notices_by_their_number() {
    let moving = Moving::begin();
    let mine = notice(NoticeKind::Booked, at("2027-01-05T10:00:00Z"), "b1");
    let other = notice(NoticeKind::Cancelled, at("2027-01-05T11:00:00Z"), "b2");
    assert!(keep(&moving, "m1", &mine, "2027-01-05T12:00:00Z"));
    assert!(keep(&moving, "m2", &other, "2027-01-05T12:00:00Z"));
    let found = of(
        &moving,
        &OldBooking {
            id: "b1",
            class: None,
            person: None,
        },
    );
    assert_eq!(found, [mine]);
    let other = of(
        &moving,
        &OldBooking {
            id: "b1",
            class: Some("c2"),
            person: None,
        },
    );
    assert_eq!(other, []);
}

#[test]
fn a_booking_finds_its_notices_by_class_and_person_when_numbers_differ() {
    let moving = Moving::begin();
    let mine = notice(NoticeKind::Booked, at("2027-01-05T10:00:00Z"), "b-other");
    assert!(keep(&moving, "m1", &mine, "2027-01-05T12:00:00Z"));
    let known = OldBooking {
        id: "b1",
        class: Some("c1"),
        person: Some("p1"),
    };
    assert_eq!(of(&moving, &known), [mine]);
    let half = OldBooking {
        id: "b1",
        class: Some("c1"),
        person: None,
    };
    assert_eq!(of(&moving, &half), []);
}

#[test]
fn a_notice_of_another_known_row_is_left_out() {
    let moving = Moving::begin();
    let theirs = notice(NoticeKind::Booked, at("2027-01-05T10:00:00Z"), "b-known");
    let mine = notice(NoticeKind::Booked, at("2027-01-05T11:00:00Z"), "b-free");
    assert!(keep(&moving, "m1", &theirs, "2027-01-05T12:00:00Z"));
    assert!(keep(&moving, "m2", &mine, "2027-01-05T12:00:00Z"));
    let import = moving.import.as_str().to_owned();
    let added: Result<(), DbFault> = moving.office.studio.store.0.transact(|tx| {
        tx.run(
            "INSERT INTO import_rows (import_id, part, outside_id, who, record_json, record_hash,
               troubles_json, verdict, sort, round)
             VALUES (?, 'bookings', 'b-known', 'p1', '{}', 'h', '[]', 'unchecked', 's', 1)",
            &[import.as_str().into()],
        )?;
        Ok(())
    });
    added.unwrap();
    let found = of(
        &moving,
        &OldBooking {
            id: "b1",
            class: Some("c1"),
            person: Some("p1"),
        },
    );
    assert_eq!(found, [mine]);
}

#[test]
fn sums_show_unknowns_and_unheard_bookings() {
    let moving = Moving::begin();
    let booked = notice(NoticeKind::Booked, at("2027-01-05T10:00:00Z"), "b1");
    assert!(keep(&moving, "m1", &booked, "2027-01-05T12:00:00Z"));
    let fields = vec![
        "eventData.clientEmail".to_owned(),
        "eventData.siteId".to_owned(),
    ];
    assert!(keep_unknown(&moving, "m2", &fields, "2027-01-05T12:30:00Z"));
    marks(&moving, "b9", "2027-01-05T13:00:00Z");
    marks(&moving, "b9", "2027-01-05T13:30:00Z");
    let heard = sums(&moving);
    assert_eq!(heard.last_at, Some(at("2027-01-05T12:30:00Z")));
    assert_eq!((heard.unknown, heard.unheard), (1, 1));
    assert_eq!(heard.last_unheard_at, Some(at("2027-01-05T13:00:00Z")));
    assert_eq!(heard.unknown_fields, fields);
    finds(&moving, "b9");
    let heard = sums(&moving);
    assert_eq!((heard.unheard, heard.last_unheard_at), (0, None));
}

#[test]
fn forget_empties_both_tables() {
    let moving = Moving::begin();
    let booked = notice(NoticeKind::Booked, at("2027-01-05T10:00:00Z"), "b1");
    assert!(keep(&moving, "m1", &booked, "2027-01-05T12:00:00Z"));
    assert!(keep_unknown(
        &moving,
        "m2",
        &["eventData.siteId".to_owned()],
        "2027-01-05T12:00:00Z"
    ));
    marks(&moving, "b9", "2027-01-05T13:00:00Z");
    assert!(forget(&moving, 100));
    assert!(!forget(&moving, 100));
    assert_eq!(sums(&moving), HeardSums::default());
    assert_eq!(
        of(
            &moving,
            &OldBooking {
                id: "b1",
                class: Some("c1"),
                person: Some("p1"),
            }
        ),
        []
    );
}

fn event_data(class: u32, booking: u32, client: &str) -> Value {
    json!({
        "siteId": -99,
        "classId": class,
        "classRosterBookingId": booking,
        "clientId": client,
    })
}

pub(crate) fn created(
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

pub(crate) fn connection(moving: &Moving) -> String {
    let address = moving.view().account.unwrap().notices.address;
    address.rsplit('/').next().unwrap().to_owned()
}

fn notices_of(moving: &Moving) -> OldNotices {
    moving.view().account.unwrap().notices
}

fn signed(moving: &Moving, name: &str, signature: Option<&str>, body: &[u8]) -> News {
    let actor = moving.office.person(ANA);
    let ask = Ask {
        now: moving.office.now,
        ..moving.office.studio.ask(&actor)
    };
    let given = signature.map(str::to_owned);
    let header = move |_: &str| given.clone();
    let signed: (Header<'_>, &[u8]) = (&header, body);
    crate::imports::heard::hear(
        &moving.office.studio.store,
        &moving.systems,
        &ask,
        name,
        signed,
    )
    .unwrap()
}

pub(crate) fn deliver(moving: &Moving, name: &str, notice: &(String, Vec<u8>)) -> News {
    signed(moving, name, Some(notice.0.as_str()), &notice.1)
}

fn hear_command(moving: &Moving, key: Option<&str>) -> HearOldSystem {
    HearOldSystem {
        import_id: moving.import.clone(),
        key: key.map(|key| Token(Secret::new(key.to_owned()))),
    }
}

fn paste(moving: &Moving, key: Option<&str>) -> Outcome {
    moving.office.act(ANA, &hear_command(moving, key))
}

pub(crate) fn put_key(moving: &Moving, key: &str) {
    paste(moving, Some(key)).unwrap();
}

pub(crate) fn kept_notices(moving: &Moving) -> usize {
    moving.all().get("old_notices").map_or(0, Vec::len)
}

fn practice(moving: &Moving) -> Practice {
    let asked = format!("import_id={}", moving.import);
    read(moving.office.ask::<GetPractice>(ANA, pairs(&asked)))
}

fn add_guest(moving: &Moving, id: &str, name: &str, booking: u32) {
    moving.lets(|studio| {
        studio.clients.push(client(id, (name, "Guest"), None));
        studio.classes[2]["TotalBooked"] = json!(1);
        studio
            .visits
            .push(visit(booking, (Some(8), "2027-01-13"), id, false));
        studio
            .services
            .push(pass(booking.saturating_add(60), id, 9));
    });
}

#[test]
fn only_a_genuine_signed_notice_is_heard() {
    let moving = Moving::brought();
    let name = connection(&moving);
    let store = &moving.office.studio.store;
    assert!(crate::imports::heard::is_there(store, &name).unwrap());
    let booking = created("m1", "2027-01-05T13:00:00Z", 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &booking), News::NobodyHere);
    assert_eq!(kept_notices(&moving), 0);
    put_key(&moving, NEWS_KEY);
    assert_eq!(
        signed(&moving, &name, Some("sha256=AAAA"), &booking.1),
        News::NotGenuine
    );
    let mut changed = booking.1.clone();
    changed.extend_from_slice(b" ");
    assert_eq!(
        signed(&moving, &name, Some(booking.0.as_str()), &changed),
        News::NotGenuine
    );
    assert_eq!(signed(&moving, &name, None, &booking.1), News::NotGenuine);
    assert_eq!(kept_notices(&moving), 0);
}

#[test]
fn a_removed_or_unknown_account_is_nobody() {
    let moving = Moving::brought();
    let name = connection(&moving);
    let store = &moving.office.studio.store;
    put_key(&moving, NEWS_KEY);
    let booking = created("m1", "2027-01-05T13:00:00Z", 7, 3, "100");
    let disconnect = DisconnectOldSystem {
        import_id: moving.import.clone(),
    };
    moving.office.act(ANA, &disconnect).unwrap();
    assert!(!crate::imports::heard::is_there(store, &name).unwrap());
    assert_eq!(deliver(&moving, &name, &booking), News::NobodyHere);
    let unknown = "con_00000000000000000000000000";
    assert!(!crate::imports::heard::is_there(store, unknown).unwrap());
    assert_eq!(deliver(&moving, unknown, &booking), News::NobodyHere);
}

#[test]
fn another_site_is_taken_and_a_repeated_notice_counts_once() {
    let moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let other_site = signed_notice(
        "m-other",
        "classRosterBooking.created",
        "2027-01-05T13:00:00Z",
        json!({
            "siteId": -98,
            "classId": 7,
            "classRosterBookingId": 3,
            "clientId": "100",
        }),
    );
    assert_eq!(deliver(&moving, &name, &other_site), News::Taken);
    assert_eq!(kept_notices(&moving), 0);
    let one = created("m1", "2027-01-05T13:00:00Z", 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &one), News::Taken);
    assert_eq!(deliver(&moving, &name, &one), News::Taken);
    assert_eq!(kept_notices(&moving), 1);
}

#[test]
fn an_unknown_shape_counts_its_fields_and_keeps_no_values() {
    let moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let unknown = json!({
        "messageId": "m-unknown",
        "eventId": "classRosterBooking.created",
        "eventInstanceOriginationDateTime": "2027-01-05T13:05:00Z",
        "eventData": {
            "siteId": -99,
            "clientFirstName": "Zelda",
            "clientEmail": "zelda@example.com",
        },
    });
    let body = serde_json::to_vec(&unknown).unwrap();
    let key = Secret::new(NEWS_KEY.to_owned());
    let signature = sign_text_in_base64(&key, &body).unwrap();
    let header = format!("sha256={signature}");
    assert_eq!(signed(&moving, &name, Some(&header), &body), News::Taken);
    let heard = sums(&moving);
    assert_eq!(heard.unknown, 1);
    assert!(
        heard
            .unknown_fields
            .contains(&"eventData.clientEmail".to_owned())
    );
    assert!(
        heard
            .unknown_fields
            .contains(&"eventData.clientFirstName".to_owned())
    );
    for row in moving.all().values().flatten() {
        assert!(
            !row.contains("Zelda") && !row.contains("zelda@example.com"),
            "{row}"
        );
    }
}

#[test]
fn a_notice_gives_a_new_booking_its_time_and_the_practice_answers_it() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    assert_eq!(practice(&moving).lines, []);
    add_guest(&moving, "103", "Hal", 9);
    let at = moving.office.now.to_string();
    let message = created("m-book", &at, 8, 9, "103");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    moving.after_hours(24);
    moving.works();
    let found = practice(&moving);
    let [line] = &found.lines[..] else {
        panic!("{:?}", found.lines);
    };
    assert_eq!((line.line, line.asked), (Business::Classes, 1));
}

#[test]
fn a_cancel_uses_the_status_notice_and_a_bare_cancel_asks_nothing() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    moving.after_hours(24);
    moving.lets(|studio| studio.visits.retain(|one| one["Id"] != json!(3)));
    let message = status(
        "m-late",
        "2027-01-06T10:00:00Z",
        "LateCancelled",
        (7, 3, "100"),
    );
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    moving.works();
    let found = practice(&moving);
    let cancel = found
        .differences
        .iter()
        .find(|one| one.question == PracticeQuestion::Cancel)
        .unwrap();
    assert_eq!(cancel.theirs, PracticeAnswer::CancelledLate);
    assert_eq!(cancel.ours, PracticeAnswer::CancelledInTime);

    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    moving.after_hours(24);
    moving.lets(|studio| studio.visits.retain(|one| one["Id"] != json!(3)));
    let bare = cancelled("m-bare", "2027-01-06T10:00:00Z", 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &bare), News::Taken);
    moving.works();
    assert_eq!(practice(&moving).lines, []);
}

#[test]
fn notices_in_any_order_use_the_second_booking_time() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    moving.lets(|studio| {
        studio.classes[2]["TotalBooked"] = json!(1);
        studio
            .visits
            .push(visit(10, (Some(8), "2027-01-13"), "102", false));
    });
    let cancel = cancelled("m-cancel", "2027-01-05T12:50:00Z", 8, 10, "102");
    let first = created("m-book-1", "2027-01-05T12:40:00Z", 8, 10, "102");
    let second = created("m-book-2", "2027-01-05T13:00:00Z", 8, 10, "102");
    for message in [&cancel, &second, &first] {
        assert_eq!(deliver(&moving, &name, message), News::Taken);
    }
    moving.after_hours(24);
    moving.works();
    let found = practice(&moving);
    let booking = found
        .differences
        .iter()
        .find(|one| one.question == PracticeQuestion::Booking)
        .unwrap();
    assert_eq!(booking.at, at("2027-01-05T13:00:00Z"));
}

#[test]
fn a_booking_without_a_notice_is_counted_and_quiet_after_two_days() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    add_guest(&moving, "103", "Hal", 9);
    moving.after_hours(24);
    moving.works();
    let heard = notices_of(&moving);
    assert_eq!((heard.unheard, heard.is_quiet), (1, false));
    moving.after_hours(24);
    assert!(notices_of(&moving).is_quiet);
    let name = connection(&moving);
    let message = created("m-late-comer", "2027-01-05T14:00:00Z", 8, 9, "103");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    moving.after_hours(24);
    moving.works();
    assert_eq!(notices_of(&moving).unheard, 0);
}

#[test]
fn a_class_that_is_over_asks_no_booking_without_a_notice() {
    let mut moving = Moving::brought();
    add_guest(&moving, "103", "Hal", 9);
    moving.after_hours(1);
    put_key(&moving, NEWS_KEY);
    for _ in 0..10 {
        moving.after_hours(24);
        moving.works();
    }
    let heard = notices_of(&moving);
    assert_eq!((heard.unheard, heard.is_quiet), (0, false));
}

#[test]
fn a_cancel_after_a_rebooking_is_the_one_that_counts() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    add_guest(&moving, "103", "Hal", 9);
    let booked_at = moving.office.now.to_string();
    let booked = created("m-booked", &booked_at, 8, 9, "103");
    assert_eq!(deliver(&moving, &name, &booked), News::Taken);
    moving.after_hours(24);
    moving.works();
    // Cancelled in time, and booked again, before the next reading.
    let early = status(
        "m-early",
        "2027-01-06T15:00:00Z",
        "EarlyCancelled",
        (8, 9, "103"),
    );
    let again = created("m-again", "2027-01-06T16:00:00Z", 8, 9, "103");
    assert_eq!(deliver(&moving, &name, &early), News::Taken);
    assert_eq!(deliver(&moving, &name, &again), News::Taken);
    moving.after_hours(24);
    moving.works();
    moving.lets(|studio| {
        let visit = studio
            .visits
            .iter_mut()
            .find(|one| one["Id"] == json!(9))
            .unwrap();
        visit["LateCancelled"] = json!(true);
    });
    let late = status(
        "m-late",
        "2027-01-08T10:00:00Z",
        "LateCancelled",
        (8, 9, "103"),
    );
    assert_eq!(deliver(&moving, &name, &late), News::Taken);
    moving.after_hours(24);
    moving.works();
    let found = practice(&moving);
    let cancel = found
        .differences
        .iter()
        .find(|one| one.question == PracticeQuestion::Cancel)
        .unwrap();
    assert_eq!(
        (&cancel.theirs, cancel.at),
        (&PracticeAnswer::CancelledLate, at("2027-01-08T10:00:00Z"))
    );
}

#[test]
fn a_key_pasted_after_the_last_reading_does_not_count_unheard() {
    let mut moving = Moving::brought();
    moving.after_hours(1);
    put_key(&moving, NEWS_KEY);
    add_guest(&moving, "103", "Hal", 9);
    moving.after_hours(23);
    moving.works();
    let heard = notices_of(&moving);
    assert_eq!((heard.unheard, heard.is_quiet), (0, false));
}

#[test]
fn a_notice_without_a_row_does_no_harm() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let bookings = moving.all()["bookings"].len();
    let message = created("m-nowhere", "2027-01-05T13:00:00Z", 7, 999, "102");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    moving.after_hours(24);
    moving.works();
    assert_eq!(moving.all()["bookings"].len(), bookings);
    assert_eq!(practice(&moving).lines, []);
    assert_eq!(notices_of(&moving).unheard, 0);
}

#[test]
fn a_file_that_says_when_it_was_booked_wins_over_a_notice() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let message = created("m-time", "2027-01-05T13:00:00Z", 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    let file = "Client ID,Class ID,Class Name,Class Date,Start Time,Status,Visit ID,Pass ID,Booked At\n\
        100,7,Flow,1/6/2027,6:00 PM,Booked,3,55,1/5/2027 4:30 AM\n";
    moving.brings(ImportPart::Bookings, file);
    moving.does(ImportWork::Read);
    moving.does(ImportWork::Apply);
    let expected = at("2027-01-05T09:30:00Z").to_string();
    assert_eq!(
        said_of(&moving, ImportPart::Bookings, "3")["booked_at"],
        json!(expected)
    );
    moving.after_hours(24);
    moving.works();
    assert_eq!(
        said_of(&moving, ImportPart::Bookings, "3")["booked_at"],
        json!(expected)
    );
}

#[test]
fn a_class_the_studio_called_off_asks_no_cancel() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    moving.after_hours(24);
    moving.lets(|studio| {
        studio.classes[1]["IsCanceled"] = json!(true);
        studio.classes[1]["TotalBooked"] = json!(0);
        studio.visits.retain(|one| one["ClassId"] != json!(7));
    });
    for (message, booking, client) in [("m-eve", 3, "100"), ("m-flo", 4, "101")] {
        let notice = status(
            message,
            "2027-01-06T10:00:00Z",
            "LateCancelled",
            (7, booking, client),
        );
        assert_eq!(deliver(&moving, &name, &notice), News::Taken);
    }
    moving.works();
    assert_eq!(practice(&moving).lines, []);
    assert_eq!(notices_of(&moving).unheard, 0);
}

#[test]
fn hearing_notices_and_reading_sends_nothing_and_moves_no_money() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let snapshot = |moving: &Moving| {
        let all = moving.all();
        ["effects", "orders", "journal_entries", "journal_lines"]
            .map(|table| all.get(table).cloned().unwrap_or_default())
    };
    let before = snapshot(&moving);
    add_guest(&moving, "103", "Hal", 9);
    let message = created("m-safe", "2027-01-05T13:00:00Z", 8, 9, "103");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    moving.after_hours(24);
    moving.works();
    assert_eq!(snapshot(&moving), before);
}

#[test]
fn only_whoever_runs_the_company_pastes_a_valid_key() {
    let moving = Moving::brought();
    let refused = moving
        .office
        .act(BO, &hear_command(&moving, Some(NEWS_KEY)));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(!notices_of(&moving).has_key);
    assert_eq!(
        wrong(paste(&moving, Some("short"))),
        [("key".to_owned(), FieldCode::WrongForm)]
    );
    assert!(!notices_of(&moving).has_key);
    put_key(&moving, NEWS_KEY);
    assert!(notices_of(&moving).has_key);
}

#[test]
fn a_key_is_not_kept_in_the_clear_and_without_one_it_is_forgotten() {
    let moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let kept = moving.all();
    assert!(kept.values().flatten().all(|row| !row.contains(NEWS_KEY)));
    paste(&moving, None).unwrap();
    assert!(!notices_of(&moving).has_key);
}

fn connect_elsewhere(moving: &Moving, site: &str) {
    let connect = ConnectOldSystem {
        site: site.to_owned().into(),
        ..moving.wish(PASSWORD)
    };
    let actor = moving.office.person(ANA);
    let access = Secret::new("a-token-from-there".to_owned());
    let said = Said::OldSystem(access);
    let ask = Ask {
        now: moving.office.now,
        outside: Some(&said),
        ..moving.office.studio.ask(&actor)
    };
    let input = serde_json::to_string(&connect).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some("a-key-of-one-press"),
    };
    execute::<ConnectOldSystem>(&moving.office.studio.store, &ask, sent).unwrap();
}

#[test]
fn reconnecting_keeps_the_key_and_disconnecting_forgets_it() {
    let moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    moving.connects(PASSWORD).unwrap();
    assert!(notices_of(&moving).has_key);
    connect_elsewhere(&moving, "-98");
    assert!(!notices_of(&moving).has_key);
    put_key(&moving, NEWS_KEY);
    let id: Id<Connection> = connection(&moving).parse().unwrap();
    let disconnect = DisconnectOldSystem {
        import_id: moving.import.clone(),
    };
    moving.office.act(ANA, &disconnect).unwrap();
    let row = job::change(&moving.office.studio.store, |repos| {
        repos.connections().old_account_by(&id)
    })
    .unwrap()
    .unwrap();
    assert_eq!((row.state, row.sealed), (LinkState::Removed, None));
    assert!(!crate::imports::heard::is_there(&moving.office.studio.store, id.as_str()).unwrap());
}

#[test]
fn undoing_the_import_leaves_no_notice_behind() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let message = created("m-undo", "2027-01-05T13:00:00Z", 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    assert_eq!(kept_notices(&moving), 1);
    add_guest(&moving, "103", "Hal", 9);
    moving.after_hours(24);
    moving.works();
    let all = moving.all();
    assert_eq!(all.get("unheard_bookings").map_or(0, Vec::len), 1);
    assert!(moving.does_undo());
    let all = moving.all();
    assert_eq!(all.get("old_notices").map_or(0, Vec::len), 0);
    assert_eq!(all.get("unheard_bookings").map_or(0, Vec::len), 0);
}

#[test]
fn what_was_heard_is_forgotten_sixty_days_after_the_move() {
    let mut moving = Moving::brought();
    put_key(&moving, NEWS_KEY);
    let name = connection(&moving);
    let at = moving.office.now.to_string();
    let message = created("m-old", &at, 7, 3, "100");
    assert_eq!(deliver(&moving, &name, &message), News::Taken);
    add_guest(&moving, "103", "Hal", 9);
    moving.after_hours(24);
    moving.works();
    let all = moving.all();
    assert_eq!(all.get("old_notices").map_or(0, Vec::len), 1);
    assert_eq!(all.get("unheard_bookings").map_or(0, Vec::len), 1);
    moving.moves("Gus pays.");
    let moved_at = job::change(&moving.office.studio.store, |repos| {
        Ok(repos
            .imports()
            .get(&moving.import)?
            .and_then(|row| row.moved_at))
    })
    .unwrap()
    .unwrap();
    let later = moved_at
        .checked_add(SignedDuration::from_hours(60 * 24 + 1))
        .unwrap();
    moving.at(&later.to_string());
    let all = moving.all();
    assert_eq!(all.get("old_notices").map_or(0, Vec::len), 0);
    assert_eq!(all.get("unheard_bookings").map_or(0, Vec::len), 0);
}
