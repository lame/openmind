//! Staff look after the passes of clients, and the books follow what the visits are worth.

use std::num::NonZeroI16;

use openmind_contract::bookings::{ForgiveBooking, ListClientPasses, PassInfo, Passes};
use openmind_contract::passes::{
    ChangeVisits, EndPass, FreezePass, GivePass, PassGiven, SetPassEnd, UnfreezePass,
};
use openmind_core::id::{Booking, Pass};
use openmind_core::pass::PassState;
use openmind_ports::database::{Database, DbFault, Sql};

use super::booking::{Desk, EVE, FLO};
use super::office::{ANA, BO, wrong};
use super::schedule::{cancel, pairs};
use super::second_factor::read;
use super::*;

/// Thirty days from the first visit.
const LATER: &str = "INSERT INTO products VALUES ('prd_00000000020000000000000000',
      'mer_00000000010000000000000000', 'pack', '{\"en\":{\"name\":\"Two\"}}',
      '{\"type\":\"pack\",\"uses\":2,\"valid\":{\"starts\":\"first_use\",\"lasts\":{\"type\":\"days\",\"count\":30}}}',
      'none', NULL, NULL, 0, 1, NULL);
    INSERT INTO product_coverage (product_id, line) VALUES ('prd_00000000020000000000000000', 1);";

impl Desk {
    fn gives(&self, person: u8, product: u8) -> Id<Pass> {
        let give = GivePass {
            person_id: id(person),
            product_id: id(product),
        };
        let given: PassGiven = read(self.act(ANA, &give));
        given.pass_id
    }

    fn pass(&self, person: u8) -> PassInfo {
        let person_id: Id<openmind_core::id::Person> = id(person);
        let asked = format!("person_id={person_id}");
        let office = &self.classes.office;
        let passes: Passes = read(office.ask::<ListClientPasses>(ANA, pairs(&asked)));
        passes.items.into_iter().next().unwrap()
    }

    fn until(&self, person: u8) -> Option<String> {
        self.pass(person).until.map(|day| day.to_string())
    }

    fn freezes(&self, pass: u8) {
        assert!(self.act(ANA, &FreezePass { pass_id: id(pass) }).is_ok());
    }

    fn thaws(&self, pass: u8) {
        assert!(self.act(ANA, &UnfreezePass { pass_id: id(pass) }).is_ok());
    }

    fn more(&self, pass: u8, more: i16) -> Outcome {
        let more = NonZeroI16::new(more).unwrap();
        let pass_id = id(pass);
        self.act(ANA, &ChangeVisits { pass_id, more })
    }

    fn ends_on(&self, pass: u8, until: &str) -> Outcome {
        let until = until.parse().unwrap();
        let pass_id = id(pass);
        self.act(ANA, &SetPassEnd { pass_id, until })
    }

    fn holds(&self, account: &str) -> i64 {
        let mut sums = Vec::new();
        let read: Result<_, DbFault> = self.classes.office.studio.store.0.transact(|tx| {
            sums = tx.rows(
                "SELECT coalesce(sum(amount_cents), 0) AS n FROM journal_lines WHERE account = ?",
                &[account.into()],
                |row| row.int("n"),
            )?;
            Ok(())
        });
        assert!(read.is_ok());
        sums[0]
    }

    /// Income of classes, and of passes that ran out.
    fn income(&self) -> (i64, i64) {
        let own = |account| self.holds(account).checked_neg().unwrap();
        (own("revenue_classes"), own("breakage_income"))
    }
}

#[test]
fn a_pass_that_is_given_can_be_used_and_is_worth_nothing() {
    let mut desk = Desk::open();
    desk.gives(EVE, 1);
    let pass = desk.pass(EVE);
    assert_eq!((pass.left, pass.state), (Some(10), PassState::Active));
    assert_eq!(desk.until(EVE).as_deref(), Some("2027-03-06"));
    let class = desk.class("2027-01-05", 5);
    assert!(desk.book(EVE, &class).is_ok());
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.left(EVE), Some(9));
    assert_eq!(desk.income(), (0, 0));
}

