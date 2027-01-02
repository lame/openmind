//! A day at the front desk, and what becomes of it a day later.

use openmind_contract::bookings::{
    AtDesk, BookForClient, BookingCancelled, BookingMade, Bookings, CancelForClient, CheckIn,
    FindAtDesk, ForgiveBooking, GetRoster, ListClientBookings, MarkNoShow, Payment, PersonAtDesk,
    Roster, UndoCheckIn, UsePass, WhenFull,
};
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, MissedRule};
use openmind_core::id::{Booking, Person, Session, Studio as StudioKind};

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{BO, CY};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

const FINAL: &str = "SELECT count(*) AS n FROM events WHERE kind = 'PassUseFinal'";

fn for_client(session: &Id<Session>, person: u8) -> BookForClient {
    BookForClient {
        session_id: session.clone(),
        person_id: id(person),
        ..BookForClient::example()
    }
}

impl Desk {
    fn books(&self, person: u8, session: &Id<Session>) -> BookingMade {
        read(self.act(CY, &for_client(session, person)))
    }

    fn check_in(&self, by: u8, booking_id: &Id<Booking>) -> Outcome {
        let booking_id = booking_id.clone();
        let studio_id = id(1);
        self.act(
            by,
            &CheckIn {
                studio_id,
                booking_id,
            },
        )
    }

    fn roster(&self, by: u8, session: &Id<Session>) -> Outcome {
        let asked = format!("studio_id={}&session_id={session}", id::<StudioKind>(1));
        self.classes.office.ask::<GetRoster>(by, pairs(&asked))
    }

    fn states(&self, session: &Id<Session>) -> Vec<(String, BookingState, Payment)> {
        let roster: Roster = read(self.roster(CY, session));
        let lines = roster.items.into_iter();
        lines
            .map(|line| (line.given_name, line.state, line.payment))
            .collect()
    }

    fn finals(&self) -> i64 {
        self.classes.office.studio.count(FINAL)
    }
}

fn line(name: &str, state: BookingState, payment: Payment) -> (String, BookingState, Payment) {
    (name.to_owned(), state, payment)
}

#[test]
fn the_desk_runs_a_whole_day() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-05", 2);
    let eve = desk.books(EVE, &class);
    let flo = desk.books(FLO, &class);
    let full = desk.act(CY, &for_client(&class, GUS));
    assert_eq!(code(full), Some(ProblemCode::SessionFull));
    let squeezed = BookForClient {
        when_full: WhenFull::AddPlace,
        ..for_client(&class, GUS)
    };
    let gus: BookingMade = read(desk.act(CY, &squeezed));
    assert_eq!(gus.state, BookingState::Booked);

    desk.at("2027-01-05T22:50:00Z");
    assert!(desk.check_in(CY, &eve.booking_id).is_ok());
    assert!(desk.check_in(CY, &eve.booking_id).is_ok(), "twice is once");
    desk.give_pass(FLO, 1);
    let pays = UsePass {
        studio_id: id(1),
        booking_id: flo.booking_id.clone(),
        pass_id: None,
    };
    assert!(desk.act(CY, &pays).is_ok());
    assert_eq!(code(desk.act(CY, &pays)), Some(ProblemCode::NotOpen));
    let missing = MarkNoShow {
        studio_id: id(1),
        booking_id: gus.booking_id,
    };
    let early = desk.act(CY, &missing);
    assert_eq!(code(early), Some(ProblemCode::NotOpen), "not begun yet");
    desk.at("2027-01-05T23:30:00Z");
    assert!(desk.act(CY, &missing).is_ok());
    assert_eq!(
        desk.states(&class),
        [
            line("Eve", BookingState::Attended, Payment::Pass),
            line("Gus", BookingState::NoShow, Payment::NotNeeded),
            line("Flo", BookingState::Booked, Payment::Pass),
        ]
    );
}

#[test]
fn an_instructor_checks_in_their_own_class_and_no_other() {
    let mut desk = Desk::open();
    let own = desk.class("2027-01-05", 2);
    let made = desk.books(EVE, &own);
    let mut plan = desk.classes.plan("20:00");
    plan.instructor_id = None;
    let other: openmind_contract::schedule::SessionCreated =
        read(desk.act(super::office::ANA, &desk.classes.on("2027-01-05", plan)));
    let elsewhere = desk.books(FLO, &other.session_id);
    desk.at("2027-01-05T22:50:00Z");
    assert!(desk.roster(BO, &own).is_ok());
    assert!(desk.check_in(BO, &made.booking_id).is_ok());
    let refused = Some(ProblemCode::NotAllowed);
    assert_eq!(code(desk.roster(BO, &other.session_id)), refused);
    assert_eq!(code(desk.check_in(BO, &elsewhere.booking_id)), refused);
    assert_eq!(code(desk.act(BO, &for_client(&own, FLO))), refused);
    assert_eq!(code(desk.roster(EVE, &own)), refused);
}

