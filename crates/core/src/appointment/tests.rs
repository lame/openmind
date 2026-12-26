use jiff::civil::{date, time};
use proptest::prelude::*;

use super::hours::{Hours, OpenLine, OpenOn, Opening};
use super::*;
use crate::schedule::Day;

/// Monday, eight in the morning in New York.
const NOW: &str = "2027-01-04T13:00:00Z";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn hours(from: i8, until: i8) -> Hours {
    Hours::new(time(from, 0, 0, 0), time(until, 0, 0, 0)).unwrap()
}

fn every_day(hours: Hours) -> OpenTimes {
    let lines = Day::ALL.map(|day| OpenLine {
        on: OpenOn::Every(day),
        hours,
        opening: Opening::Open,
    });
    OpenTimes(lines.to_vec())
}

fn ana() -> StaffTimes {
    StaffTimes {
        person: Id::example(1),
        open: every_day(hours(9, 12)),
        rules: TimeRules {
            notice_minutes: 0,
            start_every_minutes: 60,
            ..TimeRules::default()
        },
        taken: Vec::new(),
        booked: BTreeMap::new(),
        client: Known::New,
    }
}

fn facts(staff: Vec<StaffTimes>) -> FreeTimeFacts {
    FreeTimeFacts {
        minutes: 60,
        around: Around::default(),
        way: Way::AtOnce,
        staff,
        rooms: RoomNeed::None,
        zone: "America/New_York".parse().unwrap(),
    }
}

const TUESDAY: Date = date(2027, 1, 5);

fn on(day: Date) -> DayRange {
    DayRange { from: day, to: day }
}

fn tuesday(facts: &FreeTimeFacts) -> Vec<i8> {
    let times = free_times(facts, on(TUESDAY), at(NOW));
    times.iter().map(|one| one.slot.time.hour()).collect()
}

fn taken(from: &str, to: &str) -> Interval {
    Interval {
        start: at(from),
        end: at(to),
    }
}

#[test]
fn free_is_what_is_open_and_not_taken() {
    let busy = StaffTimes {
        taken: vec![taken("2027-01-05T15:30:00Z", "2027-01-05T15:45:00Z")],
        ..ana()
    };
    assert_eq!(tuesday(&facts(vec![ana()])), [9, 10, 11]);
    assert_eq!(tuesday(&facts(vec![busy])), [9, 11]);
    assert_eq!(tuesday(&facts(vec![])), Vec::<i8>::new());
}

#[test]
fn time_around_a_session_and_the_gap_are_kept_free() {
    // Taken from 11:00 on, New York time.
    let busy = StaffTimes {
        taken: vec![taken("2027-01-05T16:00:00Z", "2027-01-05T17:00:00Z")],
        ..ana()
    };
    assert_eq!(tuesday(&facts(vec![busy.clone()])), [9, 10]);
    let cleared = FreeTimeFacts {
        around: Around {
            before: 0,
            after: 10,
        },
        ..facts(vec![busy.clone()])
    };
    assert_eq!(tuesday(&cleared), [9]);
    let mut gap = busy;
    gap.rules.gap_minutes = 15;
    assert_eq!(tuesday(&facts(vec![gap])), [9]);
}

#[test]
fn notice_days_ahead_and_the_most_a_day_are_limits() {
    let mut late = ana();
    // 25 and a half hours from now is half past nine tomorrow.
    late.rules.notice_minutes = 25 * 60 + 30;
    assert_eq!(tuesday(&facts(vec![late])), [10, 11]);
    let mut full = ana();
    full.rules.most_a_day = Some(2);
    full.booked.insert(TUESDAY, 2);
    assert_eq!(tuesday(&facts(vec![full])), Vec::<i8>::new());
    let mut near = ana();
    near.rules.days_ahead = 1;
    let week = DayRange {
        from: date(2027, 1, 1),
        to: date(2027, 1, 10),
    };
    let times = free_times(&facts(vec![near]), week, at(NOW));
    let days: Vec<_> = times.iter().map(|one| one.slot.day.day()).collect();
    // Today's nine o'clock is still to come.
    assert_eq!(days, [4, 4, 4, 5, 5, 5]);
}

#[test]
fn a_room_must_be_free_too() {
    let small = RoomTimes {
        room: Id::example(1),
        taken: vec![taken("2027-01-05T14:00:00Z", "2027-01-05T16:00:00Z")],
    };
    let large = RoomTimes {
        room: Id::example(2),
        taken: vec![taken("2027-01-05T15:00:00Z", "2027-01-05T17:00:00Z")],
    };
    let two = FreeTimeFacts {
        rooms: RoomNeed::OneOf(vec![small, large]),
        ..facts(vec![ana()])
    };
    let times = free_times(&two, on(TUESDAY), at(NOW));
    let rooms: Vec<_> = times
        .into_iter()
        .map(|one| (one.slot.time.hour(), one.room))
        .collect();
    let expected = [(9, Some(Id::example(2))), (11, Some(Id::example(1)))];
    assert_eq!(rooms, expected);
    let none = FreeTimeFacts {
        rooms: RoomNeed::OneOf(vec![]),
        ..facts(vec![ana()])
    };
    assert_eq!(tuesday(&none), Vec::<i8>::new());
}

