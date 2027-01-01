//! A made-up year, counted twice: by the reports, and here with nothing but lists.

use std::collections::{BTreeMap, BTreeSet};

use jiff::ToSpan;
use jiff::civil::{Date, date};
use openmind_contract::reports::GetSalesReport;
use openmind_core::id::{Import, Membership, Person, Service, id_text};
use openmind_core::report::{Days, FirstVisitCounts};
use openmind_ports::database::SqlValue;

use super::*;

mod packs;
mod takings;

use packs::{Pack, made_up_packs, worth, write_packs};
use takings::{Sale, check_sales, made_up_sales, write_sales};

/// Written down, 33 is "11".
const STUDIOS: [u8; 2] = [1, 33];
/// More than fit on one page.
const CLIENTS: u64 = 130;
const TODAY: Date = date(2028, 1, 5);

/// Numbers that look like chance and are the same each time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        // Knuth's numbers for a row that is long enough.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33).checked_rem(most).unwrap()
    }

    fn pick<T: Copy, const N: usize>(&mut self, from: [T; N]) -> T {
        from[usize::try_from(self.below(u64::try_from(N).unwrap())).unwrap()]
    }

    fn client(&mut self, of: u64) -> u64 {
        CLIENTS_FROM.saturating_add(self.below(of))
    }

    fn day(&mut self) -> Date {
        let days = i64::try_from(self.below(400)).unwrap();
        date(2026, 12, 1).checked_add(days.days()).unwrap()
    }
}

fn numbered<K: Kind>(number: u64) -> Id<K> {
    id_text(K::PREFIX, number, [0; 10]).parse().unwrap()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Took,
    Private,
    CalledOff,
    /// A private session that nobody is left in.
    Dropped,
}

