//! The notices that the old system sends of bookings and cancels.

use jiff::Timestamp;
use openmind_core::import::notice::{Notice, NoticeKind};
use openmind_ports::repos::old_notices::{HeardSums, OldBooking};

use super::*;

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
