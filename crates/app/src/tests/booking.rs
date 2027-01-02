//! Clients book, wait and cancel, and look after what they have.

use openmind_contract::bookings::{
    BookSession, BookingCancelled, BookingMade, BookingOptions, Bookings, CancelBooking,
    GetBookingOptions, GoLive, ListMyBookings, ListMyPasses, Outlook, PassInfo, Passes, Payment,
    SetBookingRules,
};
use openmind_contract::people::{Family, GetMyFamily, SetGuardian};
use openmind_contract::problem::Param;
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, WaitlistRule, WithoutPass};
use openmind_core::id::{Booking, Pass, Person, Session};

use super::office::{ANA, BO, wrong};
use super::schedule::{Classes, cancel, change, pairs};
use super::second_factor::read;
use super::*;

pub const EVE: u8 = 5;
pub const FLO: u8 = 6;
/// A child.
pub const GUS: u8 = 7;

/// A live studio with a class for one, and clients with passes.
pub struct Desk {
    pub classes: Classes,
}

impl Desk {
    pub fn open() -> Self {
        let classes = Classes::open();
        classes.office.studio.script(
            r#"INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
               ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
               ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0);
             INSERT INTO person_words (word, person_id)
             VALUES ('eve', 'per_00000000050000000000000000'),
               ('flo', 'per_00000000060000000000000000'),
               ('gus', 'per_00000000070000000000000000');
             INSERT INTO products
             VALUES ('prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'pack',
               '{"en":{"name":"Ten classes"}}',
               '{"type":"pack","uses":10,"valid":{"starts":"purchase","lasts":{"type":"days","count":60}}}',
               'none', NULL, NULL, 1, 1, NULL);
             INSERT INTO product_coverage (product_id, line)
             VALUES ('prd_00000000010000000000000000', 1);"#,
        );
        let desk = Self { classes };
        assert!(desk.act(ANA, &GoLive::example()).is_ok());
        desk
    }

    pub fn act<C: Command>(&self, person: u8, command: &C) -> Outcome {
        self.classes.office.act(person, command)
    }

    /// Ten visits for a hundred dollars, good for all of January.
    pub fn give_pass(&self, person: u8, uses: i64) {
        let given = self.classes.office.studio.store.0.transact(|tx| {
            tx.run(
                "INSERT INTO entitlements
                 VALUES (?, ?, 'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
                   'order', NULL, ?, 10000, '2027-01-01', '2027-01-31', 'active', 0)",
                &[
                    id::<Pass>(person).as_str().into(),
                    id::<Person>(person).as_str().into(),
                    uses.into(),
                ],
            )
        });
        assert_eq!(given, Ok(1));
    }

    /// A class with this many places.
    pub fn class(&self, day: &str, places: u32) -> Id<Session> {
        let mut plan = self.classes.plan("18:00");
        plan.capacity = places.into();
        let made: openmind_contract::schedule::SessionCreated =
            read(self.act(ANA, &self.classes.on(day, plan)));
        made.session_id
    }

    pub fn book(&self, person: u8, session: &Id<Session>) -> Outcome {
        self.act(person, &booking(session))
    }

    pub fn wait(&self, person: u8, session: &Id<Session>) -> BookingMade {
        let wait = true;
        let command = BookSession {
            wait,
            ..booking(session)
        };
        read(self.act(person, &command))
    }

    pub fn cancel(&self, person: u8, booking_id: &Id<Booking>) -> BookingCancelled {
        let booking_id = booking_id.clone();
        read(self.act(person, &CancelBooking { booking_id }))
    }

    pub fn passes(&self, person: u8) -> Vec<PassInfo> {
        let passes: Passes = read(self.classes.office.look::<ListMyPasses>(person));
        passes.items
    }

    pub fn left(&self, person: u8) -> Option<u32> {
        self.passes(person)[0].left
    }

    pub fn bookings(&self, person: u8) -> Bookings {
        read(self.classes.office.look::<ListMyBookings>(person))
    }

    pub fn state(&self, person: u8) -> Option<BookingState> {
        self.bookings(person).coming.first().map(|one| one.state)
    }

    pub fn options(&self, person: u8, session: &Id<Session>) -> BookingOptions {
        let asked = format!("session_id={session}");
        read(
            self.classes
                .office
                .ask::<GetBookingOptions>(person, pairs(&asked)),
        )
    }

    pub fn rules(&self, rules: BookingPolicy) -> Outcome {
        let version = self
            .classes
            .office
            .studio
            .count("SELECT version AS n FROM studios WHERE slug = 'x'");
        let command = SetBookingRules {
            studio_id: id(1),
            rules: rules.into(),
            version: u32::try_from(version).unwrap(),
        };
        self.act(ANA, &command)
    }

    pub fn at(&mut self, now: &str) {
        self.classes.office.now = now.parse().unwrap();
    }
}

