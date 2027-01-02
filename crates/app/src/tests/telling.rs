//! What people are told by email about what they booked.

use futures_util::FutureExt;
use jiff::{SignedDuration, ToSpan};
use openmind_contract::appointments::{MoveAppointment, MoveAppointmentForClient, OptionStaff};
use openmind_contract::bookings::{BookForClient, BookingMade, CancelForClient, WhenFull};
use openmind_contract::instructors::SetInstructor;
use openmind_contract::people::{
    AddContact, ContactAdded, ContactAddress, MakeMainContact, RemoveContact,
};
use openmind_contract::requests::{AnswerRequest, AppointmentRequested, RequestAnswer};
use openmind_contract::telling::{GetMyReminders, Reminders, SetMyReminders};
use openmind_core::access::OwnWork;
use openmind_core::booking::policy::{BookingPolicy, FeeFor, LateRule, WithoutPass};
use openmind_core::id::{Booking, Session};
use openmind_ports::effects::Lanes;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::FaultKind;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::apart::Asking;
use super::booking::{Desk, EVE, FLO, GUS};
use super::cards::{no_apps, no_cards};
use super::courses::Course;
use super::office::{ANA, BO, CY, Office, wrong};
use super::private::{ELEVEN, NINE, Private};
use super::schedule::{cancel, change};
use super::second_factor::read;
use super::*;
use crate::effects::{self, Outside};
use crate::jobs;

/// Where there is nobody but the staff.
pub fn give_bo_an_address(office: &Office) {
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email',
           'bo@example.com', 1);",
    );
}

/// Bo gives sessions, Eve and Flo have an address, and Gus is Eve's child without one.
pub fn give_addresses(office: &Office) {
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email', 'bo@example.com', 1),
           ('cnt_00000000050000000000000000', 'per_00000000050000000000000000', 'email', 'eve@example.com', 1),
           ('cnt_00000000060000000000000000', 'per_00000000060000000000000000', 'email', 'flo@example.com', 1);
         INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
         VALUES ('per_00000000050000000000000000', 'per_00000000070000000000000000', 1, 1);",
    );
}

/// Runs our own jobs and then what is due, at that time.
pub(super) fn post(office: &Office, now: Timestamp, mail: &Mailbox) {
    post_and_text(office, now, (mail, &Phones::default()));
}

/// The same with a phone network, for a studio that sends texts.
pub fn post_and_text(office: &Office, now: Timestamp, (mail, phones): (&Mailbox, &Phones)) {
    let actor = Actor::Job(OwnWork::TimedJobs);
    let ask = Ask {
        now,
        ..office.studio.ask(&actor)
    };
    jobs::run_at_once(&office.studio.store, &ask).unwrap();
    send(office, now, (mail, phones), None);
}

/// All of it, or only for so long. Answers whether that was enough.
fn send(
    office: &Office,
    now: Timestamp,
    (mail, phones): (&Mailbox, &Phones),
    most: Option<SignedDuration>,
) -> bool {
    let asking = Asking::at(&office.studio, now);
    let has_copy = office.studio.beside.begun.get() > 0;
    let outside = Outside {
        store: &office.studio.store,
        clock: &SetClock::at(now),
        pause: &SetClock::at(now),
        secrets: &office.studio.secrets,
        ids: &office.studio.ids,
        messages: mail,
        files: &MemoryFiles::default(),
        accounts: &no_cards(),
        apps: &no_apps(),
        texting: phones,
        videos: &VideoShelf::default(),
        rooms: &LiveHouse::default(),
        entropy: &CountedBytes::default(),
        websites: &SomeWebsites::default(),
        old_sides: &openmind_ports::moving::NoOldInstances,
        copy: has_copy.then_some(&asking),
    };
    let Some(most) = most else {
        effects::run_due(outside).now_or_never().unwrap().unwrap();
        return true;
    };
    let sent = effects::run_some(outside, most).now_or_never();
    sent.unwrap().unwrap()
}

/// What arrives in the next two minutes, which are over then.
pub fn mail(office: &mut Office) -> Vec<OutgoingMessage> {
    let mail = Mailbox::default();
    let later = office
        .now
        .checked_add(SignedDuration::from_mins(2))
        .unwrap();
    office.now = later;
    post(office, later, &mail);
    mail.sent.into_inner()
}

pub fn mail_at(office: &Office, now: &str) -> Vec<OutgoingMessage> {
    let mail = Mailbox::default();
    post(office, now.parse().unwrap(), &mail);
    mail.sent.into_inner()
}

pub fn to(mail: &[OutgoingMessage]) -> Vec<&str> {
    let mut to: Vec<_> = mail.iter().map(|one| one.to.as_str()).collect();
    to.sort_unstable();
    to
}

fn desk() -> Desk {
    let desk = Desk::open();
    give_addresses(&desk.classes.office);
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 10);
    }
    desk
}