struct Lesson {
    studio: u8,
    service: u8,
    instructor: Option<u8>,
    day: Date,
    hour: i8,
    places: u32,
    held: Held,
    /// Who, and how it went.
    bookings: Vec<(u64, &'static str)>,
}

impl Lesson {
    fn counts(&self) -> AttendanceCounts {
        let how_many = |wanted: &[&str]| {
            let found = self.bookings.iter();
            u32::try_from(found.filter(|(_, state)| wanted.contains(state)).count()).unwrap()
        };
        // Everything here is over for more than a day, so a place nobody marked was a visit.
        let visits = how_many(&["attended", "booked"]);
        let missed = AttendanceCounts {
            no_shows: how_many(&["no_show"]),
            late_cancels: how_many(&["late_cancelled"]),
            ..AttendanceCounts::default()
        };
        match self.held {
            Held::CalledOff => AttendanceCounts {
                called_off: 1,
                ..AttendanceCounts::default()
            },
            Held::Dropped => AttendanceCounts {
                late_cancels: missed.late_cancels,
                ..AttendanceCounts::default()
            },
            Held::Private => AttendanceCounts {
                private_sessions: 1,
                private_visits: visits,
                ..missed
            },
            Held::Took => AttendanceCounts {
                classes: 1,
                places: self.places,
                class_visits: visits,
                ..missed
            },
        }
    }
}

fn sum(counts: impl Iterator<Item = AttendanceCounts>) -> AttendanceCounts {
    counts.fold(AttendanceCounts::default(), AttendanceCounts::plus)
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Visit {
    moment: String,
    day: Date,
    studio: u8,
}

/// What became of a new client.
#[derive(PartialEq, Eq)]
enum Story {
    CameBack,
    StillOpen,
    Gone,
}

impl Story {
    fn of(visits: &[Visit]) -> Self {
        let first = visits[0].day;
        let last = first.checked_add(30.days()).unwrap();
        let is_return = |one: &Visit| one.day > first && one.day <= last;
        if visits.iter().any(is_return) {
            Self::CameBack
        } else if last >= TODAY {
            Self::StillOpen
        } else {
            Self::Gone
        }
    }
}

struct Old {
    person: u64,
    day: Date,
    outcome: &'static str,
}

struct Member {
    person: u64,
    studio: u8,
    from: Date,
    until: Option<Date>,
    is_pending: bool,
}

/// Where a client belongs, if anyone said so.
fn home(person: u64) -> Option<u8> {
    match person % 6 {
        0 => Some(STUDIOS[0]),
        3 => Some(STUDIOS[1]),
        _ => None,
    }
}

struct Year {
    lessons: Vec<Lesson>,
    old: Vec<Old>,
    members: Vec<Member>,
    packs: Vec<Pack>,
    sales: Vec<Sale>,
}

fn is_off(held: Held) -> bool {
    matches!(held, Held::CalledOff | Held::Dropped)
}

fn lesson(dice: &mut Dice) -> Lesson {
    let held = match dice.below(11) {
        0 => Held::CalledOff,
        3 => Held::Dropped,
        1 | 2 => Held::Private,
        _ => Held::Took,
    };
    let mut bookings = BTreeMap::new();
    for _ in 0..dice.below(5) {
        let state = dice.pick([
            "attended",
            "attended",
            "attended",
            "no_show",
            "late_cancelled",
            "cancelled",
            "booked",
        ]);
        // Whoever cancelled late before, stays so.
        let state = if is_off(held) && state != "late_cancelled" {
            "cancelled"
        } else {
            state
        };
        bookings.insert(dice.client(CLIENTS), state);
    }
    Lesson {
        studio: dice.pick(STUDIOS),
        service: dice.pick([1, 2, 3]),
        instructor: dice.pick([None, Some(2), Some(3)]),
        day: dice.day(),
        hour: dice.pick([8, 9, 10]),
        places: dice.pick([3, 4, 5, 6]),
        held,
        bookings: bookings.into_iter().collect(),
    }
}

/// The numbers before are those of the office.
const CLIENTS_FROM: u64 = 1_000;

fn made_up() -> Year {
    let mut dice = Dice(7);
    let dice = &mut dice;
    let mut year = Year {
        lessons: (0..900).map(|_| lesson(dice)).collect(),
        old: (0..25)
            .map(|_| Old {
                person: dice.client(CLIENTS),
                day: dice.day(),
                outcome: dice.pick(["attended", "unknown", "no_show", "late_cancelled"]),
            })
            .collect(),
        members: (0..70)
            .map(|_| {
                let from = dice.day();
                let days = i64::try_from(dice.below(140)).unwrap();
                let ends = dice.below(3) > 0;
                Member {
                    person: dice.client(30),
                    studio: dice.pick(STUDIOS),
                    from,
                    until: ends.then(|| from.checked_add(days.max(1).days()).unwrap()),
                    is_pending: dice.below(8) == 0,
                }
            })
            .collect(),
        packs: Vec::new(),
        sales: Vec::new(),
    };
    year.packs = made_up_packs(dice, &year.lessons);
    year.sales = made_up_sales(dice);
    year
}

fn text(text: &str) -> SqlValue {
    SqlValue::Text(text.to_owned())
}

fn day(day: Date) -> SqlValue {
    SqlValue::Text(day.to_string())
}

fn write_lesson(tx: &impl Sql, number: u64, lesson: &Lesson) -> Result<(), DbFault> {
    let session: Id<Session> = numbered(number);
    let zone: openmind_core::zone::Zone = "America/New_York".parse().unwrap();
    let begins = zone
        .end_at(lesson.day, jiff::civil::time(lesson.hour, 0, 0, 0))
        .unwrap();
    let ends = begins.checked_add(1.hour()).unwrap();
    let option = matches!(lesson.held, Held::Private | Held::Dropped).then_some("opt_1");
    let state = if is_off(lesson.held) {
        "cancelled"
    } else {
        "finished"
    };
    tx.run(
        "INSERT INTO sessions (session_id, service_id, studio_id, starts_at, ends_at, local_on,
           local_time, capacity, state, appointment_option_id, place, version)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'studio', 1)",
        &[
            text(session.as_str()),
            text(id::<Service>(lesson.service).as_str()),
            text(id::<openmind_core::id::Studio>(lesson.studio).as_str()),
            begins.as_millisecond().into(),
            ends.as_millisecond().into(),
            day(lesson.day),
            text(&format!("{:02}:00", lesson.hour)),
            i64::from(lesson.places).into(),
            text(state),
            option.into(),
        ],
    )?;
    if let Some(instructor) = lesson.instructor {
        tx.run(
            "INSERT INTO session_staff (session_id, person_id, duty) VALUES (?, ?, 'lead')",
            &[
                text(session.as_str()),
                text(id::<Person>(instructor).as_str()),
            ],
        )?;
    }
    for (place, (person, state)) in (0..).zip(&lesson.bookings) {
        let booking: Id<Booking> = numbered(number.saturating_mul(10).saturating_add(place));
        tx.run(
            "INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source,
               created_at, version) VALUES (?, ?, ?, 'in_person', ?, 'staff', 0, 1)",
            &[
                text(booking.as_str()),
                text(session.as_str()),
                text(numbered::<Person>(*person).as_str()),
                text(state),
            ],
        )?;
    }
    Ok(())
}

