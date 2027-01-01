//! Staff look after the passes of clients, and the books follow what the visits are worth.

mod restored;

use std::num::NonZeroI16;

use openmind_contract::bookings::{
    BookForClient, BookingMade, CheckIn, ForgiveBooking, ListClientPasses, MarkNoShow, PassInfo,
    Passes, UsePass,
};
use openmind_contract::passes::{
    ChangeVisits, EndPass, FreezePass, GivePass, PassGiven, SetPassEnd, UnfreezePass,
};
use openmind_core::booking::policy::{BookingPolicy, MissedRule, WithoutPass};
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

    /// Another owner has a studio in Los Angeles, and sold the passes there are.
    fn sold_by_another_owner(&self) {
        self.classes.office.studio.script(
            "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
               'America/New_York', 'none', 'live', 1, 1);
             INSERT INTO studios VALUES
               ('stu_00000000020000000000000000', 'both', 'mer_00000000020000000000000000', 'y', 'Y',
                'America/Los_Angeles', 'en', '{}', 'open', 0, 1);
             UPDATE entitlements SET merchant_id = 'mer_00000000020000000000000000';",
        );
    }

    fn booking(&self, person: u8, day: &str) -> Id<Booking> {
        let made: BookingMade = read(self.book(person, &self.class(day, 5)));
        made.booking_id
    }

    fn forgives(&self, booking_id: &Id<Booking>) {
        let forgive = ForgiveBooking {
            studio_id: id(1),
            booking_id: booking_id.clone(),
        };
        assert!(self.act(ANA, &forgive).is_ok());
    }

    fn works_at(&mut self, now: &str) {
        self.at(now);
        self.classes.work();
    }

    fn counts(&self, sql: &'static str) -> i64 {
        self.classes.office.studio.count(sql)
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
    assert!(!pass.of_membership);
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
    let booked: BookingMade = read(desk.book(EVE, &class));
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
    desk.give_pass(EVE, 4);
    desk.sold_by_another_owner();
    let class = desk.class("2027-01-05", 5);
    assert!(desk.book(EVE, &class).is_ok());
    desk.at("2027-01-07T01:00:00Z");
    desk.classes.work();
    assert_eq!(desk.income(), (2_500, 0));
    assert_eq!(desk.holds("due_between_studios"), 0);
    let sides = "SELECT count(DISTINCT merchant_id) AS n FROM journal_entries";
    assert_eq!(desk.counts(sides), 2);
    // On the day of the class, at the studio where it took place.
    let there = "SELECT count(*) AS n FROM journal_entries WHERE on_day = '2027-01-05'
                 AND studio_id = 'stu_00000000010000000000000000'";
    assert_eq!(desk.counts(there), 2);
}

#[test]
fn what_is_left_on_a_pass_that_runs_out_is_income_too() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    // Its last day is January 31. The desk has two more to set right who came.
    desk.works_at("2027-02-01T04:59:00Z");
    assert_eq!(desk.pass(EVE).state, PassState::Active);
    desk.works_at("2027-02-01T11:00:00Z");
    assert_eq!(desk.pass(EVE).state, PassState::Expired);
    assert_eq!(desk.income(), (0, 0));
    desk.works_at("2027-02-03T11:00:00Z");
    assert_eq!(desk.pass(EVE).state, PassState::Expired);
    assert_eq!(desk.income(), (0, 10_000));
    // Staff let it live again.
    assert_eq!(wrong(desk.ends_on(EVE, "2027-02-02"))[0].0, "until");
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
    let booked: BookingMade = read(desk.book(EVE, &class));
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
    desk.at("2027-01-08T12:00:00Z");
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

#[test]
fn a_pass_ends_when_the_day_is_over_in_the_last_studio() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    desk.sold_by_another_owner();
    // February 3 in New York, and still February 2 in Los Angeles.
    desk.works_at("2027-02-03T07:00:00Z");
    assert_eq!(desk.income(), (0, 0));
    desk.works_at("2027-02-03T14:00:00Z");
    assert_eq!(desk.income(), (0, 10_000));
}

#[test]
fn staff_of_one_owner_leave_the_passes_of_another_alone() {
    let desk = Desk::open();
    desk.give_pass(EVE, 4);
    let office = &desk.classes.office;
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let act = || {
        let pass_id = id(EVE);
        let until = "2027-02-28".parse().unwrap();
        [
            desk.act(BO, &FreezePass { pass_id: id(EVE) }),
            desk.act(BO, &UnfreezePass { pass_id: id(EVE) }),
            desk.act(
                BO,
                &SetPassEnd {
                    pass_id: id(EVE),
                    until,
                },
            ),
            desk.act(
                BO,
                &ChangeVisits {
                    pass_id: id(EVE),
                    more: NonZeroI16::new(1).unwrap(),
                },
            ),
            desk.act(BO, &EndPass { pass_id }),
        ]
        .map(code)
    };
    desk.sold_by_another_owner();
    assert_eq!(act(), [Some(ProblemCode::NotAllowed); 5]);
    office.studio.script(
        "UPDATE products SET merchant_id = 'mer_00000000020000000000000000';
         UPDATE merchants SET state = 'live';",
    );
    let give = GivePass {
        person_id: id(EVE),
        product_id: id(1),
    };
    assert_eq!(code(desk.act(BO, &give)), Some(ProblemCode::NotAllowed));
    assert!(desk.act(ANA, &give).is_ok());
    office
        .studio
        .script("UPDATE entitlements SET merchant_id = 'mer_00000000010000000000000000';");
    assert_eq!(act(), [None; 5]);
}