#[test]
fn what_is_sent_between_two_jobs_ends_in_time_and_the_rest_stays() {
    let desk = desk();
    let class = desk.class("2027-01-08", 3);
    for person in [EVE, FLO, GUS] {
        assert!(desk.book(person, &class).is_ok());
    }
    let office = &desk.classes.office;
    // The same once more, as if for others.
    office.studio.script(
        "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         SELECT 'eff_9' || substr(effect_id, 6), kind, effect_json, class, once_key || 'b', repeat, lane || 'b', state,
           run_after, give_up_at, created_at FROM effects WHERE state = 'waiting'",
    );
    let later = office
        .now
        .checked_add(SignedDuration::from_mins(2))
        .unwrap();
    let mail = Mailbox::default();
    let sends = |most| send(office, later, (&mail, &Phones::default()), Some(most));
    let left = || {
        let sql = "SELECT count(*) AS n FROM effects WHERE state = 'waiting'";
        office.studio.count(sql)
    };
    let all = left();
    assert!(all > 3, "more than one round");
    assert!(!sends(SignedDuration::ZERO), "it was not enough");
    assert_eq!(left(), all.saturating_sub(3));
    assert!(sends(SignedDuration::from_secs(10)));
    assert_eq!(left(), 0);
    assert!(!mail.sent.borrow().is_empty());
}

impl Desk {
    fn mail(&mut self) -> Vec<OutgoingMessage> {
        mail(&mut self.classes.office)
    }

    fn booked(&self, person: u8, day: &str) -> (Id<Session>, Id<Booking>) {
        let class = self.class(day, 1);
        let made: BookingMade = read(self.book(person, &class));
        (class, made.booking_id)
    }
}

#[test]
fn a_booking_is_confirmed_with_the_time_the_place_and_a_calendar_file() {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    let mail = desk.mail();
    assert_eq!(to(&mail), ["eve@example.com"]);
    let text = &mail[0].text;
    assert!(mail[0].subject.starts_with("You are booked: "), "{text}");
    assert!(mail[0].subject.ends_with("Friday, January 8 at 6:00 PM"));
    for part in [
        "Hi Eve,",
        "Friday, January 8, 6:00 PM to 7:00 PM",
        "Big room, 1 Harbour Street, Harbour",
        "https://www.google.com/maps/search/?api=1&query=1%20Harbour%20Street%2C%20Harbour",
        "You can cancel for free until Friday, January 8 at 6:00 AM.",
        "\n\nYour bookings: https://studio.example/bookings\n\nHarbour Yoga\n",
    ] {
        assert!(text.contains(part), "{part} is missing in {text}");
    }
    let calendar = mail[0].calendar.as_deref().unwrap();
    assert!(calendar.contains("DTSTART:20270108T230000Z\r\n"));
    assert!(calendar.contains("DTEND:20270109T000000Z\r\n"));
    assert_eq!(desk.mail(), [], "it is told once");
}

fn studio() -> Id<openmind_core::id::Studio> {
    id(1)
}

/// The one link to our pages in it.
fn leads_to(mail: &OutgoingMessage, page: &str) {
    let pages: Vec<_> = mail.text.split("https://studio.example/").skip(1).collect();
    assert_eq!(pages.len(), 1, "{}", mail.text);
    assert_eq!(pages[0].split_whitespace().next(), Some(page));
}

#[test]
fn an_email_has_no_links_before_anyone_knows_where_the_pages_are() {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    desk.classes
        .office
        .studio
        .script("DELETE FROM own_address;");
    let mail = desk.mail();
    assert!(mail[0].text.ends_with("\n\nHarbour Yoga\n"));
    assert!(!mail[0].text.contains("Your bookings"));
}

#[test]
fn what_is_over_within_a_minute_is_not_told_as_if_it_were_still_so() {
    let mut desk = desk();
    let (_, booking) = desk.booked(EVE, "2027-01-08");
    desk.cancel(EVE, &booking);
    let mail = desk.mail();
    assert_eq!(mail.len(), 1);
    assert!(mail[0].subject.starts_with("Your booking is cancelled: "));
    assert_eq!(mail[0].calendar, None);
    assert!(!mail[0].text.contains("used up"));
}

#[test]
fn a_late_cancel_says_that_the_visit_is_lost() {
    let mut desk = desk();
    let (_, booking) = desk.booked(EVE, "2027-01-08");
    desk.at("2027-01-08T20:00:00Z");
    desk.mail();
    desk.cancel(EVE, &booking);
    assert!(desk.mail()[0].text.contains("so the visit is used up."));
}

#[test]
fn a_late_cancel_with_a_fee_names_the_fee() {
    let mut desk = desk();
    let rules = BookingPolicy {
        late_cancel: LateRule::Fee,
        late_fee: openmind_core::money::Cents::new(1_500).unwrap(),
        fee_for: FeeFor::Everyone,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(rules).is_ok());
    let (_, booking) = desk.booked(EVE, "2027-01-08");
    desk.at("2027-01-08T20:00:00Z");
    desk.mail();
    desk.cancel(EVE, &booking);
    let text = desk.mail()[0].text.clone();
    assert!(text.contains("The fee is $15.00. It is charged"), "{text}");
    assert!(!text.contains("used up"));
}