fn write_rest(tx: &impl Sql, year: &Year) -> Result<(), DbFault> {
    let import: Id<Import> = id(1);
    for (number, old) in year.old.iter().enumerate() {
        tx.run(
            "INSERT INTO past_visits VALUES (?, ?, ?, 'Flow', NULL, ?, ?)",
            &[
                text(import.as_str()),
                text(&number.to_string()),
                text(numbered::<Person>(old.person).as_str()),
                day(old.day),
                text(old.outcome),
            ],
        )?;
    }
    for (number, member) in (1_u64..).zip(&year.members) {
        let person: Id<Person> = numbered(member.person);
        let state = match member.until {
            _ if member.is_pending => "pending",
            Some(until) if until <= TODAY => "ended",
            Some(_) => "ending",
            None => "active",
        };
        tx.run(
            "INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id,
               studio_id, state, terms_json, anchor_day, started_on, next_bill_on, end_on, created_at, version)
             VALUES (?1, ?2, ?2, 'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
               ?3, ?4, '{}', 1, ?5, ?5, ?6, 0, 1)",
            &[
                text(numbered::<Membership>(number).as_str()),
                text(person.as_str()),
                text(id::<openmind_core::id::Studio>(member.studio).as_str()),
                text(state),
                day(member.from),
                member.until.map(|day| day.to_string()).as_deref().into(),
            ],
        )?;
    }
    Ok(())
}