pub fn booking(session: &Id<Session>) -> BookSession {
    BookSession {
        session_id: session.clone(),
        ..BookSession::example()
    }
}

fn can_wait(outcome: Outcome) -> bool {
    let problem = outcome.unwrap_err().problem;
    assert_eq!(problem.code, ProblemCode::SessionFull);
    problem.params["can_wait"] == Param::Number(1)
}

#[test]
fn booking_takes_a_visit_and_doing_it_twice_takes_one() {
    let desk = Desk::open();
    desk.give_pass(EVE, 10);
    let class = desk.class("2027-01-08", 3);
    let first: BookingMade = read(desk.book(EVE, &class));
    let second: BookingMade = read(desk.book(EVE, &class));
    assert_eq!(first, second);
    assert_eq!(first.state, BookingState::Booked);
    assert_eq!(desk.left(EVE), Some(9));
    let mine = &desk.bookings(EVE).coming[0];
    assert_eq!(mine.payment, Payment::Pass);
    assert_eq!(mine.cancel_until.to_string(), "2027-01-08T11:00:00Z");
    let shown = desk.classes.public("").items;
    assert_eq!(shown[0].places_left, 2);
    let office = desk.classes.all("2027-01-04", "2027-01-10");
    assert_eq!((office[0].booked, office[0].waiting), (1, 0));
}

#[test]
fn without_a_pass_a_client_is_refused_unless_the_studio_lets_them_pay_there() {
    let desk = Desk::open();
    let class = desk.class("2027-01-08", 3);
    let refused = desk.book(EVE, &class);
    assert_eq!(code(refused), Some(ProblemCode::NoUsablePass));
    let options = desk.options(EVE, &class);
    assert_eq!(options.outlook, Outlook::NotPossible);
    assert_eq!(options.problem, Some(ProblemCode::NoUsablePass));
    assert_eq!(options.offers, [], "no cards are taken");
    let at_desk = BookingPolicy {
        without_pass: WithoutPass::AtDesk,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(at_desk).is_ok());
    assert_eq!(desk.options(EVE, &class).outlook, Outlook::PayAtDesk);
    assert!(desk.book(EVE, &class).is_ok());
    assert_eq!(desk.bookings(EVE).coming[0].payment, Payment::Open);
}

#[test]
fn the_options_say_what_booking_then_does() {
    let desk = Desk::open();
    desk.give_pass(EVE, 10);
    desk.give_pass(FLO, 10);
    let class = desk.class("2027-01-08", 1);
    let before = desk.options(EVE, &class);
    assert_eq!(before.outlook, Outlook::UsesPass);
    assert_eq!(before.pass_id, Some(id(EVE)));
    assert!(desk.book(EVE, &class).is_ok());
    assert_eq!(desk.options(EVE, &class).outlook, Outlook::Booked);
    assert_eq!(desk.options(FLO, &class).outlook, Outlook::CanWait);
    assert!(can_wait(desk.book(FLO, &class)));
}