fn who(facts: &FreeTimeFacts) -> Vec<(Id<Person>, Way)> {
    let times = free_times(facts, on(TUESDAY), at(NOW));
    times.into_iter().map(|one| (one.staff, one.way)).collect()
}

#[test]
fn of_two_who_are_free_the_one_the_client_knows_comes_first_then_who_has_less() {
    let bo = StaffTimes {
        person: Id::example(2),
        ..ana()
    };
    let mut busy = ana();
    busy.booked.insert(TUESDAY, 1);
    let first = |staff: Vec<StaffTimes>| who(&facts(staff)).remove(0).0;
    assert_eq!(first(vec![bo.clone(), ana()]), Id::example(1));
    assert_eq!(first(vec![busy.clone(), bo.clone()]), Id::example(2));
    busy.client = Known::Before;
    assert_eq!(first(vec![busy, bo]), Id::example(1));
}

#[test]
fn new_clients_get_what_the_person_wants_for_them() {
    let with = |new_clients, client| {
        let mut one = ana();
        one.rules.new_clients = new_clients;
        one.client = client;
        let ways = who(&facts(vec![one]));
        ways.first().map(|(_, way)| *way)
    };
    let asks = NewClients::AskFirst;
    assert_eq!(with(asks, Known::New), Some(Way::AskFirst));
    assert_eq!(with(asks, Known::Before), Some(Way::AtOnce));
    assert_eq!(with(NewClients::Closed, Known::New), None);
    assert_eq!(with(NewClients::Closed, Known::Before), Some(Way::AtOnce));
    let staff_only = FreeTimeFacts {
        way: Way::StaffOnly,
        ..facts(vec![ana()])
    };
    assert_eq!(who(&staff_only), Vec::new());
}

#[test]
fn a_time_that_the_clock_skips_or_shows_twice_is_not_offered() {
    let night = StaffTimes {
        open: every_day(hours(0, 5)),
        ..ana()
    };
    let on_day = |day| {
        let mut night = night.clone();
        night.rules.days_ahead = 365;
        let times = free_times(&facts(vec![night]), on(day), at(NOW));
        times
            .iter()
            .map(|one| one.slot.time.hour())
            .collect::<Vec<_>>()
    };
    assert_eq!(on_day(date(2027, 3, 14)), [0, 1, 3, 4]);
    assert_eq!(on_day(date(2027, 11, 7)), [0, 2, 3, 4]);
    // The night is an hour short, so two hours from one o'clock end at four, after closing.
    let short = StaffTimes {
        open: every_day(hours(0, 3)),
        ..night
    };
    let long = FreeTimeFacts {
        minutes: 120,
        ..facts(vec![short.clone()])
    };
    let march = |day| {
        let mut long = long.clone();
        long.staff[0].rules.days_ahead = 365;
        free_times(&long, on(date(2027, 3, day)), at(NOW)).len()
    };
    assert_eq!([march(13), march(14)], [2, 1]);
    // Here the clock skips midnight, and the last hour still ends when the day does.
    let mut evening = facts(vec![StaffTimes {
        open: every_day(hours(22, 0)),
        ..short
    }]);
    evening.zone = "America/Santiago".parse().unwrap();
    evening.staff[0].rules.days_ahead = 365;
    let last = free_times(&evening, on(date(2027, 9, 4)), at(NOW));
    assert_eq!(last.len(), 2);
}

#[test]
fn the_closest_times_are_told_in_order() {
    let times = free_times(&facts(vec![ana()]), on(TUESDAY), at(NOW));
    let close = closest(times, at("2027-01-05T16:10:00Z"), 2);
    let close: Vec<_> = close.iter().map(|one| one.slot.time.hour()).collect();
    assert_eq!(close, [10, 11]);
}

#[test]
fn rules_that_make_no_sense_are_found() {
    assert_eq!(TimeRules::default().wrong_field(), None);
    let odd = TimeRules {
        start_every_minutes: 7,
        ..TimeRules::default()
    };
    assert_eq!(odd.wrong_field(), Some("start_every_minutes"));
    let never = TimeRules {
        most_a_day: Some(0),
        ..TimeRules::default()
    };
    assert_eq!(never.wrong_field(), Some("most_a_day"));
}

#[test]
fn a_free_time_never_meets_what_is_taken() {
    proptest!(|(
        blocks in prop::collection::vec((0_i64..1440, 1_i64..200), 0..8),
        before in 0_u16..40, after in 0_u16..40, gap in 0_u16..40,
    )| {
        let midnight = at("2027-01-05T05:00:00Z");
        let minutes = |more| later_by(midnight, more);
        let blocks: Vec<_> = blocks
            .into_iter()
            .map(|(from, long)| Interval { start: minutes(from), end: later_by(minutes(from), long) })
            .collect();
        let mut one = StaffTimes { taken: blocks.clone(), ..ana() };
        one.rules.gap_minutes = gap;
        one.rules.start_every_minutes = 15;
        let around = Around { before, after };
        let facts = FreeTimeFacts { around, ..facts(vec![one]) };
        for time in free_times(&facts, on(TUESDAY), at(NOW)) {
            let own = around.taken(&time.slot);
            for block in &blocks {
                prop_assert!(later(block.end, gap) <= own.start || later(own.end, gap) <= block.start);
            }
        }
    });
}