impl Year {
    fn office(&self) -> Office {
        let mut office = Office::open();
        office.studio.script(
            r#"INSERT INTO services (service_id, kind, slug, copy_json, minutes, default_capacity, delivery, version)
               VALUES ('svc_00000000010000000000000000', 'class', 'a', '{"en":{"name":"Flow"}}', 60, 5, 'in_person', 1),
                 ('svc_00000000020000000000000000', 'class', 'b', '{"en":{"name":"Yin"}}', 60, 5, 'in_person', 1),
                 ('svc_00000000030000000000000000', 'class', 'c', '{"en":{"name":"Core"}}', 60, 5, 'in_person', 1);
               INSERT INTO products VALUES ('prd_00000000010000000000000000',
                 'mer_00000000010000000000000000', 'membership', '{}', '{}', 'none', NULL, NULL, 1, 1, NULL);
               INSERT INTO appointment_options VALUES ('opt_1', 'svc_00000000010000000000000000',
                 'prd_00000000010000000000000000', '{}', 60, 1, 'studio', 0, 0, 'at_once', 'after', NULL,
                 'never', 1, 1, NULL);
               INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round,
                 started_by, started_at)
               VALUES ('imp_00000000010000000000000000', 'mer_00000000010000000000000000',
                 'stu_00000000010000000000000000', 'csv', 'not_yet', 'moved', 1,
                 'per_00000000010000000000000000', 0);"#,
        );
        let written: Result<(), DbFault> = office.studio.store.0.transact(|tx| {
            for person in (0..CLIENTS).map(|nth| CLIENTS_FROM.saturating_add(nth)) {
                tx.run(
                    "INSERT INTO people (person_id, given_name, family_name, home_studio_id, state, created_at, updated_at)
                     VALUES (?, 'Client', ?, ?, 'active', 0, 0)",
                    &[
                        text(numbered::<Person>(person).as_str()),
                        text(&person.to_string()),
                        home(person)
                            .map(|studio| id::<openmind_core::id::Studio>(studio).to_string())
                            .as_deref()
                            .into(),
                    ],
                )?;
            }
            for (number, lesson) in (1_u64..).zip(&self.lessons) {
                write_lesson(tx, number, lesson)?;
            }
            write_rest(tx, self)?;
            write_packs(tx, self)?;
            write_sales(tx, self)
        });
        written.unwrap();
        office.now = "2028-01-05T17:00:00Z".parse().unwrap();
        office
    }

    fn counts(&self, studios: &[u8], days: Days) -> AttendanceCounts {
        let there = self.lessons.iter();
        let there =
            there.filter(|lesson| studios.contains(&lesson.studio) && has(days, lesson.day));
        sum(there.map(Lesson::counts))
    }

    /// Every visit of every client, the earliest first.
    fn visits(&self) -> BTreeMap<u64, Vec<Visit>> {
        let here = self.lessons.iter().flat_map(|lesson| {
            let came = lesson.bookings.iter();
            let came = came.filter(|(_, state)| ["attended", "booked"].contains(state));
            came.map(|(person, _)| {
                let visit = Visit {
                    moment: format!("{}{:02}:00", lesson.day, lesson.hour),
                    day: lesson.day,
                    studio: lesson.studio,
                };
                (*person, visit)
            })
        });
        let old = self.old.iter();
        let old = old.filter(|old| ["attended", "unknown"].contains(&old.outcome));
        let old = old.map(|old| {
            let visit = Visit {
                moment: old.day.to_string(),
                day: old.day,
                studio: 1,
            };
            (old.person, visit)
        });
        let mut all: BTreeMap<u64, Vec<Visit>> = BTreeMap::new();
        for (person, visit) in here.chain(old) {
            all.entry(person).or_default().push(visit);
        }
        for visits in all.values_mut() {
            visits.sort();
        }
        all
    }

    fn new_clients(&self, studios: &[u8], days: Days) -> FirstVisitCounts {
        let mut stories = Vec::new();
        for visits in self.visits().values() {
            let first = &visits[0];
            // Two at the same moment are both the first.
            let is_here = visits
                .iter()
                .any(|one| one.moment == first.moment && studios.contains(&one.studio));
            if is_here && has(days, first.day) {
                stories.push(Story::of(visits));
            }
        }
        let how_many = |wanted: &[Story]| {
            let found = stories.iter().filter(|story| wanted.contains(story));
            u32::try_from(found.count()).unwrap()
        };
        FirstVisitCounts {
            new_clients: how_many(&[Story::CameBack, Story::StillOpen, Story::Gone]),
            came_back: how_many(&[Story::CameBack]),
            still_open: how_many(&[Story::StillOpen]),
        }
    }

    /// Who is a member on a day.
    fn members(&self, studios: &[u8], day: Date) -> BTreeSet<u64> {
        let rows = self.members.iter().filter(|member| {
            studios.contains(&member.studio)
                && !member.is_pending
                && member.from <= day
                && member.until.is_none_or(|until| day < until)
        });
        rows.map(|member| member.person).collect()
    }

    fn joined_and_left(&self, studios: &[u8], days: Days) -> (usize, usize) {
        let (mut joined, mut left) = (BTreeSet::new(), BTreeSet::new());
        let mut day = days.from();
        while day <= days.until() {
            let now = self.members(studios, day);
            let before = self.members(studios, day.yesterday().unwrap());
            joined.extend(now.difference(&before).copied());
            left.extend(before.difference(&now).copied());
            day = day.tomorrow().unwrap();
        }
        (joined.len(), left.len())
    }
}

fn has(days: Days, day: Date) -> bool {
    (days.from()..=days.until()).contains(&day)
}

fn after_line(last: &ReportPerson) -> String {
    let ReportPerson {
        on_day, person_id, ..
    } = last;
    format!("&after_day={on_day}&after_person_id={person_id}")
}

