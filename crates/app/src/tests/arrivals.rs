//! What a marketing plan brought in, from the link someone followed to the class they booked.

use openmind_contract::arrivals::{GetPlanResult, NoteArrival, PlanResult, ResultCounts};
use openmind_contract::bookings::{BookSession, BookingMade};
use openmind_contract::links::CreateShortLink;
use openmind_contract::marketing::{
    ArchiveMarketingPlan, CreateMarketingPlan, MarketingPlanCreated,
};
use openmind_contract::people::SetGuardian;
use openmind_core::access::OwnWork;
use openmind_core::booking::BookingState;
use openmind_core::id::MarketingPlan;

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::office::{ANA, CY};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::jobs::run_due;
use crate::marketing::links::follow;

const JANUARY: &str = "january-launch";
const SPRING: &str = "spring";
const NOTED: &str = "SELECT count(*) AS n FROM plan_arrivals";

fn from(campaign: &str, source: &str) -> NoteArrival {
    NoteArrival {
        campaign: campaign.to_owned(),
        source: source.to_owned(),
        ..NoteArrival::example()
    }
}

fn counts(visits: u32, sign_ups: u32, bookings: u32) -> ResultCounts {
    ResultCounts {
        visits,
        sign_ups,
        bookings,
    }
}

impl Desk {
    fn plan(&self, name: &str) -> Id<MarketingPlan> {
        let create = CreateMarketingPlan {
            name: name.to_owned(),
            ..CreateMarketingPlan::example()
        };
        read::<MarketingPlanCreated>(self.act(ANA, &create)).plan_id
    }

    /// Its code is the place where it stands, because chance is always the same here.
    fn link(&self, plan: &Id<MarketingPlan>, source: &str) {
        let create = CreateShortLink {
            source: source.to_owned(),
            plan_id: Some(plan.clone()),
            ..CreateShortLink::example()
        };
        assert!(self.act(ANA, &create).is_ok());
        self.script("UPDATE short_links SET code = source");
    }

    fn comes(&self, person: u8, campaign: &str, source: &str) {
        assert!(self.act(person, &from(campaign, source)).is_ok());
    }

    fn result(&self, plan: &Id<MarketingPlan>) -> PlanResult {
        let asked = format!("plan_id={plan}");
        read(self.classes.office.ask::<GetPlanResult>(ANA, pairs(&asked)))
    }

    fn script(&self, sql: &'static str) {
        self.classes.office.studio.script(sql);
    }

    fn noted(&self) -> i64 {
        self.classes.office.studio.count(NOTED)
    }
}

#[test]
fn a_plan_shows_what_its_links_brought_in_by_where_they_stand() {
    let desk = Desk::open();
    let plan_id = desk.plan("January launch");
    desk.link(&plan_id, "instagram");
    desk.link(&plan_id, "door-poster");
    for _ in 0..3 {
        follow(&desk.classes.office.studio.store, "instagram").unwrap();
    }
    // Flo's account was made just now, Eve's long ago.
    desk.script("UPDATE people SET created_at = 1799157600000 WHERE given_name = 'Flo'");
    desk.comes(EVE, JANUARY, "instagram");
    desk.comes(FLO, JANUARY, "door-poster");
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 5);
    }
    let [first, second] = ["2027-01-08", "2027-01-09"].map(|day| desk.class(day, 5));
    // Gus did not come from the plan, and one of Eve's was cancelled.
    for person in [EVE, FLO, GUS] {
        assert!(desk.book(person, &first).is_ok());
    }
    let made: BookingMade = read(desk.book(EVE, &second));
    desk.cancel(EVE, &made.booking_id);
    let result = desk.result(&plan_id);
    assert_eq!(result.all, counts(3, 1, 2));
    let places = result.by_source.into_iter();
    let places: Vec<_> = places.map(|one| (one.source, one.counts)).collect();
    assert_eq!(
        places,
        [
            ("door-poster".to_owned(), counts(0, 1, 1)),
            ("instagram".to_owned(), counts(3, 0, 1)),
        ]
    );
}

#[test]
fn a_booking_counts_for_the_last_plan_before_it() {
    let mut desk = Desk::open();
    let plans = ["January launch", "Spring"].map(|name| desk.plan(name));
    let bookings = |desk: &Desk| {
        let results = plans.each_ref().map(|plan| desk.result(plan));
        results.map(|result| result.all.bookings)
    };
    desk.give_pass(EVE, 5);
    let classes = ["2027-01-10", "2027-01-11", "2027-01-12"].map(|day| desk.class(day, 5));
    let [before, between, after] = &classes;
    assert!(desk.book(EVE, before).is_ok());
    assert_eq!(bookings(&desk), [0, 0]);
    desk.at("2027-01-05T15:00:00Z");
    desk.comes(EVE, JANUARY, "instagram");
    assert!(desk.book(EVE, between).is_ok());
    assert_eq!(bookings(&desk), [1, 0]);
    desk.at("2027-01-06T15:00:00Z");
    desk.comes(EVE, SPRING, "instagram");
    desk.at("2027-01-06T16:00:00Z");
    assert!(desk.book(EVE, after).is_ok());
    assert_eq!(bookings(&desk), [1, 1]);
}

#[test]
fn a_booking_counts_for_thirty_days() {
    let mut desk = Desk::open();
    let plan_id = desk.plan("January launch");
    desk.give_pass(EVE, 5);
    desk.comes(EVE, JANUARY, "instagram");
    desk.script("UPDATE plan_arrivals SET arrived_at = arrived_at - 30 * 86400000");
    let [in_time, too_late] = ["2027-01-10", "2027-01-11"].map(|day| desk.class(day, 5));
    assert!(desk.book(EVE, &in_time).is_ok());
    desk.at("2027-01-05T14:00:01Z");
    assert!(desk.book(EVE, &too_late).is_ok());
    assert_eq!(desk.result(&plan_id).all.bookings, 1);
}