#[test]
fn waiting_costs_nothing() {
    let desk = Desk::open();
    desk.give_pass(EVE, 1);
    desk.give_pass(FLO, 1);
    let class = desk.class("2027-01-08", 1);
    assert!(desk.book(EVE, &class).is_ok());
    assert_eq!(desk.wait(FLO, &class).state, BookingState::Waitlisted);
    assert_eq!(desk.wait(FLO, &class).state, BookingState::Waitlisted);
    assert_eq!(desk.left(FLO), Some(1));
}

#[test]
fn a_place_that_becomes_free_goes_to_the_first_in_line_who_can_pay() {
    let desk = Desk::open();
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 1);
    }
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    desk.wait(GUS, &class);
    // The one pass of Flo is used elsewhere in the meantime.
    let other = desk.class("2027-01-07", 5);
    assert!(desk.book(FLO, &other).is_ok());

    let cancelled = desk.cancel(EVE, &made.booking_id);
    assert_eq!(cancelled.state, BookingState::Cancelled);
    assert!(cancelled.visit_returned);
    assert_eq!([desk.left(EVE), desk.left(GUS)], [Some(1), Some(0)]);
    assert_eq!(desk.state(GUS), Some(BookingState::Booked));
    assert_eq!(desk.bookings(FLO).coming.len(), 1, "no longer in line");
}

#[test]
fn an_offered_place_is_kept_for_a_while_and_then_goes_to_the_next() {
    let mut desk = Desk::open();
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 5);
    }
    let asking = BookingPolicy {
        waitlist: WaitlistRule::AskThem,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(asking).is_ok());
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    desk.wait(GUS, &class);
    desk.cancel(EVE, &made.booking_id);
    assert_eq!(desk.state(FLO), Some(BookingState::Offered));
    assert_eq!(desk.left(FLO), Some(5));
    assert!(can_wait(desk.book(EVE, &class)), "it is kept for Flo");

    desk.at("2027-01-05T15:00:00Z");
    assert_eq!(desk.state(FLO), None, "the hour is over");
    desk.classes.work();
    assert_eq!(desk.state(GUS), Some(BookingState::Offered));
    let taken: BookingMade = read(desk.book(GUS, &class));
    assert_eq!(taken.state, BookingState::Booked);
    assert_eq!(desk.left(GUS), Some(4));
}

#[test]
fn the_jobs_come_back_when_an_offer_is_over() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    let asking = BookingPolicy {
        waitlist: WaitlistRule::AskThem,
        offer_minutes: 20,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(asking).is_ok());
    desk.classes.work();
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    desk.cancel(EVE, &made.booking_id);
    let office = &desk.classes.office;
    let next = crate::jobs::next(
        &office.studio.store,
        &openmind_ports::repos::jobs::JobName::INSIDE,
        office.now,
    )
    .unwrap();
    assert_eq!(next.to_string(), "2027-01-05T14:20:00Z");
}

#[test]
fn a_late_cancel_costs_the_visit_and_after_the_start_it_is_too_late() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.at("2027-01-08T23:00:00Z");
    let booking_id = made.booking_id.clone();
    let late = desk.act(EVE, &CancelBooking { booking_id });
    assert_eq!(code(late), Some(ProblemCode::BookingClosed));
    desk.at("2027-01-08T11:01:00Z");
    // No website can cost someone a visit.
    let booking_id = made.booking_id.clone();
    let on_site = desk
        .classes
        .office
        .act_on_site(EVE, &CancelBooking { booking_id });
    assert_eq!(code(on_site), Some(ProblemCode::OnOurPagesOnly));
    assert_eq!(desk.left(EVE), Some(4));
    let cancelled = desk.cancel(EVE, &made.booking_id);
    assert_eq!(cancelled.state, BookingState::LateCancelled);
    assert!(!cancelled.visit_returned);
    assert_eq!(desk.left(EVE), Some(4));
    let earned = "SELECT count(*) AS n FROM events WHERE kind = 'PassUseFinal'";
    assert_eq!(desk.classes.office.studio.count(earned), 1);
}