#[test]
fn only_visits_and_packs_are_given_and_only_to_someone_who_is_here() {
    let desk = Desk::open();
    desk.classes.office.studio.script(
        "INSERT INTO products VALUES ('prd_00000000020000000000000000',
           'mer_00000000010000000000000000', 'retail', '{\"en\":{\"name\":\"Mat\"}}',
           '{\"type\":\"retail\"}', 'none', NULL, NULL, 0, 1, NULL);",
    );
    // Person 4 was archived.
    for (person, product, field) in [(EVE, 2, "product_id"), (4, 1, "person_id")] {
        let give = GivePass {
            person_id: id(person),
            product_id: id(product),
        };
        assert_eq!(wrong(desk.act(ANA, &give))[0].0, field);
    }
    let give = GivePass {
        person_id: id(EVE),
        product_id: id(1),
    };
    let office = &desk.classes.office;
    assert!(office.give(ANA, BO, Role::FrontDesk, Some(1)).is_ok());
    assert_eq!(code(desk.act(BO, &give)), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    assert!(desk.act(BO, &give).is_ok());
}

#[test]
fn a_visit_is_income_once_it_took_place() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 3);
    let classes = ["2027-01-05", "2027-01-06", "2027-01-07"].map(|day| desk.class(day, 5));
    for class in &classes {
        assert!(desk.book(EVE, class).is_ok());
    }
    assert_eq!(desk.income(), (0, 0));
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.income(), (3_333, 0));
    desk.at("2027-01-09T01:00:00Z");
    desk.classes.work();
    // The last visit takes the last cent.
    assert_eq!(desk.income(), (10_000, 0));
    assert_eq!(desk.holds("deferred_revenue"), 10_000);
}

#[test]
fn a_visit_that_is_let_pass_is_no_income() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let class = desk.class("2027-01-05", 5);
    let booked: openmind_contract::bookings::BookingMade = read(desk.book(EVE, &class));
    let booking_id: Id<Booking> = booked.booking_id;
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.income(), (2_500, 0));
    let forgive = ForgiveBooking {
        studio_id: id(1),
        booking_id,
    };
    // Even while the studio stands still.
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'paused';");
    assert!(desk.act(ANA, &forgive).is_ok());
    assert_eq!(desk.income(), (0, 0));
    assert_eq!(desk.left(EVE), Some(4));
}

#[test]
fn a_visit_at_another_owners_studio_is_owed_between_the_two() {
    let mut desk = Desk::open();
    desk.classes.office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
           'America/New_York', 'none', 'live', 1, 1);",
    );
    desk.give_pass(EVE, 4);
    desk.classes
        .office
        .studio
        .script("UPDATE entitlements SET merchant_id = 'mer_00000000020000000000000000';");
    let class = desk.class("2027-01-05", 5);
    assert!(desk.book(EVE, &class).is_ok());
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.income(), (2_500, 0));
    assert_eq!(desk.holds("due_between_studios"), 0);
    let sides = "SELECT count(DISTINCT merchant_id) AS n FROM journal_entries";
    assert_eq!(desk.classes.office.studio.count(sides), 2);
}

#[test]
fn what_is_left_on_a_pass_that_runs_out_is_income_too() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    // Its last day is January 31.
    desk.at("2027-02-01T04:59:00Z");
    desk.classes.work();
    assert_eq!(desk.pass(EVE).state, PassState::Active);
    desk.at("2027-02-01T11:00:00Z");
    desk.classes.work();
    assert_eq!(desk.pass(EVE).state, PassState::Expired);
    assert_eq!(desk.income(), (0, 10_000));
    // Staff let it live again.
    assert!(desk.ends_on(EVE, "2027-02-28").is_ok());
    assert_eq!(desk.pass(EVE).state, PassState::Active);
    assert_eq!(desk.income(), (0, 0));
}

#[test]
fn a_pass_from_its_first_use_runs_out_by_itself() {
    let mut desk = Desk::open();
    desk.classes.office.studio.script(LATER);
    desk.gives(EVE, 2);
    desk.gives(FLO, 2);
    assert_eq!(desk.until(EVE), None);
    let class = desk.class("2027-01-05", 5);
    assert!(desk.book(EVE, &class).is_ok());
    assert_eq!(desk.until(EVE).as_deref(), Some("2027-02-04"));
    desk.at("2027-02-06T11:00:00Z");
    desk.classes.work();
    assert_eq!(desk.pass(EVE).state, PassState::Expired);
    assert_eq!(desk.pass(FLO).state, PassState::Active);
}