/// The day after a class that Eve came to, and Flo and Gus did not. Gus never paid.
fn settled() -> (Desk, Id<Session>, [Id<Booking>; 2]) {
    let mut desk = Desk::open();
    for person in [EVE, FLO] {
        desk.give_pass(person, 5);
    }
    let class = desk.class("2027-01-05", 5);
    let [eve, flo, _] = [EVE, FLO, GUS].map(|person| desk.books(person, &class).booking_id);
    desk.at("2027-01-05T23:10:00Z");
    assert!(desk.check_in(CY, &eve).is_ok());
    desk.at("2027-01-06T23:59:00Z");
    desk.classes.work();
    assert_eq!(desk.finals(), 0, "a minute too early");
    for now in ["2027-01-07T01:00:00Z", "2027-01-07T03:00:00Z"] {
        desk.at(now);
        desk.classes.work();
        assert_eq!(desk.finals(), 2);
    }
    (desk, class, [eve, flo])
}

fn undo(booking_id: &Id<Booking>) -> UndoCheckIn {
    UndoCheckIn {
        studio_id: id(1),
        booking_id: booking_id.clone(),
    }
}

#[test]
fn a_day_after_the_end_the_visits_are_earned_once() {
    let (desk, class, [eve, _]) = settled();
    let states: Vec<_> = desk.states(&class).into_iter().map(|line| line.1).collect();
    let expected = [
        BookingState::Attended,
        BookingState::NoShow,
        BookingState::NoShow,
    ];
    assert_eq!(states, expected);
    let late = desk.act(CY, &undo(&eve));
    assert_eq!(code(late), Some(ProblemCode::NotOpen));
}

#[test]
fn a_check_in_can_be_undone_until_then() {
    let mut desk = Desk::open();
    let class = desk.class("2027-01-05", 5);
    let eve = desk.books(EVE, &class).booking_id;
    desk.at("2027-01-05T23:10:00Z");
    assert!(desk.check_in(CY, &eve).is_ok());
    assert!(desk.act(CY, &undo(&eve)).is_ok());
    assert_eq!(desk.states(&class)[0].1, BookingState::Booked);
}

#[test]
fn what_was_earned_is_given_back_when_staff_let_it_pass() {
    let (desk, _, [_, booking_id]) = settled();
    let forgive = ForgiveBooking {
        studio_id: id(1),
        booking_id,
    };
    let forgiven: BookingCancelled = read(desk.act(CY, &forgive));
    assert!(forgiven.visit_returned);
    assert_eq!(desk.left(FLO), Some(5));
    let undone = "SELECT count(*) AS n FROM events WHERE kind = 'PassUseUndone'";
    assert_eq!(desk.classes.office.studio.count(undone), 1);
}

#[test]
fn a_studio_that_checks_nobody_in_marks_nobody() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let trusting = BookingPolicy {
        no_show: MissedRule::DoNotMark,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(trusting).is_ok());
    let class = desk.class("2027-01-05", 5);
    desk.books(EVE, &class);
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.finals(), 1);
    let past: Bookings = {
        let asked = format!("person_id={}", id::<openmind_core::id::Person>(EVE));
        let office = &desk.classes.office;
        read(office.ask::<ListClientBookings>(CY, pairs(&asked)))
    };
    assert_eq!(past.past[0].state, BookingState::Booked);
}

#[test]
fn staff_can_cancel_late_without_a_cost_and_the_place_is_free_again() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-05", 1);
    let made = desk.books(EVE, &class);
    desk.at("2027-01-05T20:00:00Z");
    let cancel = |forgive| CancelForClient {
        studio_id: id(1),
        booking_id: made.booking_id.clone(),
        forgive,
    };
    let done: BookingCancelled = read(desk.act(CY, &cancel(true)));
    assert_eq!(done.state, BookingState::Cancelled);
    assert!(done.visit_returned);
    assert_eq!(
        code(desk.act(CY, &cancel(false))),
        Some(ProblemCode::NotOpen)
    );
    assert!(desk.act(CY, &for_client(&class, FLO)).is_ok());
    assert_eq!(desk.finals(), 0);
}