#[test]
fn whoever_moves_up_hears_of_it_and_an_offer_says_until_when() {
    let mut desk = desk();
    let (class, booking) = desk.booked(EVE, "2027-01-08");
    desk.wait(FLO, &class);
    let waiting = desk.mail();
    assert_eq!(to(&waiting), ["eve@example.com"], "waiting is no news");
    desk.cancel(EVE, &booking);
    let mail = desk.mail();
    assert_eq!(to(&mail), ["eve@example.com", "flo@example.com"]);
    let flo = mail.iter().find(|one| one.to.as_str() == "flo@example.com");
    assert!(flo.unwrap().subject.starts_with("You have a place now: "));

    let (class, booking) = desk.booked(EVE, "2027-01-09");
    desk.wait(FLO, &class);
    // After the last moment to cancel for free, they are asked first.
    desk.at("2027-01-09T12:00:00Z");
    desk.cancel(EVE, &booking);
    let mail = desk.mail();
    let flo = mail.iter().find(|one| one.to.as_str() == "flo@example.com");
    let flo = flo.unwrap();
    assert!(flo.subject.starts_with("A place is free for you: "));
    assert!(
        flo.text
            .contains("It is kept for you until Saturday, January 9 at 8:00 AM.")
    );
    leads_to(flo, "bookings");
}

#[test]
fn everyone_hears_of_a_new_time_and_of_the_end_but_not_of_more_places() {
    let mut desk = desk();
    let (class, _) = desk.booked(EVE, "2027-01-08");
    desk.mail();
    let mut plan = desk.classes.plan("18:00");
    plan.capacity = 5.into();
    let more = desk.act(ANA, &change(class.clone(), "2027-01-08", plan.clone(), 1));
    assert!(more.is_ok());
    assert_eq!(desk.mail(), []);
    plan.time = "19:30".into();
    assert!(
        desk.act(ANA, &change(class.clone(), "2027-01-08", plan, 2))
            .is_ok()
    );
    let moved = desk.mail();
    assert!(moved[0].subject.starts_with("Your booking has changed: "));
    assert!(moved[0].text.contains("7:30 PM to 8:30 PM"));
    let file = moved[0].calendar.as_deref().unwrap();
    assert!(file.contains("SEQUENCE:3\r\n"), "{file}");
    assert!(desk.act(ANA, &cancel(class)).is_ok());
    let gone = desk.mail();
    assert!(gone[0].subject.starts_with("Cancelled by the studio: "));
    assert!(gone[0].text.contains("the visit is back on it"));
}

#[test]
fn a_guardian_hears_for_a_child_and_in_their_own_language() {
    let mut desk = desk();
    desk.classes.office.studio.script(
        "UPDATE people SET locale = 'es-US' WHERE person_id = 'per_00000000050000000000000000'",
    );
    desk.booked(GUS, "2027-01-08");
    let mail = desk.mail();
    assert_eq!(to(&mail), ["eve@example.com"]);
    let text = &mail[0].text;
    assert!(
        text.starts_with("Hola Eve,\n\nReserva confirmada:"),
        "{text}"
    );
    assert!(text.contains("\nPara Gus Hill\nviernes 8 de enero, de 6:00 p. m. a 7:00 p. m."));
    assert!(text.contains("a las 6:00 a. m.\n"), "one full stop: {text}");
}

#[test]
fn nobody_is_told_of_what_a_studio_books_while_it_is_not_live() {
    let mut desk = desk();
    let script = |sql: &'static str| desk.classes.office.studio.script(sql);
    script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    let class = desk.class("2027-01-08", 2);
    let by_desk = BookForClient {
        studio_id: id(1),
        session_id: class,
        person_id: id(EVE),
        when_full: WhenFull::Refuse,
        ..BookForClient::example()
    };
    assert!(desk.act(CY, &by_desk).is_ok());
    script("UPDATE merchants SET state = 'live', live_from_at = 1");
    assert_eq!(desk.mail(), []);
    // The reminder of it does come.
    let day_before = mail_at(&desk.classes.office, "2027-01-07T23:00:01Z");
    assert_eq!(to(&day_before), ["eve@example.com"]);
}

#[test]
fn someone_who_left_is_told_nothing() {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    desk.classes.office.studio.script(
        "UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000050000000000000000'",
    );
    assert_eq!(desk.mail(), []);
}

#[test]
fn a_letter_that_did_not_go_out_is_sent_again_with_the_same_news() {
    let desk = desk();
    desk.booked(EVE, "2027-01-08");
    let mail = Mailbox::default();
    mail.faults.borrow_mut().push(FaultKind::Down);
    let office = &desk.classes.office;
    let at = |minutes: i64| office.now.checked_add(minutes.minutes()).unwrap();
    post(office, at(2), &mail);
    assert_eq!(mail.sent.borrow().len(), 0);
    post(office, at(5), &mail);
    post(office, at(9), &mail);
    assert_eq!(mail.sent.borrow().len(), 1);
}

#[test]
fn a_reminder_comes_a_day_before_and_once() {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    desk.mail();
    let office = &desk.classes.office;
    // The class begins on Friday at six in the evening.
    assert_eq!(mail_at(office, "2027-01-07T21:30:00Z"), []);
    let mail = mail_at(office, "2027-01-07T23:00:01Z");
    assert!(
        mail[0].subject.starts_with("Reminder: "),
        "{}",
        mail[0].subject
    );
    assert!(mail[0].text.contains("You can cancel for free until"));
    assert_eq!(mail_at(office, "2027-01-08T00:10:00Z"), []);
}