#[test]
fn what_the_desk_books_is_not_what_a_plan_brought_in() {
    let desk = Desk::open();
    let plan_id = desk.plan("January launch");
    // Whoever works here is never counted, and neither is a tag that no plan has.
    desk.comes(ANA, JANUARY, "instagram");
    desk.comes(EVE, "black-friday", "instagram");
    assert_eq!(desk.noted(), 0);
    desk.comes(EVE, JANUARY, "instagram");
    // Cy came as a client once, before they began to work here.
    desk.script(
        "INSERT INTO plan_arrivals
         SELECT 'per_00000000030000000000000000', arrived_at, plan_id, source, medium, 0
         FROM plan_arrivals",
    );
    let class = desk.class("2027-01-08", 5);
    let for_eve = openmind_contract::bookings::BookForClient {
        session_id: class,
        person_id: id(EVE),
        ..openmind_contract::bookings::BookForClient::example()
    };
    assert!(desk.act(CY, &for_eve).is_ok());
    assert_eq!(desk.result(&plan_id).all, counts(0, 0, 0));
}

#[test]
fn an_arrival_is_noted_once_a_day_and_forgotten_after_400_days() {
    let mut desk = Desk::open();
    let plan_id = desk.plan("January launch");
    desk.comes(EVE, JANUARY, "instagram");
    desk.at("2027-01-05T18:00:00Z");
    desk.comes(EVE, JANUARY, "instagram");
    assert_eq!(desk.noted(), 1);
    desk.link(&plan_id, "email");
    desk.comes(EVE, JANUARY, "email");
    assert_eq!(desk.noted(), 2);
    // The links of a plan that was put away still work.
    assert!(desk.act(ANA, &ArchiveMarketingPlan { plan_id }).is_ok());
    desk.comes(FLO, JANUARY, "instagram");
    assert_eq!(desk.noted(), 3);
    let run = |desk: &Desk| {
        let studio = &desk.classes.office.studio;
        let actor = Actor::Job(OwnWork::TimedJobs);
        let ask = Ask {
            now: desk.classes.office.now,
            ..studio.ask(&actor)
        };
        run_due(&studio.store, &ask).unwrap();
        desk.noted()
    };
    desk.at("2028-02-09T13:00:00Z");
    assert_eq!(run(&desk), 3);
    desk.at("2028-02-10T18:00:01Z");
    assert_eq!(run(&desk), 0);
}

#[test]
fn only_marketing_sees_a_result() {
    let desk = Desk::open();
    let asked = format!("plan_id={}", desk.plan("January launch"));
    let office = &desk.classes.office;
    let seen = office.ask::<GetPlanResult>(EVE, pairs(&asked));
    assert_eq!(code(seen), Some(ProblemCode::NotAllowed));
    let gone =
        office.ask::<GetPlanResult>(ANA, pairs(&format!("plan_id={}", id::<MarketingPlan>(9))));
    assert_eq!(code(gone), Some(ProblemCode::NotFound));
}

#[test]
fn a_guardian_brings_a_child_and_a_place_in_the_line_is_no_booking() {
    let desk = Desk::open();
    let plan_id = desk.plan("January launch");
    desk.comes(EVE, JANUARY, "instagram");
    for person in [EVE, FLO, GUS] {
        desk.give_pass(person, 5);
    }
    let set = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(GUS),
        can_book: true,
        can_pay: false,
    };
    assert!(desk.act(ANA, &set).is_ok());
    let [class, full] =
        [("2027-01-08", 5), ("2027-01-09", 1)].map(|(day, places)| desk.class(day, places));
    let for_gus = BookSession {
        person_id: Some(id(GUS)),
        ..booking(&class)
    };
    assert!(desk.act(EVE, &for_gus).is_ok());
    assert!(desk.book(FLO, &full).is_ok());
    assert_eq!(desk.wait(EVE, &full).state, BookingState::Waitlisted);
    assert_eq!(desk.result(&plan_id).all.bookings, 1);
}

#[test]
fn someone_is_new_only_once() {
    let mut desk = Desk::open();
    let plans = ["January launch", "Spring"].map(|name| desk.plan(name));
    desk.script("UPDATE people SET created_at = 1799157600000 WHERE given_name = 'Flo'");
    desk.comes(FLO, JANUARY, "instagram");
    desk.at("2027-01-05T14:10:00Z");
    desk.comes(FLO, SPRING, "instagram");
    let new = plans.map(|plan| desk.result(&plan).all.sign_ups);
    assert_eq!(new, [1, 0]);
}

#[test]
fn a_client_cannot_put_words_into_the_result_or_fill_it() {
    let mut desk = Desk::open();
    let plans = ["January launch", "Spring"].map(|name| desk.plan(name));
    for minute in 10..40 {
        desk.at(&format!("2027-01-05T14:{minute}:00Z"));
        let campaign = if minute % 2 == 0 { JANUARY } else { SPRING };
        desk.comes(EVE, campaign, "buy-pills-now");
    }
    assert_eq!(desk.noted(), 10);
    desk.script("UPDATE plan_arrivals SET is_new = 1");
    let result = desk.result(&plans[0]);
    let sources = result.by_source.into_iter().map(|one| one.source);
    assert_eq!(sources.collect::<Vec<_>>(), ["other"]);
}