#[test]
fn nothing_is_booked_or_settled_while_another_system_runs_the_studio() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-05", 5);
    let eve = desk.books(EVE, &class).booking_id;
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'shadow', live_from_at = NULL");
    let refused = desk.act(CY, &for_client(&class, FLO));
    assert_eq!(code(refused), Some(ProblemCode::NotLive));
    let refused = desk.act(CY, &cancels(&eve, true));
    assert_eq!(code(refused), Some(ProblemCode::NotLive));
    let refused = desk.act(super::office::ANA, &super::schedule::cancel(class.clone()));
    assert_eq!(code(refused), Some(ProblemCode::NotLive));
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.finals(), 0);
    assert_eq!(desk.states(&class)[0].1, BookingState::Booked);
    // What happened then stays with the other system, also once the studio is live.
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 0");
    desk.at("2027-01-08T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.finals(), 0);
}

const UNDONE: &str = "SELECT count(*) AS n FROM events WHERE kind = 'PassUseUndone'";

fn cancels(booking_id: &Id<Booking>, forgive: bool) -> CancelForClient {
    CancelForClient {
        studio_id: id(1),
        booking_id: booking_id.clone(),
        forgive,
    }
}

/// Eve booked at a studio that marks nobody, and the day after has passed.
fn trusted() -> (Desk, Id<Booking>) {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let trusting = BookingPolicy {
        no_show: MissedRule::DoNotMark,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(trusting).is_ok());
    let class = desk.class("2027-01-05", 5);
    let eve = desk.books(EVE, &class).booking_id;
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    (desk, eve)
}

#[test]
fn a_visit_that_is_cancelled_long_after_is_earned_once_or_not_at_all() {
    let (desk, eve) = trusted();
    assert!(desk.act(CY, &cancels(&eve, false)).is_ok());
    assert_eq!((desk.finals(), desk.left(EVE)), (1, Some(4)));
    let (desk, eve) = trusted();
    assert!(desk.act(CY, &cancels(&eve, true)).is_ok());
    assert_eq!((desk.finals(), desk.left(EVE)), (1, Some(5)));
    assert_eq!(desk.classes.office.studio.count(UNDONE), 1);
}

#[test]
fn who_the_desk_puts_in_line_without_a_pass_still_gets_the_place() {
    let desk = Desk::open();
    let class = desk.class("2027-01-08", 1);
    let eve = desk.books(EVE, &class).booking_id;
    let waits = BookForClient {
        when_full: WhenFull::Wait,
        ..for_client(&class, FLO)
    };
    assert!(desk.act(CY, &waits).is_ok());
    assert!(desk.act(CY, &cancels(&eve, true)).is_ok());
    let expected = [line("Flo", BookingState::Booked, Payment::Open)];
    assert_eq!(desk.states(&class), expected);
}

#[test]
fn what_ended_before_the_studio_went_live_is_not_earned() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-05", 5);
    desk.books(EVE, &class);
    let studio = &desk.classes.office.studio;
    // Noon the day after.
    studio.script("UPDATE merchants SET live_from_at = 1799254800000");
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.finals(), 0);
}

#[test]
fn who_was_marked_as_missing_and_came_pays_after_all_until_a_day_later() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let kind = BookingPolicy {
        no_show: MissedRule::GiveBack,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(kind).is_ok());
    let class = desk.class("2027-01-05", 5);
    let booking_id = desk.books(EVE, &class).booking_id;
    desk.at("2027-01-05T23:10:00Z");
    let studio_id = id(1);
    let missing = MarkNoShow {
        studio_id,
        booking_id: booking_id.clone(),
    };
    assert!(desk.act(CY, &missing).is_ok());
    assert_eq!(desk.left(EVE), Some(5));
    assert!(desk.check_in(CY, &booking_id).is_ok());
    assert_eq!(desk.left(EVE), Some(4));
}

#[test]
fn a_check_in_comes_too_late_once_all_is_settled() {
    let (desk, _, [_, flo]) = settled();
    let late = desk.check_in(CY, &flo);
    assert_eq!(code(late), Some(ProblemCode::NotOpen));
}

