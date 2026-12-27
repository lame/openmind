//! What goes into the calendar of a studio at Google.

use super::super::booking::EVE;
use super::super::office::{ANA, BO};
use super::super::private::{NINE, Private};
use super::*;

fn shows_bo(rig: &Rig) {
    let shown = SetInstructor {
        person_id: id(BO),
        ..SetInstructor::example()
    };
    rig.act(&shown).unwrap();
}

#[test]
fn the_calendar_has_what_the_public_schedule_shows() {
    let rig = Rig::open();
    shows_bo(&rig);
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 1)]);
    let event = &rig.google.events()[0];
    let title = event["summary"].as_str().unwrap();
    assert!(title.contains(" with "), "{title}");
    assert!(
        event["location"]
            .as_str()
            .unwrap()
            .starts_with("Big room, ")
    );
    assert_eq!(event["start"]["dateTime"], "2027-01-06T23:00:00Z");
    assert_eq!(event["end"]["dateTime"], "2027-01-07T00:00:00Z");
    assert_eq!(event["start"]["timeZone"], "America/New_York");
}

#[test]
fn the_calendar_follows_the_schedule() {
    let rig = Rig::open();
    let first = rig.classes.planned("2027-01-06", "18:00");
    let second = rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.titles().len(), 2);
    let later = change(first, "2027-01-06", rig.classes.plan("19:30"), 1);
    rig.classes.office.act(ANA, &later).unwrap();
    rig.classes.office.act(ANA, &cancel(second)).unwrap();
    rig.works_later();
    let events = rig.google.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["start"]["dateTime"], "2027-01-07T00:30:00Z");
}

#[test]
fn what_is_over_stays_in_the_calendar() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.clock.pass(SignedDuration::from_hours(72));
    rig.works();
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
}

#[test]
fn a_private_session_never_leaves_the_studio() {
    let private = Private::open();
    private.desk.give_pass(EVE, 1);
    private.book(EVE, NINE).unwrap();
    let rig = Rig::beside(private.desk.classes);
    let all = "SELECT count(*) AS n FROM sessions WHERE appointment_option_id IS NOT NULL";
    assert_eq!(rig.classes.office.studio.count(all), 1);
    rig.connects(CALENDAR);
    rig.works();
    let events = rig.google.events();
    let is_then = |event: &serde_json::Value| event["start"]["dateTime"] == NINE;
    assert!(!events.iter().any(is_then), "{events:?}");
}

#[test]
fn a_draft_and_a_closed_studio_are_not_in_the_calendar() {
    let rig = Rig::open();
    let mut draft = rig.classes.on("2027-01-06", rig.classes.plan("18:00"));
    draft.draft = true;
    rig.classes.office.act(ANA, &draft).unwrap();
    rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.titles().len(), 1);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE studios SET state = 'closed'");
    rig.works_later();
    assert_eq!(rig.titles().len(), 0);
}

#[test]
fn a_class_that_left_the_calendar_can_come_back() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    let studio = &rig.classes.office.studio;
    let close = "UPDATE studios SET state = 'closed'";
    let open = "UPDATE studios SET state = 'open'";
    for (change, events) in [(close, 0), (open, 1)] {
        studio.script(change);
        rig.works_later();
        assert_eq!(rig.titles().len(), events);
    }
}

/// Before that its old system shows people the schedule, and during a pause nothing is written.
#[test]
fn only_a_live_studio_fills_the_calendar() {
    let rig = Rig::open();
    let session = rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    rig.works();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 0)]);
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 1");
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
    studio.script("UPDATE merchants SET state = 'paused'");
    rig.classes.planned("2027-01-07", "18:00");
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 1");
    rig.classes.office.act(ANA, &cancel(session)).unwrap();
    rig.works_later();
    assert_eq!(
        rig.google.events()[0]["start"]["dateTime"],
        "2027-01-07T23:00:00Z"
    );
}

