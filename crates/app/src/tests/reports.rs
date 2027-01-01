//! Reports, over the real SQL. A made-up year is counted a second time in plain Rust.

mod beside;
mod email;
mod year;

use openmind_contract::bookings::{BookForClient, BookingMade, CheckIn, MarkNoShow};
use openmind_contract::passes::{EndPass, GivePass};
use openmind_contract::reports::{
    AttendanceReport, GetAttendance, GetRetention, ListReportPeople, ReportPeople, ReportPerson,
    RetentionReport,
};
use openmind_core::access::Permission;
use openmind_core::id::{Booking, Session};
use openmind_core::report::AttendanceCounts;

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, CY, Office, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

fn asked(from: &str, until: &str) -> String {
    format!("from={from}&until={until}")
}

fn attendance(office: &Office, days: &str) -> AttendanceReport {
    read(office.ask::<GetAttendance>(ANA, pairs(days)))
}

fn retention(office: &Office, days: &str) -> RetentionReport {
    read(office.ask::<GetRetention>(ANA, pairs(days)))
}

fn behind(office: &Office, number: &str, days: &str) -> Vec<(String, u32, String)> {
    let asked = format!("number={number}&{days}");
    let people: ReportPeople = read(office.ask::<ListReportPeople>(ANA, pairs(&asked)));
    let lines = people.items.into_iter();
    lines
        .map(|line| (line.given_name, line.times, line.on_day.to_string()))
        .collect()
}

fn line(name: &str, times: u32, day: &str) -> (String, u32, String) {
    (name.to_owned(), times, day.to_owned())
}

impl Desk {
    fn has(&self, person: u8, session: &Id<Session>) -> Id<Booking> {
        let made: BookingMade = read(self.act(
            CY,
            &BookForClient {
                session_id: session.clone(),
                person_id: id(person),
                ..BookForClient::example()
            },
        ));
        made.booking_id
    }

    fn came(&self, booking_id: Id<Booking>) {
        let studio_id = id(1);
        let check_in = CheckIn {
            studio_id,
            booking_id,
        };
        assert!(self.act(CY, &check_in).is_ok());
    }

    fn office(&self) -> &Office {
        &self.classes.office
    }
}

#[test]
fn a_day_at_the_studio_is_counted_once_it_is_over() {
    let mut desk = Desk::open();
    let class = desk.class("2027-01-05", 4);
    let [eve, flo, _] = [EVE, FLO, GUS].map(|person| desk.has(person, &class));
    let day = asked("2027-01-05", "2027-01-05");
    let nothing = attendance(desk.office(), &day);
    assert_eq!(nothing.total.counts, AttendanceCounts::default());
    assert_eq!(nothing.total.filled_percent, None);

    desk.at("2027-01-05T23:10:00Z");
    desk.came(eve);
    let missing = MarkNoShow {
        studio_id: id(1),
        booking_id: flo,
    };
    assert!(desk.act(CY, &missing).is_ok());
    desk.at("2027-01-06T00:30:00Z");
    is_a_first_evening(&attendance(desk.office(), &day));

    // A day later whoever was not checked in did not come.
    desk.at("2027-01-07T02:00:00Z");
    desk.classes.work();
    let settled = attendance(desk.office(), &day).total.counts;
    assert_eq!((settled.no_shows, settled.not_marked), (2, 0));
    let missed = behind(desk.office(), "no_shows", &day);
    let expected = [line("Gus", 1, "2027-01-05"), line("Flo", 1, "2027-01-05")];
    assert_eq!(missed, expected);
}

/// One came, one did not, and of one it is not known yet.
fn is_a_first_evening(evening: &AttendanceReport) {
    let counts = AttendanceCounts {
        classes: 1,
        places: 4,
        class_visits: 1,
        no_shows: 1,
        not_marked: 1,
        ..AttendanceCounts::default()
    };
    assert_eq!(evening.total.counts, counts);
    assert_eq!(evening.total.filled_percent, Some(25));
    assert_eq!(evening.before.sum.counts, AttendanceCounts::default());
    let by_time = &evening.by_time[0];
    assert_eq!((by_time.weekday, by_time.time.as_str()), (1, "18:00"));
    assert_eq!(evening.by_service[0].sum.counts, counts);
    assert_eq!(evening.by_instructor[0].name, "Bo Eng");
    assert_eq!(evening.by_month[0].month, "2027-01");
}