#[test]
fn a_website_books_and_cancels_while_that_costs_nothing() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-08", 1);
    let office = &desk.classes.office;
    let made: BookingMade = read(office.act_on_site(EVE, &booking(&class)));
    assert_eq!(desk.left(EVE), Some(4));
    let cancel = CancelBooking {
        booking_id: made.booking_id,
    };
    let cancelled: BookingCancelled = read(office.act_on_site(EVE, &cancel));
    assert!(cancelled.visit_returned);
    assert_eq!(desk.left(EVE), Some(5));
}

#[test]
fn a_guardian_sees_those_they_look_after() {
    let desk = Desk::open();
    let set = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book: true,
        can_pay: false,
    };
    assert!(desk.act(ANA, &set).is_ok());
    let family = |of: u8| -> Family { read(desk.classes.office.look::<GetMyFamily>(of)) };
    let mine = family(EVE).items;
    assert_eq!(mine.len(), 1);
    assert_eq!((&mine[0].person_id, mine[0].can_book), (&id(GUS), true));
    assert_eq!([family(GUS), family(FLO)].map(|of| of.items.len()), [0, 0]);
}

#[test]
fn a_guardian_books_for_a_child_and_a_stranger_does_not() {
    let desk = Desk::open();
    desk.give_pass(GUS, 5);
    let set = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book: true,
        can_pay: false,
    };
    assert!(desk.act(ANA, &set).is_ok());
    let class = desk.class("2027-01-08", 3);
    let for_gus = BookSession {
        person_id: Some(id(GUS)),
        ..booking(&class)
    };
    let stranger = desk.act(FLO, &for_gus);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    let made: BookingMade = read(desk.act(EVE, &for_gus));
    assert_eq!(desk.left(GUS), Some(4));
    assert_eq!(desk.state(GUS), Some(BookingState::Booked));
    assert_eq!(desk.state(EVE), None);
    let booking_id = made.booking_id.clone();
    let stranger = desk.act(FLO, &CancelBooking { booking_id });
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    assert!(desk.cancel(EVE, &made.booking_id).visit_returned);
}

#[test]
fn nobody_is_in_two_places_at_once_and_booking_opens_and_closes() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-08", 3);
    assert!(desk.book(EVE, &class).is_ok());
    let mut plan = desk.classes.plan("18:30");
    (plan.room_id, plan.instructor_id) = (None, None);
    let made: openmind_contract::schedule::SessionCreated =
        read(desk.act(ANA, &desk.classes.on("2027-01-08", plan)));
    let both = desk.book(EVE, &made.session_id);
    assert_eq!(code(both), Some(ProblemCode::BookedElsewhere));

    let far = desk.class("2027-04-08", 3);
    let early = desk.book(EVE, &far).unwrap_err().problem;
    assert_eq!(early.code, ProblemCode::NotOpenYet);
    let opens_at = Param::Text("2027-02-07T22:00:00Z".to_owned());
    assert_eq!(early.params["opens_at"], opens_at);
    let class = desk.class("2027-01-09", 3);
    desk.at("2027-01-09T23:00:00Z");
    let late = desk.book(EVE, &class);
    assert_eq!(code(late), Some(ProblemCode::BookingClosed));
}

#[test]
fn a_cancelled_class_gives_back_the_visit_and_a_week_more() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-28", 3);
    assert!(desk.book(EVE, &class).is_ok());
    desk.at("2027-01-27T14:00:00Z");
    assert!(desk.act(ANA, &cancel(class.clone())).is_ok());
    let pass = desk.passes(EVE).remove(0);
    assert_eq!(pass.left, Some(5));
    assert_eq!(pass.until.unwrap().to_string(), "2027-02-07");
    let coming = desk.bookings(EVE).coming;
    assert!(coming[0].session_cancelled);
    let refused = desk.book(EVE, &class);
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
}

#[test]
fn more_places_go_to_those_who_wait() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    let class = desk.class("2027-01-08", 1);
    assert!(desk.book(EVE, &class).is_ok());
    desk.wait(FLO, &class);
    let plan = desk.classes.plan("18:00");
    assert!(desk.act(ANA, &change(class, "2027-01-08", plan, 1)).is_ok());
    assert_eq!(desk.state(FLO), Some(BookingState::Booked));
}