#[test]
fn a_pause_of_the_owner_who_sold_the_pass_loses_no_income() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    desk.sold_by_another_owner();
    let booking = desk.booking(EVE, "2027-01-05");
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'paused' WHERE name = 'Bay';");
    desk.works_at("2027-01-07T01:00:00Z");
    assert_eq!(desk.income(), (2_500, 0));
    // Nothing ends in a pause.
    desk.works_at("2027-03-07T01:00:00Z");
    assert_eq!(desk.income(), (2_500, 0));
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'live';");
    desk.works_at("2027-03-08T01:00:00Z");
    assert_eq!(desk.income(), (2_500, 7_500));
    desk.forgives(&booking);
    assert_eq!(desk.income(), (0, 10_000));
    assert_eq!(desk.holds("due_between_studios"), 0);
    let owed = "SELECT count(*) AS n FROM (SELECT merchant_id FROM journal_lines
                JOIN journal_entries USING (entry_id) WHERE account = 'due_between_studios'
                GROUP BY merchant_id HAVING sum(amount_cents) <> 0)";
    assert_eq!(desk.counts(owed), 0);
}

#[test]
fn what_was_lost_with_a_pass_is_set_right_in_the_month_it_was_lost() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let booking = desk.booking(EVE, "2027-01-05");
    desk.works_at("2027-02-04T01:00:00Z");
    assert_eq!(desk.income(), (2_500, 7_500));
    desk.at("2027-03-15T15:00:00Z");
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'paused';");
    desk.forgives(&booking);
    assert_eq!(desk.income(), (0, 10_000));
    let february = "SELECT coalesce(sum(amount_cents), 0) AS n FROM journal_lines
                    JOIN journal_entries USING (entry_id)
                    WHERE account = 'breakage_income' AND on_day LIKE '2027-02%'";
    assert_eq!(desk.counts(february), -10_000);
}

#[test]
fn a_visit_that_is_booked_again_after_midnight_is_paid_once() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let mut plan = desk.classes.plan("23:50");
    plan.capacity = 5;
    let class = desk.act(ANA, &desk.classes.on("2027-01-31", plan));
    let class: openmind_contract::schedule::SessionCreated = read(class);
    let booked: BookingMade = read(desk.book(EVE, &class.session_id));
    desk.at("2027-02-01T04:00:00Z");
    desk.cancel(EVE, &booked.booking_id);
    desk.at("2027-02-01T05:02:00Z");
    let again = BookForClient {
        studio_id: id(1),
        session_id: class.session_id,
        person_id: id(EVE),
        ..BookForClient::example()
    };
    assert_eq!(code(desk.act(ANA, &again)), None);
    assert_eq!(desk.left(EVE), Some(3));
    desk.works_at("2027-02-03T12:00:00Z");
    assert_eq!(desk.income(), (2_500, 7_500));
}

#[test]
fn a_membership_earns_by_the_day_so_nothing_is_lost_with_its_pass() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE entitlements SET source = 'membership';");
    desk.works_at("2027-02-04T12:00:00Z");
    let expired = "SELECT count(*) AS n FROM entitlements WHERE state = 'expired'";
    assert_eq!((desk.counts(expired), desk.income()), (1, (0, 0)));
}

#[test]
fn a_visit_of_a_course_is_income_of_courses() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    desk.booking(EVE, "2027-01-05");
    desk.classes.office.studio.script(
        "UPDATE products SET terms_json =
           '{\"type\":\"course\",\"run\":\"crn_00000000010000000000000000\"}';",
    );
    desk.works_at("2027-01-07T01:00:00Z");
    assert_eq!(desk.holds("revenue_courses"), -2_500);
}