#[test]
fn whoever_booked_counts_as_there_where_nobody_is_marked() {
    let mut desk = Desk::open();
    let trusting = openmind_core::booking::policy::BookingPolicy {
        no_show: openmind_core::booking::policy::MissedRule::DoNotMark,
        ..Default::default()
    };
    assert!(desk.rules(trusting).is_ok());
    let class = desk.class("2027-01-05", 4);
    desk.has(EVE, &class);
    desk.at("2027-01-07T02:00:00Z");
    desk.classes.work();
    let day = asked("2027-01-05", "2027-01-05");
    let counts = attendance(desk.office(), &day).total.counts;
    assert_eq!((counts.class_visits, counts.not_marked), (1, 0));
    assert_eq!(
        retention(desk.office(), &day)
            .total
            .first_visits
            .counts
            .new_clients,
        1
    );
}

#[test]
fn a_new_client_came_back_only_on_a_later_day() {
    let mut desk = Desk::open();
    let [first, later] = ["2027-01-05", "2027-01-08"].map(|day| desk.class(day, 4));
    let [eve, flo] = [EVE, FLO].map(|person| desk.has(person, &first));
    let again = desk.has(EVE, &later);
    desk.at("2027-01-05T23:10:00Z");
    desk.came(eve);
    desk.came(flo);
    desk.at("2027-01-08T23:10:00Z");
    desk.came(again);
    desk.at("2027-01-09T14:00:00Z");
    let month = asked("2027-01-01", "2027-01-31");
    let sum = retention(desk.office(), &month).total.first_visits;
    assert_eq!((sum.counts.new_clients, sum.counts.came_back), (2, 1));
    assert_eq!(
        (sum.counts.still_open, sum.came_back_percent),
        (1, Some(100))
    );
    assert_eq!(
        behind(desk.office(), "still_open", &month),
        [line("Flo", 1, "2027-01-05")]
    );
    assert_eq!(
        behind(desk.office(), "visits", &month),
        [line("Eve", 2, "2027-01-08"), line("Flo", 1, "2027-01-05")]
    );

    desk.at("2027-02-05T14:00:00Z");
    let sum = retention(desk.office(), &month).total.first_visits;
    assert_eq!(
        (sum.counts.still_open, sum.came_back_percent),
        (0, Some(50))
    );
    let gone = behind(desk.office(), "did_not_come_back", &month);
    assert_eq!(gone, [line("Flo", 1, "2027-01-05")]);
    let february = retention(desk.office(), &asked("2027-02-01", "2027-02-28"));
    assert_eq!(february.total.first_visits.counts.new_clients, 0);
    assert_eq!(february.before.sum.first_visits, sum, "January, whole");
}

#[test]
fn a_pass_is_over_with_its_last_visit_or_its_last_day() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    desk.give_pass(FLO, 5);
    let class = desk.class("2027-01-05", 4);
    let [eve, flo] = [EVE, FLO].map(|person| desk.has(person, &class));
    desk.at("2027-01-05T23:10:00Z");
    desk.came(eve);
    desk.came(flo);
    let month = asked("2027-01-01", "2027-01-31");
    let over = |desk: &Desk| behind(desk.office(), "pass_ended", &month);
    assert_eq!(over(&desk), [line("Eve", 1, "2027-01-05")]);

    // The passes are good until the end of January.
    desk.at("2027-02-04T14:00:00Z");
    desk.classes.work();
    let expected = [line("Flo", 1, "2027-01-31"), line("Eve", 1, "2027-01-05")];
    assert_eq!(over(&desk), expected);
    assert_eq!(retention(desk.office(), &month).passes_ended, 2);

    let gift = GivePass {
        person_id: id(EVE),
        product_id: id(1),
    };
    assert!(desk.act(ANA, &gift).is_ok());
    assert_eq!(
        over(&desk),
        [line("Flo", 1, "2027-01-31")],
        "Eve has a new one"
    );
}