/// Everyone behind a number, page by page.
fn everyone(office: &Office, number: &str, days: &str) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    let mut after = String::new();
    loop {
        let asked = format!("number={number}&{days}{after}");
        let page: ReportPeople = read(office.ask::<ListReportPeople>(ANA, pairs(&asked)));
        let last = page.items.last();
        after = last.map_or_else(String::new, after_line);
        found.extend(
            page.items
                .into_iter()
                .map(|line| (line.family_name, line.times)),
        );
        if !page.has_more {
            return found;
        }
    }
}

fn asked_of(studios: &[u8], days: Days) -> String {
    let asked = asked(&days.from().to_string(), &days.until().to_string());
    match studios {
        [one] => format!(
            "{asked}&studio_id={}",
            id::<openmind_core::id::Studio>(*one)
        ),
        _ => asked,
    }
}

fn times(lines: &[(String, u32)]) -> u32 {
    lines.iter().map(|line| line.1).sum()
}

fn check_attendance(year: &Year, office: &Office, studios: &[u8], days: Days) {
    let asked = asked_of(studios, days);
    let shown = attendance(office, &asked);
    let expected = year.counts(studios, days);
    let by_service = shown.by_service.iter().map(|line| line.sum.counts);
    let by_month = shown.by_month.iter().map(|line| line.sum.counts);
    assert_eq!(
        [shown.total.counts, sum(by_service), sum(by_month)],
        [expected; 3],
        "{asked}"
    );
    let before = year.counts(studios, days.before().unwrap());
    assert_eq!(shown.before.sum.counts, before, "before {asked}");
    for (number, expected) in [
        ("class_visits", expected.class_visits),
        ("private_visits", expected.private_visits),
        ("no_shows", expected.no_shows),
        ("late_cancels", expected.late_cancels),
    ] {
        let found = everyone(office, number, &asked);
        assert_eq!(times(&found), expected, "{number} {asked}");
    }
}

fn check_retention(year: &Year, office: &Office, studios: &[u8], days: Days) {
    let asked = asked_of(studios, days);
    let shown = retention(office, &asked);
    let stay = shown.total;
    let news = year.new_clients(studios, days);
    assert_eq!(stay.first_visits.counts, news, "{asked}");
    let (joined, left) = year.joined_and_left(studios, days);
    let at_end = year.members(studios, days.until()).len();
    let members = [stay.members_joined, stay.members_left, stay.members_at_end];
    let members = members.map(|n| usize::try_from(n).unwrap());
    assert_eq!(members, [joined, left, at_end], "{asked}");
    let lost = year.lost(studios, days);
    assert_eq!(
        usize::try_from(shown.passes_ended).unwrap(),
        lost.len(),
        "{asked}"
    );
    let known = news.came_back.checked_add(news.still_open).unwrap();
    for (number, expected) in [
        ("new_clients", news.new_clients),
        ("came_back", news.came_back),
        ("still_open", news.still_open),
        ("did_not_come_back", news.new_clients.abs_diff(known)),
        ("members_joined", stay.members_joined),
        ("members_left", stay.members_left),
        ("pass_ended", shown.passes_ended),
    ] {
        let found = everyone(office, number, &asked);
        let names: BTreeSet<_> = found.iter().map(|line| &line.0).collect();
        let lengths = [found.len(), names.len()];
        let expected = usize::try_from(expected).unwrap();
        assert_eq!(lengths, [expected; 2], "{number} {asked}, nobody twice");
    }
}

#[test]
fn the_reports_match_a_count_by_hand() {
    let year = made_up();
    let office = year.office();
    let mut dice = Dice(11);
    let mut ranges = vec![
        (date(2027, 1, 1), date(2027, 12, 31)),
        (date(2027, 12, 1), date(2027, 12, 31)),
        (date(2027, 3, 1), date(2027, 3, 31)),
        (date(2027, 12, 20), date(2028, 1, 3)),
    ];
    for _ in 0..12 {
        let (one, other) = (dice.day(), dice.day());
        let (from, until) = (one.min(other), one.max(other).min(date(2028, 1, 3)));
        ranges.extend(Days::new(from, until).map(|_| (from, until)));
    }
    for range in ranges {
        let days = Days::new(range.0, range.1).unwrap();
        for studios in [&STUDIOS[..], &STUDIOS[..1], &STUDIOS[1..]] {
            check_attendance(&year, &office, studios, days);
            check_retention(&year, &office, studios, days);
            check_sales(&year, &office, studios, days);
        }
    }
}