#[test]
fn no_reminder_for_what_was_cancelled_moved_or_booked_a_moment_ago() {
    let mut desk = desk();
    let (_, booking) = desk.booked(EVE, "2027-01-08");
    let (moving, _) = desk.booked(FLO, "2027-01-09");
    desk.mail();
    // Both are planned by then.
    assert_eq!(mail_at(&desk.classes.office, "2027-01-07T21:30:00Z"), []);
    assert_eq!(
        mail_at(&desk.classes.office, "2027-01-08T21:30:00Z").len(),
        1
    );
    desk.at("2027-01-08T21:31:00Z");
    desk.cancel(EVE, &booking);
    let plan = desk.classes.plan("20:00");
    assert!(
        desk.act(ANA, &change(moving, "2027-01-09", plan, 1))
            .is_ok()
    );
    let (_, _) = desk.booked(EVE, "2027-01-09");
    desk.mail();
    assert_eq!(mail_at(&desk.classes.office, "2027-01-08T23:00:01Z"), []);
    let moved = mail_at(&desk.classes.office, "2027-01-09T01:00:01Z");
    assert_eq!(to(&moved), ["flo@example.com"]);
}

#[test]
fn everyone_can_choose_when_they_are_reminded() {
    let mut desk = desk();
    let choose = |person: u8, about: Option<u8>, hours_before| {
        let person_id = about.map(id);
        let set = SetMyReminders {
            person_id,
            hours_before,
        };
        desk.act(person, &set)
    };
    let too_early = choose(EVE, None, Some(169.into()));
    assert_eq!(wrong(too_early)[0].0, "hours_before");
    assert!(choose(EVE, None, Some(3.into())).is_ok());
    assert!(choose(EVE, Some(GUS), Some(0.into())).is_ok());
    assert_eq!(
        code(choose(FLO, Some(GUS), None)),
        Some(ProblemCode::NotFound)
    );
    let mine: Reminders = read(desk.classes.office.look::<GetMyReminders>(EVE));
    assert_eq!(mine.hours_before, Some(3));
    let class = desk.class("2027-01-08", 3);
    for person in [EVE, FLO, GUS] {
        assert!(desk.book(person, &class).is_ok());
    }
    desk.mail();
    let office = &desk.classes.office;
    let day_before = mail_at(office, "2027-01-07T23:00:01Z");
    assert_eq!(to(&day_before), ["flo@example.com"]);
    let same_day = mail_at(office, "2027-01-08T20:00:01Z");
    assert_eq!(to(&same_day), ["eve@example.com"]);
}

#[test]
fn a_studio_can_send_no_reminders() {
    let mut desk = desk();
    let never = BookingPolicy {
        remind_hours: 0,
        without_pass: WithoutPass::AtDesk,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(never).is_ok());
    desk.booked(EVE, "2027-01-08");
    desk.mail();
    assert_eq!(mail_at(&desk.classes.office, "2027-01-07T23:00:01Z"), []);
}

#[test]
fn a_course_is_one_email() {
    let mut course = Course::open();
    give_addresses(&course.desk.classes.office);
    course.joins(EVE);
    let mut mail = course.desk.mail();
    // They paid for it at the desk.
    mail.retain(|one| !one.subject.contains("Your receipt"));
    assert_eq!(to(&mail), ["eve@example.com"]);
    let count = course.has(EVE);
    assert!(count > 1);
    assert_eq!(mail[0].subject, format!("You are booked ({count})"));
    let file = mail[0].calendar.as_deref().unwrap();
    assert_eq!(file.matches("BEGIN:VEVENT").count(), count);
    assert!(course.cancels().is_ok());
    let gone = course.desk.mail();
    assert_eq!(gone.len(), 1);
    assert_eq!(
        gone[0].subject,
        format!("Cancelled by the studio ({count})")
    );
    assert_eq!(gone[0].text.matches("the visit is back on it").count(), 1);
}

fn private() -> Private {
    let private = Private::open();
    give_addresses(&private.desk.classes.office);
    private.desk.give_pass(EVE, 5);
    private
}

/// By address.
fn for_bo(mail: &[OutgoingMessage]) -> &OutgoingMessage {
    let found = mail.iter().find(|one| one.to.as_str() == "bo@example.com");
    found.unwrap()
}