#[test]
fn a_series_that_ends_keeps_what_was_booked_as_cancelled() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    let series = desk.classes.tuesdays();
    let all = desk.classes.all("2027-01-12", "2027-01-26");
    assert!(desk.book(EVE, &all[1].session_id).is_ok());
    let end = openmind_contract::schedule::EndSeries {
        studio_id: id(1),
        series_id: series.series_id,
        last_day: "2027-01-12".into(),
        version: 1,
    };
    assert!(desk.act(ANA, &end).is_ok());
    let left = desk.classes.all("2027-01-12", "2027-01-26");
    let days: Vec<_> = left.iter().map(|one| one.when.day.to_string()).collect();
    assert_eq!(days, ["2027-01-12", "2027-01-19"]);
    assert_eq!(desk.left(EVE), Some(5));
}

#[test]
fn clients_book_only_what_they_can_see_and_only_in_a_live_studio() {
    let classes = Classes::open();
    let class = classes.planned("2027-01-08", "18:00");
    let early = classes.office.act(BO, &booking(&class));
    assert_eq!(code(early), Some(ProblemCode::NotLive));
    assert!(classes.office.act(ANA, &GoLive::example()).is_ok());
    let again = classes.office.act(ANA, &GoLive::example());
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
    let not_owner = classes.office.act(BO, &GoLive::example());
    assert_eq!(code(not_owner), Some(ProblemCode::NotAllowed));
    let mut draft = classes.on("2027-01-09", classes.plan("18:00"));
    draft.draft = true;
    let made: openmind_contract::schedule::SessionCreated = read(classes.office.act(ANA, &draft));
    let hidden = classes.office.act(BO, &booking(&made.session_id));
    assert_eq!(code(hidden), Some(ProblemCode::NotFound));
}

#[test]
fn rules_that_make_no_sense_are_refused() {
    let desk = Desk::open();
    let never = BookingPolicy {
        opens_days: 0,
        ..BookingPolicy::default()
    };
    let field = |name: &str| vec![(format!("rules.{name}"), FieldCode::WrongForm)];
    assert_eq!(wrong(desk.rules(never)), field("opens_days"));
    let online = BookingPolicy {
        without_pass: WithoutPass::PayOnline,
        ..BookingPolicy::default()
    };
    // Nobody could pay, so a place would be kept in vain.
    assert_eq!(code(desk.rules(online)), Some(ProblemCode::NoCards));
}

fn asks_them() -> BookingPolicy {
    BookingPolicy {
        waitlist: WaitlistRule::AskThem,
        offer_minutes: 20,
        ..BookingPolicy::default()
    }
}

#[test]
fn a_job_that_runs_in_between_does_not_make_an_offer_last_longer() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    assert!(desk.rules(asks_them()).is_ok());
    desk.classes.work();
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    desk.cancel(EVE, &made.booking_id);
    desk.at("2027-01-05T14:05:00Z");
    assert_eq!(desk.classes.work().to_string(), "2027-01-05T14:20:00Z");
}

#[test]
fn who_cancels_late_and_books_again_pays_once() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    let class = desk.class("2027-01-08", 2);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.at("2027-01-08T12:00:00Z");
    desk.cancel(EVE, &made.booking_id);
    assert_eq!(desk.left(EVE), Some(0));
    let options = desk.options(EVE, &class);
    assert_eq!(options.outlook, Outlook::UsesPass);
    assert_eq!(options.passes[0].problem, None);
    assert!(desk.book(EVE, &class).is_ok());
    assert_eq!(desk.left(EVE), Some(0));
    let studio = &desk.classes.office.studio;
    let sums = "SELECT sum(value_cents) AS n FROM entitlement_uses";
    assert_eq!(studio.count(sums), 10_000);
    assert_eq!(studio.count("SELECT count(*) AS n FROM earned_uses"), 0);
}