fn the_same<Q: Query>(office: &Office, asked: &str) {
    let whole = office.ask::<Q>(ANA, pairs(asked)).unwrap().body;
    for at_once in [1, 40, 1_000_000] {
        let (answer, rounds) = office.ask_in_pieces::<Q>(ANA, pairs(asked), at_once);
        assert_eq!(answer.unwrap().body, whole, "{asked}, {at_once} at once");
        assert_eq!(rounds > 1, at_once < 1000, "{asked}, {rounds} rounds");
    }
}

#[test]
fn a_report_that_is_read_in_pieces_says_the_same() {
    let year = made_up();
    let office = year.office();
    for range in [
        (date(2027, 1, 1), date(2027, 12, 31)),
        (date(2027, 12, 20), date(2028, 1, 3)),
    ] {
        let days = Days::new(range.0, range.1).unwrap();
        for studios in [&STUDIOS[..], &STUDIOS[1..]] {
            let asked = asked_of(studios, days);
            the_same::<GetAttendance>(&office, &asked);
            the_same::<GetRetention>(&office, &asked);
            the_same::<GetSalesReport>(&office, &asked);
            for number in [
                "new_clients",
                "came_back",
                "did_not_come_back",
                "still_open",
                "pass_ended",
            ] {
                the_same::<ListReportPeople>(&office, &format!("number={number}&{asked}"));
            }
        }
    }
}

#[test]
fn a_list_can_be_narrowed_down_and_goes_on_where_it_stopped() {
    let year = made_up();
    let office = year.office();
    let days = asked("2027-01-01", "2027-12-31");
    let shown = attendance(&office, &days);
    for (field, lines) in [
        ("service_id", &shown.by_service),
        ("instructor_id", &shown.by_instructor),
    ] {
        assert!(lines.len() > 1);
        for line in lines {
            let asked = format!("{days}&{field}={}", line.id);
            let came = times(&everyone(&office, "visits", &asked));
            let counts = line.sum.counts;
            let visits = counts.class_visits.checked_add(counts.private_visits);
            assert_eq!(Some(came), visits, "{}", line.name);
        }
    }
    let stay = retention(&office, &days);
    let of_lines: u32 = stay
        .by_service
        .iter()
        .map(|line| line.sum.counts.new_clients)
        .sum();
    let brought = stay.brought.counts.new_clients;
    assert!(brought > 0);
    let all = stay.total.first_visits.counts.new_clients;
    assert_eq!(of_lines.checked_add(brought), Some(all));
    let first: ReportPeople =
        read(office.ask::<ListReportPeople>(ANA, pairs(&format!("number=visits&{days}"))));
    let after = format!("number=visits&{days}{}", after_line(&first.items[3]));
    let rest: ReportPeople = read(office.ask::<ListReportPeople>(ANA, pairs(&after)));
    // The page after begins four lines later, so it also has four that the first one has not.
    let both = first.items.len().abs_diff(4);
    assert!(first.has_more && rest.items[..both] == first.items[4..]);
}

#[test]
fn a_manager_of_one_studio_who_asks_for_all_gets_that_one() {
    let year = made_up();
    let office = year.office();
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let days = Days::new(date(2027, 1, 1), date(2027, 12, 31)).unwrap();
    let asked = asked_of(&STUDIOS, days);
    let own: AttendanceReport = read(office.ask::<GetAttendance>(BO, pairs(&asked)));
    assert_eq!(own.total.counts, year.counts(&STUDIOS[..1], days));
    assert_ne!(own.total.counts, year.counts(&STUDIOS, days));
    let own: RetentionReport = read(office.ask::<GetRetention>(BO, pairs(&asked)));
    let lost = year.lost(&STUDIOS[..1], days).len();
    assert_eq!(usize::try_from(own.passes_ended).unwrap(), lost);
}