#[test]
fn an_instructor_hears_of_their_private_sessions() {
    let mut private = private();
    let made: BookingMade = read(private.book(EVE, NINE));
    let mail = private.desk.mail();
    assert_eq!(to(&mail), ["bo@example.com", "eve@example.com"]);
    let bo = for_bo(&mail);
    assert!(bo.subject.starts_with("New booking: "), "{}", bo.subject);
    assert!(bo.text.contains("Eve Hill"));
    leads_to(bo, &format!("calendar?studio={}&day=2027-01-08", studio()));
    assert_eq!(bo.calendar, None);
    let eve = mail.iter().find(|one| one.to.as_str() == "eve@example.com");
    assert!(!eve.unwrap().text.contains("With"), "Bo is not shown");

    let later = MoveAppointment {
        booking_id: made.booking_id.clone(),
        starts_at: ELEVEN.parse().unwrap(),
        instructor_id: None,
    };
    assert!(private.desk.act(EVE, &later).is_ok());
    let mail = private.desk.mail();
    assert!(for_bo(&mail).subject.starts_with("A booking has changed: "));
    assert!(for_bo(&mail).text.contains("11:00 AM to 12:00 PM"));

    private.desk.cancel(EVE, &made.booking_id);
    let mail = private.desk.mail();
    assert!(
        for_bo(&mail)
            .subject
            .starts_with("A booking was cancelled: ")
    );
}

#[test]
fn an_instructor_is_not_told_of_what_they_do_themselves() {
    let mut private = private();
    let made: BookingMade = read(private.book(EVE, ELEVEN));
    private.desk.mail();
    let back = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id.clone(),
        starts_at: NINE.parse().unwrap(),
        instructor_id: None,
        version: None,
    };
    assert!(private.desk.act(BO, &back).is_ok());
    assert_eq!(to(&private.desk.mail()), ["eve@example.com"]);
}

#[test]
fn an_instructor_whom_clients_know_is_named() {
    let mut private = private();
    let shown = SetInstructor {
        person_id: id(BO),
        published: true,
        ..SetInstructor::example()
    };
    assert!(private.desk.act(ANA, &shown).is_ok());
    assert!(private.book(EVE, NINE).is_ok());
    let mail = private.desk.mail();
    let eve = mail.iter().find(|one| one.to.as_str() == "eve@example.com");
    let name = &shown.copy.values().next().unwrap().name;
    assert!(eve.unwrap().text.contains(&format!("\nWith {name}\n")));
}

#[test]
fn a_request_goes_to_who_can_answer_it_and_the_answer_comes_back() {
    let mut private = private();
    let ask = private.asks_for(&[NINE], "My back hurts");
    let asked: AppointmentRequested = read(private.desk.act(EVE, &ask));
    let mail = private.desk.mail();
    assert_eq!(to(&mail), ["bo@example.com"]);
    assert_eq!(mail[0].subject, "Eve Hill asks for a private session");
    assert!(mail[0].text.contains("Friday, January 8 at 9:00 AM"));
    leads_to(&mail[0], &format!("private?studio={}", studio()));
    assert!(
        !mail[0].text.contains("back hurts"),
        "it may be about their health"
    );

    let offer = |answer: RequestAnswer| AnswerRequest {
        studio_id: id(1),
        request_id: asked.request_id.clone(),
        answer,
        note: "See you then?".into(),
    };
    let at_eleven = RequestAnswer::Offer {
        starts_at: ELEVEN.parse().unwrap(),
        instructor_id: id(BO),
    };
    assert!(private.desk.act(BO, &offer(at_eleven)).is_ok());
    let mail = private.desk.mail();
    assert_eq!(to(&mail), ["eve@example.com"]);
    let time = "We can offer you this time: Friday, January 8 at 11:00 AM";
    assert_eq!(mail[0].subject, time);
    assert!(mail[0].text.contains("See you then?"));
    leads_to(&mail[0], "bookings");
    assert!(
        mail[0]
            .text
            .contains("It is kept for you until Wednesday, January 6 at")
    );
}

#[test]
fn an_address_that_staff_add_or_remove_is_told_to_the_old_one() {
    let mut desk = desk();
    let email = "new@example.com".to_owned();
    let add = |person: u8, email: &str| AddContact {
        person_id: id(person),
        address: ContactAddress::Email {
            email: email.into(),
        },
    };
    let added: ContactAdded = read(desk.act(ANA, &add(EVE, &email)));
    let told = desk.mail();
    assert_eq!(to(&told), ["eve@example.com"]);
    assert!(
        told[0]
            .subject
            .starts_with("The studio added another email address")
    );
    let remove = |contact_point_id| RemoveContact {
        person_id: id(EVE),
        contact_point_id,
    };
    assert!(desk.act(ANA, &remove(id(EVE))).is_ok());
    let told = desk.mail();
    assert_eq!(
        to(&told),
        ["eve@example.com"],
        "though it is no longer theirs"
    );
    assert!(
        told[0]
            .subject
            .starts_with("The studio removed this email address")
    );
    assert!(desk.act(ANA, &remove(added.contact_point_id)).is_ok());
    let stored = "SELECT count(*) AS n FROM effects WHERE effect_json LIKE '%example.com%'";
    assert_eq!(desk.classes.office.studio.count(stored), 0);
    // The first one is no news to anyone.
    desk.mail();
    assert!(desk.act(ANA, &add(GUS, "gus@example.com")).is_ok());
    assert_eq!(desk.mail(), []);
}

#[test]
fn who_is_cancelled_by_the_desk_hears_of_it() {
    let mut desk = desk();
    let (_, booking_id) = desk.booked(EVE, "2027-01-08");
    desk.mail();
    let ended = CancelForClient {
        studio_id: id(1),
        booking_id,
        forgive: true,
    };
    assert!(desk.act(CY, &ended).is_ok());
    assert!(
        desk.mail()[0]
            .subject
            .starts_with("Your booking is cancelled: ")
    );
}