#[test]
fn a_visit_that_is_given_back_does_not_end_the_pass_and_one_taken_away_did_not_end() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    let class = desk.class("2027-01-08", 4);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.cancel(EVE, &made.booking_id);
    desk.at("2027-02-04T14:00:00Z");
    let month = asked("2027-01-01", "2027-01-31");
    let over = |desk: &Desk| behind(desk.office(), "pass_ended", &month);
    assert_eq!(over(&desk), [line("Eve", 1, "2027-01-31")]);
    let end = EndPass { pass_id: id(EVE) };
    assert_eq!(code(desk.act(ANA, &end)), None);
    assert_eq!(over(&desk), []);
}

#[test]
fn each_sees_the_reports_of_their_own_studios() {
    let office = Office::open();
    let month = asked("2027-01-01", "2027-01-31");
    let look = |person: u8, more: &str| {
        code(office.ask::<GetAttendance>(person, pairs(&format!("{month}{more}"))))
    };
    let not_allowed = Some(ProblemCode::NotAllowed);
    assert_eq!(look(BO, ""), not_allowed);
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let (own, other) = (
        format!("&studio_id={}", id::<openmind_core::id::Studio>(1)),
        format!("&studio_id={}", id::<openmind_core::id::Studio>(33)),
    );
    assert_eq!(look(BO, ""), None);
    assert_eq!(look(BO, &own), None);
    assert_eq!(look(BO, &other), not_allowed);
    let nowhere = format!("&studio_id={}", id::<openmind_core::id::Studio>(99));
    assert_eq!(look(ANA, &nowhere), Some(ProblemCode::NotFound));
}

#[test]
fn a_bookkeeper_sees_the_numbers_and_no_names() {
    let office = Office::open();
    let month = asked("2027-01-01", "2027-01-31");
    assert!(office.give(ANA, CY, Role::Bookkeeper, None).is_ok());
    let numbers = office.ask::<GetAttendance>(CY, pairs(&month));
    assert_eq!(code(numbers), None);
    let asked = format!("number=visits&{month}");
    let names = |person| code(office.ask::<ListReportPeople>(person, pairs(&asked)));
    assert_eq!(names(CY), Some(ProblemCode::NotAllowed));
    assert_eq!(names(ANA), None);
    assert!(
        Role::ALL.iter().all(|role| {
            role.holds(Permission::ReportsView) == role.holds(Permission::MoneyView)
        })
    );
}

#[test]
fn a_report_is_about_a_day_to_a_year() {
    let office = Office::open();
    for (from, until) in [("2027-01-02", "2027-01-01"), ("2026-01-01", "2027-01-02")] {
        let refused = office.ask::<GetAttendance>(ANA, pairs(&asked(from, until)));
        assert_eq!(wrong(refused)[0].0, "until");
    }
    let refused = office.ask::<GetAttendance>(ANA, pairs(&asked("2027-01-06", "2027-01-31")));
    assert_eq!(wrong(refused)[0].0, "from", "it has not come yet");
    let month = asked("2027-01-01", "2027-01-31");
    for (more, field) in [
        (
            "members_left&service_id=svc_00000000010000000000000000",
            "service_id",
        ),
        ("visits&after_day=2027-01-01", "after_day"),
    ] {
        let asked = format!("{month}&number={more}");
        let refused = office.ask::<ListReportPeople>(ANA, pairs(&asked));
        assert_eq!(wrong(refused)[0].0, field);
    }
    // Of a month that has begun, as many days of the one before.
    let report = attendance(&office, &month);
    assert_eq!(report.until.to_string(), "2027-01-05");
    let before = report.before;
    let days = [before.from, before.until].map(|day| day.to_string());
    assert_eq!(days, ["2026-12-01", "2026-12-05"]);
}