#[test]
fn who_cancelled_late_gets_the_visit_back_when_the_class_is_cancelled() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    let class = desk.class("2027-01-08", 2);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.at("2027-01-08T12:00:00Z");
    desk.cancel(EVE, &made.booking_id);
    assert!(desk.act(ANA, &cancel(class)).is_ok());
    assert_eq!(desk.left(EVE), Some(5));
}

#[test]
fn a_waitlist_that_is_turned_on_again_moves() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    let off = BookingPolicy {
        waitlist: WaitlistRule::Off,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(off).is_ok());
    desk.cancel(EVE, &made.booking_id);
    assert_eq!(desk.state(FLO), Some(BookingState::Waitlisted));
    assert!(desk.rules(BookingPolicy::default()).is_ok());
    assert_eq!(desk.options(EVE, &class).outlook, Outlook::CanWait);
    desk.classes.work();
    assert_eq!(desk.state(FLO), Some(BookingState::Booked));
}

#[test]
fn the_pass_that_was_named_in_line_is_the_one_that_pays() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    // Another pass of Flo, with fewer visits, which the rules would take first.
    desk.classes.office.studio.script(
        "INSERT INTO entitlements
         VALUES ('pas_00000000090000000000000000', 'per_00000000060000000000000000',
           'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
           'order', NULL, 2, 1000, '2027-01-01', '2027-01-31', 'active', 1);",
    );
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    // Naming it later, while in line, counts too.
    desk.wait(FLO, &class);
    let named = BookSession {
        pass_id: Some(id(FLO)),
        wait: true,
        ..booking(&class)
    };
    assert!(desk.act(FLO, &named).is_ok());
    desk.cancel(EVE, &made.booking_id);
    let left: Vec<_> = desk.passes(FLO).iter().map(|pass| pass.left).collect();
    assert_eq!(left, [Some(4), Some(2)]);
}

#[test]
fn a_rule_with_a_wrong_name_is_refused() {
    let mut rules = serde_json::to_value(SetBookingRules::example()).unwrap();
    rules["rules"]["cancel_minute"] = 60.into();
    assert!(serde_json::from_value::<SetBookingRules>(rules).is_err());
}

#[test]
fn who_has_booked_something_is_not_archived() {
    let desk = Desk::open();
    let archive = openmind_contract::people::ArchivePerson { person_id: id(EVE) };
    desk.give_pass(EVE, 5);
    let made: BookingMade = read(desk.book(EVE, &desk.class("2027-01-08", 1)));
    assert_eq!(code(desk.act(ANA, &archive)), Some(ProblemCode::InUse));
    desk.cancel(EVE, &made.booking_id);
    assert!(desk.act(ANA, &archive).is_ok());
}

#[test]
fn nobody_loses_their_turn_while_it_is_still_full() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 1);
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    // The only visit of Flo is on something else for a while.
    let other = desk.class("2027-01-07", 5);
    let backup: BookingMade = read(desk.book(FLO, &other));
    desk.at("2027-01-05T16:00:00Z");
    desk.classes.work();
    desk.cancel(FLO, &backup.booking_id);
    desk.cancel(EVE, &made.booking_id);
    assert_eq!(desk.state(FLO), Some(BookingState::Booked));
}

#[test]
fn an_offer_ends_with_booking_also_when_the_class_moves() {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(FLO, 5);
    let long = BookingPolicy {
        offer_minutes: 48 * 60,
        ..asks_them()
    };
    assert!(desk.rules(long).is_ok());
    let class = desk.class("2027-01-08", 1);
    let made: BookingMade = read(desk.book(EVE, &class));
    desk.wait(FLO, &class);
    desk.cancel(EVE, &made.booking_id);
    let mut plan = desk.classes.plan("18:00");
    plan.capacity = 1.into();
    assert!(desk.act(ANA, &change(class, "2027-01-06", plan, 1)).is_ok());
    let until = desk.bookings(FLO).coming[0].kept_until.unwrap();
    assert_eq!(until.to_string(), "2027-01-06T21:00:00Z");
}