#[test]
fn a_standing_time_is_told_once_and_its_later_weeks_are_not() {
    let mut private = private();
    private.start(EVE);
    let mail = private.desk.mail();
    assert_eq!(to(&mail), ["bo@example.com", "eve@example.com"]);
    let told = |office: &Office| {
        office
            .studio
            .count("SELECT count(*) AS n FROM booking_news")
    };
    let before = told(&private.desk.classes.office);
    // Two weeks later the job has booked two more.
    let bookings = "SELECT count(*) AS n FROM bookings";
    let booked = private.desk.classes.office.studio.count(bookings);
    mail_at(&private.desk.classes.office, "2027-01-19T15:00:00Z");
    assert!(private.desk.classes.office.studio.count(bookings) > booked);
    assert_eq!(told(&private.desk.classes.office), before);
}

#[test]
fn mail_that_waits_for_a_paused_studio_holds_up_no_other_mail() {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    let pause = "UPDATE merchants SET state = 'paused'";
    desk.classes.office.studio.script(pause);
    let add = AddContact {
        person_id: id(EVE),
        address: ContactAddress::Email {
            email: "new@example.com".into(),
        },
    };
    assert!(desk.act(ANA, &add).is_ok());
    let told = desk.mail();
    assert_eq!(told.len(), 1);
    assert!(told[0].subject.starts_with("The studio added"));
    // A day later the booking is old news.
    let live = "UPDATE merchants SET state = 'live'";
    desk.classes.office.studio.script(live);
    desk.at("2027-01-06T14:10:00Z");
    assert_eq!(desk.mail(), []);
}

#[test]
fn nobody_takes_over_a_mailbox_in_silence() {
    let mut desk = desk();
    let add = AddContact {
        person_id: id(EVE),
        address: ContactAddress::Email {
            email: "thief@example.com".into(),
        },
    };
    let added: ContactAdded = read(desk.act(ANA, &add));
    let main = MakeMainContact {
        person_id: id(EVE),
        contact_point_id: added.contact_point_id,
    };
    assert!(desk.act(ANA, &main).is_ok());
    let told = desk.mail();
    assert_eq!(to(&told), ["eve@example.com", "eve@example.com"]);
    assert!(
        told[1]
            .subject
            .starts_with("The studio now writes to another")
    );
    assert!(told[1].text.contains("tell the studio"));
    assert!(!told[1].text.contains("password"));
}

#[test]
fn a_removed_address_is_written_to_in_its_own_language() {
    let mut desk = desk();
    desk.classes.office.studio.script(
        "UPDATE people SET locale = 'es' WHERE person_id = 'per_00000000050000000000000000'",
    );
    let remove = RemoveContact {
        person_id: id(EVE),
        contact_point_id: id(EVE),
    };
    assert!(desk.act(ANA, &remove).is_ok());
    assert!(desk.mail()[0].subject.starts_with("El estudio quitó"));
}

#[test]
fn a_session_that_goes_to_a_colleague_is_cancelled_at_the_time_it_had() {
    let mut private = private();
    private.desk.classes.office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000030000000000000000', 'per_00000000030000000000000000', 'email', 'cy@example.com', 1)",
    );
    let mut plan = private.plan.clone();
    plan.staff.push(OptionStaff {
        person_id: id(CY),
        own_product_id: None,
    });
    assert!(private.change(plan).is_ok());
    let made: BookingMade = read(private.book(EVE, NINE));
    private.desk.mail();
    let to_cy = MoveAppointmentForClient {
        studio_id: id(1),
        booking_id: made.booking_id,
        starts_at: "2027-01-15T19:00:00Z".parse().unwrap(),
        instructor_id: Some(id(CY)),
        version: None,
    };
    assert!(private.desk.act(ANA, &to_cy).is_ok());
    let mail = private.desk.mail();
    assert_eq!(to(&mail).len(), 3);
    let bo = for_bo(&mail);
    assert!(bo.subject.starts_with("A booking was cancelled: "));
    assert!(bo.subject.ends_with("Friday, January 8 at 9:00 AM"));
    let cy = mail.iter().find(|one| one.to.as_str() == "cy@example.com");
    let cy = &cy.unwrap().subject;
    assert!(cy.starts_with("New booking: ") && cy.ends_with("January 15 at 2:00 PM"));
    let eve = mail.iter().find(|one| one.to.as_str() == "eve@example.com");
    let before = "Before: Friday, January 8, 9:00 AM to 10:00 AM";
    assert!(eve.unwrap().text.contains(before));
}

#[test]
fn what_moved_and_moved_back_is_no_news() {
    let mut desk = desk();
    let (class, _) = desk.booked(EVE, "2027-01-08");
    desk.mail();
    let mut plan = desk.classes.plan("19:30");
    plan.capacity = 1.into();
    let mut back = plan.clone();
    back.time = "18:00".into();
    for (plan, version) in [(plan, 1), (back, 2)] {
        let moved = change(class.clone(), "2027-01-08", plan, version);
        assert!(desk.act(ANA, &moved).is_ok());
    }
    assert_eq!(desk.mail(), []);
}