#[test]
fn the_desk_can_take_the_last_visit_a_day_after_the_pass_is_over() {
    let mut desk = Desk::open();
    let rules = BookingPolicy {
        without_pass: WithoutPass::AtDesk,
        no_show: MissedRule::GiveBack,
        ..BookingPolicy::default()
    };
    assert!(desk.rules(rules).is_ok());
    let class = desk.class("2027-01-31", 5);
    let book = |person| read::<BookingMade>(desk.book(person, &class)).booking_id;
    let unpaid = book(FLO);
    desk.give_pass(FLO, 4);
    desk.give_pass(EVE, 4);
    let missing = book(EVE);
    desk.works_at("2027-02-01T11:00:00Z");
    let studio_id = id(1);
    let pay = UsePass {
        studio_id: id(1),
        booking_id: unpaid,
        pass_id: None,
    };
    assert_eq!(code(desk.act(ANA, &pay)), None);
    let booking_id = missing.clone();
    let mark = MarkNoShow {
        studio_id: id(1),
        booking_id,
    };
    assert_eq!(code(desk.act(ANA, &mark)), None);
    let came = CheckIn {
        studio_id,
        booking_id: missing,
    };
    assert_eq!(code(desk.act(ANA, &came)), None);
    assert_eq!((desk.left(EVE), desk.left(FLO)), (Some(3), Some(3)));
}

/// Its first visit is booked for January 20.
fn started_later() -> (Desk, Id<Pass>) {
    let desk = Desk::open();
    desk.classes.office.studio.script(LATER);
    let pass_id = desk.gives(EVE, 2);
    desk.booking(EVE, "2027-01-20");
    (desk, pass_id)
}

#[test]
fn an_earlier_visit_can_still_be_booked_after_the_end_was_moved() {
    let (desk, pass_id) = started_later();
    let until = "2027-03-31".parse().unwrap();
    assert!(desk.act(ANA, &SetPassEnd { pass_id, until }).is_ok());
    desk.booking(EVE, "2027-01-08");
    assert_eq!(desk.until(EVE).as_deref(), Some("2027-03-31"));
}

#[test]
fn a_freeze_before_the_first_visit_takes_no_days() {
    let (mut desk, pass_id) = started_later();
    let end = desk.until(EVE);
    let freeze = FreezePass {
        pass_id: pass_id.clone(),
    };
    assert!(desk.act(ANA, &freeze).is_ok());
    desk.at("2027-01-07T15:00:00Z");
    assert!(desk.act(ANA, &UnfreezePass { pass_id }).is_ok());
    assert_eq!(desk.until(EVE), end);
    desk.booking(EVE, "2027-01-09");
}

#[test]
fn a_pass_that_is_over_is_not_frozen_and_a_frozen_one_keeps_its_end() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    desk.freezes(EVE);
    let refused = desk.ends_on(EVE, "2027-02-28");
    assert_eq!(code(refused), Some(ProblemCode::PassFrozen));
    desk.thaws(EVE);
    desk.at("2027-02-01T12:00:00Z");
    let freeze = desk.act(ANA, &FreezePass { pass_id: id(EVE) });
    assert_eq!(code(freeze), Some(ProblemCode::NotOpen));
}

#[test]
fn a_visit_lost_by_a_late_cancel_does_not_keep_the_pass() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let booking = desk.booking(EVE, "2027-01-06");
    desk.at("2027-01-06T20:00:00Z");
    desk.cancel(EVE, &booking);
    assert_eq!(desk.left(EVE), Some(3));
    assert!(desk.act(ANA, &EndPass { pass_id: id(EVE) }).is_ok());
}

#[test]
fn more_passes_than_fit_in_one_round_all_end() {
    let mut desk = Desk::open();
    desk.classes.office.studio.script(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 450)
         INSERT INTO entitlements SELECT 'pas_' || printf('%026d', i), 'per_00000000020000000000000000',
           'prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'order', NULL, 1, 100,
           '2027-01-01', '2027-01-31', 'active', 0 FROM n;",
    );
    for minute in 10..14 {
        desk.works_at(&format!("2027-02-04T12:{minute}:00Z"));
    }
    let open = "SELECT count(*) AS n FROM entitlements WHERE state = 'active'";
    assert_eq!((desk.counts(open), desk.income()), (0, (0, 45_000)));
}

#[test]
fn a_late_cancel_is_income_of_the_day_it_was_cancelled() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    let plan = desk.classes.plan("08:00");
    let class = desk.act(ANA, &desk.classes.on("2027-01-07", plan));
    let class: openmind_contract::schedule::SessionCreated = read(class);
    let booked: BookingMade = read(desk.book(EVE, &class.session_id));
    desk.at("2027-01-07T03:00:00Z");
    desk.cancel(EVE, &booked.booking_id);
    let day = "SELECT count(*) AS n FROM journal_entries WHERE on_day = '2027-01-06'";
    assert_eq!((desk.counts(day), desk.income()), (1, (2_500, 0)));
}

#[test]
fn a_visit_that_took_place_does_not_keep_the_pass() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 4);
    desk.booking(EVE, "2027-01-05");
    desk.at("2027-01-06T12:00:00Z");
    assert!(desk.act(ANA, &EndPass { pass_id: id(EVE) }).is_ok());
    // The visit itself is still income a day after it.
    desk.works_at("2027-01-07T01:00:00Z");
    assert_eq!(desk.income(), (2_500, 7_500));
}