/// While a studio changes over one line at a time, its old system still shows the others.
#[test]
fn a_line_that_still_follows_is_not_in_the_calendar() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    let studio = &rig.classes.office.studio;
    studio.script(
        "INSERT INTO merchant_lines (merchant_id, line)
         SELECT merchant_id, 'classes' FROM merchants",
    );
    rig.works();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 0)]);
    studio.script("UPDATE merchant_lines SET live_from_at = 1");
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
}

#[test]
fn many_classes_go_there_a_few_at_a_time() {
    let rig = Rig::open();
    for day in 6..=31 {
        rig.classes.planned(&format!("2027-01-{day:02}"), "18:00");
    }
    rig.connects(CALENDAR);
    rig.works();
    assert_eq!(rig.titles().len(), 26);
}

#[test]
fn a_lost_answer_leaves_one_event() {
    let rig = Rig::open();
    rig.connects(CALENDAR);
    rig.works();
    rig.classes.planned("2027-01-06", "18:00");
    rig.google.meets(&[Mishap::LoseAnswer; 3]);
    rig.works_later();
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

#[test]
fn a_calendar_that_someone_deleted_is_not_made_again_unasked() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.google.deletes_calendars();
    rig.classes.planned("2027-01-07", "18:00");
    rig.works_later();
    let paused = (LinkState::Paused, Some(LinkTrouble::PlaceGone));
    assert_eq!(rig.how(CALENDAR), paused);
    rig.works_later();
    assert_eq!(rig.google.calendars(), []);
    rig.connects(CALENDAR);
    rig.works_later();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 2)]);
}

#[test]
fn a_calendar_deleted_while_disconnected_is_made_anew() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.disconnects(CALENDAR);
    rig.google.deletes_calendars();
    rig.classes.planned("2027-01-07", "18:00");
    rig.connects(CALENDAR);
    rig.works_later();
    rig.works_later();
    assert_eq!(rig.google.calendars(), [("Harbour Yoga".to_owned(), 2)]);
}

#[test]
fn one_class_that_google_refuses_does_not_stop_the_others() {
    let rig = Rig::open();
    rig.classes.planned("2027-01-06", "18:00");
    let title = {
        rig.connects(CALENDAR);
        rig.works();
        rig.titles().remove(0)
    };
    rig.google.refuses(&title);
    rig.classes.planned("2027-01-07", "18:00");
    shows_bo(&rig);
    rig.works_later();
    // With the name of the instructor each has another title now.
    assert_eq!(rig.titles().len(), 2);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    rig.google.refuses(&rig.titles()[0]);
    rig.classes.planned("2027-01-08", "18:00");
    rig.works_later();
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(CALENDAR), refused);
}

/// As many as go there in one turn, and all of them before the one that is fine.
#[test]
fn refused_classes_hold_up_none_behind_them() {
    let rig = Rig::open();
    shows_bo(&rig);
    rig.classes.planned("2027-01-06", "18:00");
    rig.connects(CALENDAR);
    rig.works();
    rig.google.refuses(&rig.titles()[0]);
    for day in 7..=17 {
        rig.classes.planned(&format!("2027-01-{day:02}"), "18:00");
    }
    let mut other_title = rig.classes.plan("18:00");
    other_title.instructor_id = None;
    let last = rig.classes.on("2027-01-18", other_title);
    rig.classes.office.act(ANA, &last).unwrap();
    rig.works_later();
    assert_eq!(rig.titles().len(), 2);
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(CALENDAR), refused);
    // It does not ask again every five minutes, but some hours later it does.
    let asked = rig.google.asked();
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
    rig.google.takes_all();
    rig.clock.pass(SignedDuration::from_hours(6));
    rig.works();
    assert_eq!(rig.titles().len(), 13);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}

#[test]
fn it_says_when_the_calendar_is_turned_off_at_the_registered_app() {
    let rig = Rig::open();
    rig.google.is_turned_off(true);
    rig.connects(CALENDAR);
    rig.works();
    let off = (LinkState::Working, Some(LinkTrouble::TurnedOffThere));
    assert_eq!(rig.how(CALENDAR), off);
    rig.google.is_turned_off(false);
    rig.works_later();
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
}