#[test]
fn a_class_that_is_called_off_at_the_last_moment_is_told_at_once() {
    let mut desk = desk();
    let (class, _) = desk.booked(EVE, "2027-01-08");
    desk.mail();
    desk.at("2027-01-08T22:59:10Z");
    assert!(desk.act(ANA, &cancel(class)).is_ok());
    let mail = mail_at(&desk.classes.office, "2027-01-08T22:59:11Z");
    assert!(mail[0].subject.starts_with("Cancelled by the studio: "));
}

#[test]
fn only_who_still_works_there_hears_of_a_request() {
    let mut private = private();
    let ask = private.asks_for(&[NINE], "");
    assert!(private.desk.act(EVE, &ask).is_ok());
    private.desk.classes.office.studio.script(
        "UPDATE role_grants SET revoked_at = 1 WHERE person_id = 'per_00000000020000000000000000'",
    );
    assert_eq!(private.desk.mail(), []);
}

#[test]
fn a_question_that_was_answered_is_not_told_and_a_no_goes_to_the_client_alone() {
    let private = private();
    let asked: AppointmentRequested = read(private.desk.act(EVE, &private.asks_for(&[NINE], "")));
    let no = AnswerRequest {
        studio_id: id(1),
        request_id: asked.request_id,
        answer: RequestAnswer::Decline {},
        note: "Sorry".into(),
    };
    assert!(private.desk.act(CY, &no).is_ok());
    let mut private = private;
    let mail = private.desk.mail();
    assert_eq!(to(&mail), ["eve@example.com"]);
    assert!(
        mail[0]
            .subject
            .starts_with("We have no time for your request")
    );
}

#[test]
fn whoever_changes_a_request_over_and_over_causes_one_email() {
    let mut private = private();
    for number in 0..5 {
        let ask = private.asks_for(&[NINE], &format!("Number {number}"));
        assert!(private.desk.act(EVE, &ask).is_ok());
    }
    assert_eq!(private.desk.mail().len(), 1);
    // What changes after that is told in the next hour, once.
    for time in [NINE, ELEVEN] {
        assert!(
            private
                .desk
                .act(EVE, &private.asks_for(&[time], ""))
                .is_ok()
        );
    }
    assert_eq!(private.desk.mail(), []);
    let office = &private.desk.classes.office;
    let hour = office.now.as_second().div_euclid(3600) + 1;
    let hour = Timestamp::from_second(hour * 3600).unwrap().to_string();
    let mail = mail_at(office, &hour);
    assert_eq!(to(&mail), ["bo@example.com"]);
    assert!(mail[0].text.contains("11:00 AM"), "{}", mail[0].text);
    assert!(!mail[0].text.contains("9:00 AM"), "{}", mail[0].text);
}

#[test]
fn a_wish_counts_for_a_reminder_that_is_planned_already() {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    desk.mail();
    assert_eq!(mail_at(&desk.classes.office, "2027-01-07T21:30:00Z"), []);
    let later = SetMyReminders {
        person_id: None,
        hours_before: Some(2.into()),
    };
    assert!(desk.act(EVE, &later).is_ok());
    assert_eq!(mail_at(&desk.classes.office, "2027-01-07T23:00:01Z"), []);
    assert_eq!(
        mail_at(&desk.classes.office, "2027-01-08T21:00:01Z").len(),
        1
    );
}

#[test]
fn whoever_just_got_a_place_is_not_reminded_too() {
    let mut desk = desk();
    let (class, booking) = desk.booked(EVE, "2027-01-08");
    desk.wait(FLO, &class);
    desk.at("2027-01-07T22:50:00Z");
    desk.cancel(EVE, &booking);
    let mail = desk.mail();
    assert_eq!(to(&mail), ["eve@example.com", "flo@example.com"]);
    assert_eq!(mail_at(&desk.classes.office, "2027-01-07T23:00:01Z"), []);
}

#[test]
fn whoever_gave_no_name_is_greeted_without_one() {
    let mut private = private();
    private.desk.classes.office.studio.script(
        "UPDATE people SET given_name = '', family_name = ''
         WHERE person_id = 'per_00000000050000000000000000'",
    );
    let asked = private.asks_for(&[NINE], "");
    assert!(private.desk.act(EVE, &asked).is_ok());
    assert!(private.book(EVE, ELEVEN).is_ok());
    let mail = private.desk.mail();
    let eve = mail.iter().find(|one| one.to.as_str() == "eve@example.com");
    assert!(eve.unwrap().text.starts_with("Hi,\n"));
    let mut subjects = mail.iter().map(|one| one.subject.as_str());
    let asks = "Someone without a name yet asks for a private session";
    assert!(subjects.any(|subject| subject == asks));
}