#[test]
fn who_cancels_late_and_then_pays_at_the_desk_does_not_pay_twice() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    let class = desk.class("2027-01-08", 1);
    let eve = desk.books(EVE, &class).booking_id;
    desk.at("2027-01-08T12:00:00Z");
    assert!(desk.act(CY, &cancels(&eve, false)).is_ok());
    assert_eq!(desk.left(EVE), Some(0));
    let at_desk = BookForClient {
        pays_at_desk: true,
        ..for_client(&class, EVE)
    };
    let again: BookingMade = read(desk.act(CY, &at_desk));
    assert_eq!(desk.left(EVE), Some(1));
    let pays = UsePass {
        studio_id: id(1),
        booking_id: again.booking_id,
        pass_id: None,
    };
    assert!(desk.act(CY, &pays).is_ok());
    assert_eq!(desk.left(EVE), Some(0));
}

impl Desk {
    fn finds(&self, by: u8, who: &str) -> Outcome {
        let asked = format!("studio_id={}&{who}", id::<StudioKind>(1));
        self.classes.office.ask::<FindAtDesk>(by, pairs(&asked))
    }
}

/// The bookings of whoever is found, each with whether they can be checked in now.
fn booked(found: &AtDesk) -> Vec<(BookingState, bool)> {
    let of_one = |person: &PersonAtDesk| {
        let told = person.bookings.iter();
        told.map(|one| (one.visit.state, one.check_in_open))
            .collect::<Vec<_>>()
    };
    found.items.iter().flat_map(of_one).collect()
}

#[test]
fn a_few_letters_find_a_person_with_their_passes_and_what_they_booked() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let [today, soon, later] =
        ["2027-01-05", "2027-01-08", "2027-01-20"].map(|day| desk.class(day, 5));
    for class in [&today, &soon, &later] {
        desk.books(EVE, class);
    }
    desk.at("2027-01-05T22:50:00Z");
    let found: AtDesk = read(desk.finds(CY, "search=ev"));
    assert_eq!(found.items.len(), 1);
    let eve = &found.items[0];
    assert_eq!(eve.person.person_id, id(EVE));
    assert_eq!(
        eve.passes.iter().map(|pass| pass.left).collect::<Vec<_>>(),
        [Some(2)]
    );
    // That of the twentieth is too far away to matter at the desk.
    let open = [(BookingState::Booked, true), (BookingState::Booked, false)];
    assert_eq!(booked(&found), open);
    let booking = eve.bookings[0].visit.booking_id.clone();
    assert!(desk.check_in(CY, &booking).is_ok());
    let same: AtDesk = read(desk.finds(CY, &format!("person_id={}", id::<Person>(EVE))));
    assert_eq!(same.items[0].person, eve.person);
    assert_eq!(booked(&same)[0], (BookingState::Attended, true));
}

/// People pay on their way out, and staff set right who came.
#[test]
fn a_class_that_is_over_is_told_at_the_desk_until_the_day_ends() {
    let mut desk = Desk::open();
    let class = desk.class("2027-01-05", 5);
    desk.books(EVE, &class);
    desk.at("2027-01-06T04:50:00Z");
    let found: AtDesk = read(desk.finds(CY, "search=eve"));
    assert_eq!(booked(&found), [(BookingState::Booked, true)]);
    desk.at("2027-01-06T05:10:00Z");
    let found: AtDesk = read(desk.finds(CY, "search=eve"));
    assert_eq!(booked(&found), []);
}

#[test]
fn a_pass_that_is_used_up_is_not_told_at_the_desk() {
    let desk = Desk::open();
    desk.give_pass(EVE, 1);
    let class = desk.class("2027-01-05", 5);
    desk.books(EVE, &class);
    let found: AtDesk = read(desk.finds(CY, "search=eve"));
    assert_eq!(found.items[0].passes, []);
}

#[test]
fn the_desk_finds_by_letters_or_one_person_and_not_both() {
    let desk = Desk::open();
    let both = format!("search=ev&person_id={}", id::<Person>(EVE));
    assert!(desk.finds(CY, &both).is_err());
    assert!(desk.finds(CY, "").is_err());
    for letters in ["e", "zz"] {
        let nobody: AtDesk = read(desk.finds(CY, &format!("search={letters}")));
        assert_eq!(nobody.items, []);
    }
    // An instructor looks nobody up, and a client neither.
    assert!(desk.finds(BO, "search=ev").is_err());
    assert!(desk.finds(EVE, "search=ev").is_err());
}
