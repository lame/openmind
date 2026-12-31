//! Actions whose rules ask what they are about, beside the whole action as it runs today: for the
//! bookings of oneself, of a child, of others, for classes one teaches and those of another
//! studio. The rules must give the same answer, and the same reason for a no.

use std::collections::BTreeSet;

use openmind_contract::bookings::{
    BookSession, BookingMade, CancelBooking, CheckIn, GetBookingOptions, GetRoster, ListMyBookings,
    MarkNoShow, UndoCheckIn,
};
use openmind_contract::people::SetGuardian;
use openmind_core::access::OwnWork;
use openmind_core::id::{Booking, Session};
use openmind_core::role::Permission;
use openmind_policy::{ACTIONS, RULES, Rules};
use openmind_ports::decide::{About, Decider, Question, Verdict};
use openmind_ports::repos::{Repos, Store};

use super::booking::{Desk, EVE, FLO, GUS, booking};
use super::office::{ANA, BO, on_website};
use super::rules::{custom, named, names_actions, places};
use super::second_factor::read;
use super::*;
use crate::action::{Facts, Stop};

/// What an action says it is about, for an input.
type AboutOf = fn(&dyn Store, &Ask<'_>, &str) -> About;
/// The whole action. Nothing of it is kept.
type WholeOf = fn(&dyn Store, &Ask<'_>, &str) -> Outcome;

struct Case {
    facts: Facts,
    input: String,
    about: AboutOf,
    whole: WholeOf,
    /// What it asks for is not there. Then the rules may say yes, and the action finds nothing.
    is_missing: bool,
}

type Reading<'a> = dyn Fn(&dyn Repos) -> Result<About, Stop> + 'a;

fn seen(store: &dyn Store, about: &Reading<'_>) -> About {
    let mut found = None;
    store
        .look(&mut |repos| {
            found = Some(about(repos).unwrap());
            Ok(())
        })
        .unwrap();
    found.unwrap()
}

fn command<C: Command>(input: &C) -> Case {
    Case {
        facts: C::FACTS,
        input: serde_json::to_string(input).unwrap(),
        about: |store, ask, input| {
            let command: C = serde_json::from_str(input).unwrap();
            seen(store, &|repos| command.about(repos, ask))
        },
        whole: preview::<C>,
        is_missing: false,
    }
}

fn query<Q: Query>(input: &Q) -> Case {
    Case {
        facts: Q::FACTS,
        input: serde_json::to_string(input).unwrap(),
        about: |store, ask, input| {
            let query: Q = serde_json::from_str(input).unwrap();
            seen(store, &|repos| query.about(repos, ask))
        },
        whole: |store, ask, input| {
            let sent = Sent {
                input: Input::Json(input),
                idempotency_key: None,
            };
            answer::<Q>(store, ask, sent)
        },
        is_missing: false,
    }
}

fn missing(case: Case) -> Case {
    Case {
        is_missing: true,
        ..case
    }
}

/// A class in studio 1 that Bo teaches, with Eve, her child Gus, and Flo in it.
struct Scene {
    desk: Desk,
    class: Id<Session>,
    of_eve: Id<Booking>,
    of_gus: Id<Booking>,
}

impl Scene {
    fn set() -> Self {
        let mut desk = Desk::open();
        for person in [EVE, FLO, GUS] {
            desk.give_pass(person, 5);
        }
        for (guardian, may_book) in [(EVE, true), (FLO, false)] {
            let set = SetGuardian {
                guardian_id: id(guardian),
                dependent_id: id(GUS),
                can_book: may_book,
                can_pay: true,
            };
            assert!(desk.act(ANA, &set).is_ok());
        }
        let class = desk.class("2027-01-08", 9);
        let of_eve: BookingMade = read(desk.book(EVE, &class));
        let for_gus = BookSession {
            person_id: Some(id(GUS)),
            ..booking(&class)
        };
        let of_gus: BookingMade = read(desk.act(EVE, &for_gus));
        // Late enough to check people in and to miss them.
        desk.at("2027-01-08T23:10:00Z");
        Self {
            desk,
            class,
            of_eve: of_eve.booking_id,
            of_gus: of_gus.booking_id,
        }
    }

    fn cases(&self) -> Vec<Case> {
        let mut cases = Vec::new();
        for person_id in [None, Some(id(EVE)), Some(id(GUS))] {
            cases.push(query(&ListMyBookings {
                person_id: person_id.clone(),
            }));
            cases.push(query(&GetBookingOptions {
                session_id: self.class.clone(),
                person_id: person_id.clone(),
                attendance: None,
            }));
            cases.push(command(&BookSession {
                person_id,
                ..booking(&self.class)
            }));
        }
        for booking_id in [&self.of_eve, &self.of_gus] {
            let booking_id = booking_id.clone();
            cases.push(command(&CancelBooking { booking_id }));
        }
        let nothing = id(99);
        cases.push(missing(command(&CancelBooking {
            booking_id: nothing,
        })));
        for studio in [1, 11] {
            let of_class = |case: Case| if studio == 1 { case } else { missing(case) };
            let (studio_id, booking_id) = (id(studio), self.of_eve.clone());
            cases.push(of_class(query(&GetRoster {
                studio_id: id(studio),
                session_id: self.class.clone(),
            })));
            cases.push(of_class(command(&CheckIn {
                studio_id: id(studio),
                booking_id: booking_id.clone(),
            })));
            cases.push(of_class(command(&UndoCheckIn {
                studio_id: id(studio),
                booking_id: booking_id.clone(),
            })));
            cases.push(of_class(command(&MarkNoShow {
                studio_id,
                booking_id,
            })));
        }
        cases
    }
}

/// Clients, the one who teaches, and others, each with every role in each place, and their agents.
fn callers() -> Vec<Actor> {
    let mut roles = vec![vec![]];
    for at in &places() {
        roles.extend(Role::ALL.map(|role| vec![named(role, at)]));
        for permission in [Permission::ScheduleView, Permission::BookingsEdit] {
            roles.push(vec![custom(&[permission], at)]);
        }
    }
    let mut callers = vec![Actor::Visitor, Actor::Job(OwnWork::TimedJobs)];
    for number in [BO, EVE, FLO, GUS] {
        callers.push(on_website(number).0);
        for roles in &roles {
            callers.push(Actor::Person {
                id: id(number),
                roles: roles.clone(),
                strength: Strength::Usual,
            });
            for scopes in [vec![], vec![ApiScope::BookForMe], ApiScope::ALL.to_vec()] {
                callers.push(Actor::Agent {
                    person: id(number),
                    roles: roles.clone(),
                    grant: id(1),
                    scopes,
                });
            }
        }
    }
    callers
}

/// How the whole action answers. Whatever comes from behind the door is a yes.
fn of_whole(outcome: Outcome) -> Verdict {
    let Err(failed) = outcome else {
        return Verdict::Yes;
    };
    let at_the_door = [
        (ProblemCode::NotFound, Verdict::NotFound),
        (ProblemCode::NeedsSignIn, Verdict::SignIn),
        (ProblemCode::NotAllowed, Verdict::NotAllowed),
        (ProblemCode::NeedsPerson, Verdict::PersonOnly),
        (ProblemCode::OnOurPagesOnly, Verdict::OnOurPages),
    ];
    let code = failed.problem.code;
    let found = at_the_door.iter().find(|(one, _)| *one == code);
    found.map_or(Verdict::Yes, |(_, verdict)| *verdict)
}

fn differences(scene: &Scene, rules: &Rules) -> (Vec<String>, BTreeSet<&'static str>) {
    let office = &scene.desk.classes.office;
    let store = &office.studio.store;
    let (mut different, mut allowed) = (Vec::new(), BTreeSet::new());
    for case in scene.cases() {
        for actor in &callers() {
            let ask = Ask {
                now: office.now,
                ..office.studio.ask(actor)
            };
            let about = (case.about)(store, &ask, &case.input);
            let new = rules.decide(&Question {
                actor,
                action: case.facts.name,
                about: &about,
                from_elsewhere: false,
            });
            let new = new.unwrap();
            let old = of_whole((case.whole)(store, &ask, &case.input));
            if new == Verdict::Yes {
                allowed.insert(case.facts.name);
            }
            let is_same = new == old || case.is_missing && old != Verdict::Yes;
            if !is_same {
                let (name, input) = (case.facts.name, &case.input);
                different.push(format!("{name} {input}: {new:?}, today {old:?}, {actor:?}"));
            }
        }
    }
    (different, allowed)
}

#[test]
fn the_rules_agree_with_the_whole_action() {
    let (different, allowed) = differences(&Scene::set(), &Rules::read().unwrap());
    let first: Vec<_> = different.iter().take(20).collect();
    assert!(first.is_empty(), "{} differ: {first:#?}", different.len());
    let lines = ACTIONS.lines().filter(|line| line.contains("by.about"));
    let known: BTreeSet<_> = lines.filter_map(|line| line.split(':').next()).collect();
    assert_eq!(allowed, known, "each is allowed to someone here");
}

#[test]
fn each_rule_that_names_actions_is_missed_when_it_is_taken_away() {
    let scene = Scene::set();
    let parts: Vec<_> = RULES.split("\n\n").collect();
    let named = parts.iter().filter(|part| names_actions(part));
    let mut count = 0_u32;
    for rule in named {
        let others = parts.iter().filter(|part| *part != rule).copied();
        let others = others.collect::<Vec<_>>().join("\n\n");
        let (different, _) = differences(&scene, &Rules::from_text(&others).unwrap());
        assert!(!different.is_empty(), "nothing misses {rule}");
        count = count.saturating_add(1);
    }
    assert_eq!(count, 4);
}