#[test]
fn an_offer_that_the_desk_takes_back_is_told() {
    let mut desk = desk();
    let (class, booking) = desk.booked(EVE, "2027-01-09");
    desk.wait(FLO, &class);
    desk.at("2027-01-09T12:00:00Z");
    desk.cancel(EVE, &booking);
    desk.mail();
    let offered = desk.bookings(FLO).coming[0].booking_id.clone();
    let back = CancelForClient {
        studio_id: id(1),
        booking_id: offered,
        forgive: false,
    };
    assert!(desk.act(CY, &back).is_ok());
    let mail = desk.mail();
    assert_eq!(to(&mail), ["flo@example.com"]);
    assert!(mail[0].subject.starts_with("Your booking is cancelled: "));
}

/// Eve is booked at once, and hears of an address that staff added five seconds later. That notice
/// is due before the news of the booking.
fn a_notice_after_a_booking() -> (Desk, Timestamp) {
    let mut desk = desk();
    desk.booked(EVE, "2027-01-08");
    let begun = desk.classes.office.now;
    desk.classes.office.now = begun.checked_add(5.seconds()).unwrap();
    let add = AddContact {
        person_id: id(EVE),
        address: ContactAddress::Email {
            email: "new@example.com".into(),
        },
    };
    assert!(desk.act(ANA, &add).is_ok());
    (desk, begun)
}

fn subjects_after(desk: &Desk, begun: Timestamp, mail: &Mailbox) -> Vec<String> {
    for minutes in [2, 5, 10, 20, 40] {
        let at = begun
            .checked_add(SignedDuration::from_mins(minutes))
            .unwrap();
        post(&desk.classes.office, at, mail);
    }
    let sent = mail.sent.borrow();
    let mut subjects: Vec<_> = sent
        .iter()
        .map(|one| one.subject[..10].to_owned())
        .collect();
    subjects.sort();
    subjects
}

const BOTH: [&str; 2] = ["The studio", "You are bo"];

#[test]
fn a_notice_that_failed_once_and_older_news_do_not_wait_for_each_other() {
    let (desk, begun) = a_notice_after_a_booking();
    let mail = Mailbox::default();
    mail.faults.borrow_mut().push(FaultKind::Down);
    let soon = begun.checked_add(6.seconds()).unwrap();
    post(&desk.classes.office, soon, &mail);
    assert_eq!(mail.sent.borrow().len(), 0);
    assert_eq!(subjects_after(&desk, begun, &mail), BOTH);
}

#[test]
fn a_notice_that_a_crash_left_behind_and_older_news_do_not_wait_for_each_other() {
    let (desk, begun) = a_notice_after_a_booking();
    let after = |seconds: i64| begun.checked_add(seconds.seconds()).unwrap();
    let mut claimed = 0;
    let claim = &mut |repos: &dyn Repos| {
        claimed = repos
            .effects()
            .claim_due(after(6), after(66), 5, Lanes::Mail)?
            .len();
        Ok(Ending::Keep)
    };
    desk.classes.office.studio.store.change(claim).unwrap();
    assert_eq!(claimed, 1);
    assert_eq!(subjects_after(&desk, begun, &Mailbox::default()), BOTH);
}

#[test]
fn two_that_failed_around_a_pause_do_not_wait_for_each_other() {
    let (desk, begun) = a_notice_after_a_booking();
    let script = |sql: &'static str| desk.classes.office.studio.script(sql);
    script("UPDATE effects SET attempt = 1");
    assert_eq!(subjects_after(&desk, begun, &Mailbox::default()), BOTH);
}

#[test]
fn what_came_to_nothing_leaves_the_reminder() {
    let mut desk = desk();
    let (class, _) = desk.booked(EVE, "2027-01-08");
    desk.mail();
    desk.at("2027-01-07T21:00:00Z");
    let mut plan = desk.classes.plan("19:30");
    plan.capacity = 1.into();
    let mut back = plan.clone();
    back.time = "18:00".into();
    for (plan, version) in [(plan, 1), (back, 2)] {
        let moved = change(class.clone(), "2027-01-08", plan, version);
        assert!(desk.act(ANA, &moved).is_ok());
    }
    assert_eq!(desk.mail(), []);
    let mail = mail_at(&desk.classes.office, "2027-01-07T23:00:01Z");
    assert_eq!(to(&mail), ["eve@example.com"]);
    assert!(mail[0].subject.starts_with("Reminder: "));
}

#[test]
fn clients_hear_of_another_instructor_only_if_they_know_one() {
    let mut desk = desk();
    let (class, _) = desk.booked(EVE, "2027-01-08");
    desk.mail();
    let mut plan = desk.classes.plan("18:00");
    plan.capacity = 1.into();
    plan.instructor_id = Some(id(CY));
    let moved = change(class.clone(), "2027-01-08", plan.clone(), 1);
    assert!(desk.act(ANA, &moved).is_ok());
    assert_eq!(desk.mail(), []);
    let shown = SetInstructor {
        person_id: id(BO),
        published: true,
        ..SetInstructor::example()
    };
    assert!(desk.act(ANA, &shown).is_ok());
    plan.instructor_id = Some(id(BO));
    let moved = change(class, "2027-01-08", plan, 2);
    assert!(desk.act(ANA, &moved).is_ok());
    let mail = desk.mail();
    let text = &mail[0].text;
    assert!(
        text.contains("\nBefore: no instructor named\nWith "),
        "{text}"
    );
}