#[test]
fn a_frozen_pass_cannot_be_used_and_then_lasts_longer() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let class = desk.class("2027-01-20", 5);
    // Pressed twice, it is frozen once.
    desk.freezes(EVE);
    desk.freezes(EVE);
    assert_eq!(
        code(desk.book(EVE, &class)),
        Some(ProblemCode::NoUsablePass)
    );
    desk.at("2027-02-10T15:00:00Z");
    desk.classes.work();
    assert_eq!(desk.pass(EVE).state, PassState::Paused);
    desk.thaws(EVE);
    desk.thaws(EVE);
    assert_eq!(desk.pass(EVE).state, PassState::Active);
    assert_eq!(desk.until(EVE).as_deref(), Some("2027-03-08"));
    // The same day again adds nothing.
    desk.freezes(EVE);
    desk.thaws(EVE);
    assert_eq!(desk.until(EVE).as_deref(), Some("2027-03-08"));
}

#[test]
fn visits_are_added_and_taken_and_nothing_of_the_price_is_lost() {
    let desk = Desk::open();
    desk.give_pass(EVE, 4);
    assert!(desk.more(EVE, 2).is_ok());
    assert_eq!(desk.left(EVE), Some(6));
    assert_eq!(wrong(desk.more(EVE, -7))[0].0, "more");
    assert!(desk.more(EVE, -6).is_ok());
    // Nobody can use what is left, so it is income.
    assert_eq!((desk.left(EVE), desk.income()), (Some(0), (0, 10_000)));
    assert!(desk.more(EVE, 1).is_ok());
    assert_eq!((desk.left(EVE), desk.income()), (Some(1), (0, 0)));
}

#[test]
fn a_pass_is_taken_away_once_no_booking_needs_it() {
    let desk = Desk::open();
    desk.give_pass(EVE, 4);
    let class = desk.class("2027-01-08", 5);
    let booked: openmind_contract::bookings::BookingMade = read(desk.book(EVE, &class));
    let end = EndPass { pass_id: id(EVE) };
    assert_eq!(code(desk.act(ANA, &end)), Some(ProblemCode::InUse));
    desk.cancel(EVE, &booked.booking_id);
    assert!(desk.act(ANA, &end).is_ok());
    assert_eq!(desk.passes(EVE), []);
    assert_eq!(desk.income(), (0, 10_000));
    assert_eq!(code(desk.act(ANA, &end)), Some(ProblemCode::NotFound));
}

#[test]
fn a_class_cancelled_on_the_last_day_wakes_the_pass_again() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    let class = desk.class("2027-01-31", 5);
    assert!(desk.book(EVE, &class).is_ok());
    assert!(desk.ends_on(EVE, "2027-01-05").is_ok());
    desk.at("2027-01-06T12:00:00Z");
    desk.classes.work();
    assert_eq!(desk.pass(EVE).state, PassState::Expired);
    assert_eq!(desk.income(), (0, 0));
    assert!(desk.act(ANA, &cancel(class)).is_ok());
    let pass = desk.pass(EVE);
    assert_eq!((pass.state, pass.left), (PassState::Active, Some(1)));
    assert_eq!(desk.income(), (0, 0));
}

#[test]
fn the_pass_of_a_membership_and_of_an_old_system_are_left_alone() {
    let desk = Desk::open();
    desk.give_pass(EVE, 4);
    let studio = &desk.classes.office.studio;
    for state in [
        "UPDATE merchants SET state = 'paused';",
        "UPDATE merchants SET state = 'shadow', live_from_at = NULL;",
    ] {
        studio.script(state);
        assert_eq!(code(desk.more(EVE, 1)), Some(ProblemCode::NotLive));
    }
    studio.script(
        "UPDATE merchants SET state = 'live', live_from_at = 1;
         UPDATE entitlements SET source = 'membership';",
    );
    assert_eq!(wrong(desk.more(EVE, 1))[0].0, "pass_id");
}
