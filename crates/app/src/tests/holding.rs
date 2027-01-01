//! How long each action and each job holds the database. Everyone else waits meanwhile, so none may
//! take long, also at a large studio (`docs/design/32-slow-work.md`).
//!
//! Steps of `SQLite` are counted, because a clock says something else on each computer. The same
//! studio is made in two sizes. What grows between them grows on up to a large one.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use futures_util::FutureExt;
use openmind_core::access::OwnWork;
use openmind_ports::database::SqlValue;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Repos, Store, Work};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use super::apart::Asking;
use super::*;
use crate::actions::{Visit, visit};
use crate::jobs::run_due;
use crate::pieces::{AT_ONCE, Pieces};

mod special;

/// Bookings of a large studio after some years.
const LARGE: u64 = 300_000;
/// The sessions of the two that are counted, with seven bookings each.
const SESSIONS: [i64; 2] = [2_000, 4_000];
const OF_EACH: u64 = 7;
/// A piece of a report is this much smaller here, as the studio is.
const SMALLER: u32 = 20;
/// At most about 90 ms on the computers this was measured on, and two to three times as long on the
/// platform.
const MOST: u64 = 1_000_000;
/// What takes longer today, and how long it may. This list only gets shorter: what has become quick is
/// taken out.
const LONGER: [(&str, u64); 0] = [];
/// Jobs that do as much at once as a piece of a report.
const IN_STEPS: [JobName; 2] = [JobName::WriteToClients, JobName::ForgetArrivals];
/// Actions that answer a page which is as large as a piece of a report.
const PAGES: [&str; 1] = ["read_export"];
/// How many actions find something to do here. The others end early, and nothing is known of them. This
/// only goes up.
const ANSWERED: usize = 260;

#[test]
fn nothing_holds_the_database_for_long() {
    let [small, large] = SESSIONS.map(held);
    // What is no action has a name of several words.
    let actions = large.iter().filter(|(name, _)| !name.contains(' '));
    let answered = actions.filter(|(_, held)| held.is_answered).count();
    assert!(answered >= ANSWERED, "{answered} find something to do");
    for (name, large) in &large {
        let steps = at_a_large_one([small[name], *large]);
        let longer = LONGER.iter().find(|(longer, _)| longer == name);
        if let Some((_, most)) = longer {
            assert!(steps > MOST, "{name} is quick now, take it out: {steps}");
            assert!(steps <= *most, "{name} got longer: {steps} steps");
        } else {
            assert!(steps <= MOST, "{name} holds up everyone: {steps} steps");
        }
    }
    assert!(LONGER.iter().all(|(name, _)| large.contains_key(*name)));
}

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    /// The longest time in one go.
    steps: u64,
    in_pieces: bool,
    is_answered: bool,
}

/// What it takes at a large studio, in a straight line from the two.
fn at_a_large_one([small, large]: [Held; 2]) -> u64 {
    let [few, many] =
        SESSIONS.map(|sessions| u64::try_from(sessions).unwrap().saturating_mul(OF_EACH));
    let grows = large.steps.saturating_sub(small.steps);
    let with = |bookings: u64| {
        let steps = grows.saturating_mul(bookings);
        steps.checked_div(many.saturating_sub(few)).unwrap()
    };
    let fixed = small.steps.saturating_sub(with(few));
    let times = if large.in_pieces { SMALLER } else { 1 };
    fixed
        .saturating_mul(u64::from(times))
        .saturating_add(with(LARGE))
}

/// Counts the steps of each transaction.
struct Watched<'a> {
    store: &'a SqlStore<Sqlite>,
    longest: Cell<u64>,
}

impl Watched<'_> {
    fn count(&self, work: impl FnOnce() -> Result<(), DbFault>) -> Result<(), DbFault> {
        let before = self.store.0.steps();
        let went = work();
        let took = self.store.0.steps().saturating_sub(before);
        self.longest.set(self.longest.get().max(took));
        went
    }
}

impl Store for Watched<'_> {
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault> {
        self.count(|| self.store.change(work))
    }

    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault> {
        self.count(|| self.store.look(work))
    }
}

pub(super) fn now() -> Timestamp {
    "2027-01-01T05:00:00Z".parse().unwrap()
}

pub(super) fn studio(sessions: i64) -> Studio {
    let studio = Studio::empty();
    let made = studio.store.0.transact(|tx| {
        tx.script(
            "PRAGMA defer_foreign_keys = ON;
             CREATE TEMP TABLE size (sessions INTEGER, people INTEGER, now INTEGER) STRICT;",
        )?;
        let size = [sessions, sessions / 10, now().as_millisecond()].map(SqlValue::Int);
        tx.run("INSERT INTO size VALUES (?, ?, ?)", &size)?;
        tx.script(include_str!("holding/studio.sql"))
    });
    made.unwrap();
    // Its books have only what is counted here.
    studio.is_spoiled.set(true);
    studio
}

fn held(sessions: i64) -> BTreeMap<String, Held> {
    let studio = studio(sessions);
    let mut all = Actions {
        studio: &studio,
        ids: things(&studio),
        found: RefCell::default(),
    };
    visit(&mut all);
    special::all(&all);
    let mut found = all.found.into_inner();
    for job in JobName::INSIDE {
        found.insert(format!("{job:?}"), runs(job, &studio));
    }
    found
}

/// One of each kind that is there, by the beginning of its id. The bookings are of the next session.
const THINGS: [&str; 13] = [
    "SELECT merchant_id AS id FROM merchants",
    "SELECT min(studio_id) AS id FROM studios",
    "SELECT service_id AS id FROM services",
    "SELECT min(product_id) AS id FROM products",
    "SELECT min(session_id) AS id FROM sessions WHERE state = 'open'
       AND studio_id = (SELECT min(studio_id) FROM studios)",
    "SELECT min(booking_id) AS id FROM bookings WHERE session_id = ?",
    "SELECT min(person_id) AS id FROM bookings WHERE session_id = ?",
    "SELECT max(entitlement_id) AS id FROM entitlements",
    "SELECT max(order_id) AS id FROM orders",
    "SELECT min(membership_id) AS id FROM memberships",
    "SELECT import_id AS id FROM imports",
    "SELECT export_id AS id FROM exports",
    "SELECT min(campaign_id) AS id FROM campaigns",
];

fn things(studio: &Studio) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for sql in THINGS {
        let next = all.get("ses_").map(String::as_str);
        let given: &[SqlValue] = if sql.contains('?') {
            &[next.into()]
        } else {
            &[]
        };
        let id = studio
            .store
            .0
            .look(|tx| tx.rows(sql, given, |row| row.text("id")));
        let id: Result<Vec<String>, DbFault> = id;
        let id = id.unwrap().remove(0);
        all.insert(id[..4].to_owned(), id);
    }
    all
}

struct Actions<'a> {
    studio: &'a Studio,
    ids: BTreeMap<String, String>,
    found: RefCell<BTreeMap<String, Held>>,
}

impl Actions<'_> {
    /// The example, about things that are there and about a whole year.
    fn input(&self, example: &impl Serialize) -> String {
        let mut input = serde_json::to_value(example).unwrap();
        self.about("", &mut input);
        input.to_string()
    }

    fn about(&self, field: &str, value: &mut Value) {
        match value {
            Value::String(text) if text.len() == 30 => {
                if let Some(id) = self.ids.get(&text[..4]) {
                    text.clone_from(id);
                }
            }
            Value::String(text) if text.len() == 10 && field == "from" => {
                "2026-01-01".clone_into(text);
            }
            Value::String(text) if text.len() == 10 && field == "until" => {
                "2026-12-31".clone_into(text);
            }
            Value::Array(all) => all.iter_mut().for_each(|one| self.about(field, one)),
            Value::Object(all) => all
                .iter_mut()
                .for_each(|(field, one)| self.about(field, one)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }

    fn ask<Q: Query>(&self, name: &str, query: &Q) {
        self.ask_with::<Q>(name, &self.input(query));
    }

    fn ask_as_it_is<Q: Query>(&self, name: &str, query: &Q) {
        self.ask_with::<Q>(name, &serde_json::to_string(query).unwrap());
    }

    fn ask_with<Q: Query>(&self, name: &str, input: &str) {
        self.watch(name, |store, ask| {
            let sent = Sent {
                input: Input::Json(input),
                idempotency_key: None,
            };
            answer::<Q>(store, ask, sent)
        });
    }

    /// What no action does, until it answers that nothing is left. Nothing of it stays.
    fn look_at(&self, name: &str, mut work: impl FnMut(&dyn Repos) -> Result<bool, DbFault>) {
        let watched = Watched {
            store: &self.studio.store,
            longest: Cell::default(),
        };
        let mut held = Held {
            is_answered: true,
            ..Held::default()
        };
        loop {
            let mut has_more = false;
            let done = watched.change(&mut |repos| {
                has_more = work(repos)?;
                Ok(Ending::Undo)
            });
            done.unwrap();
            if !has_more {
                break;
            }
            held.in_pieces = true;
        }
        held.steps = watched.longest.get();
        self.found.borrow_mut().insert(name.to_owned(), held);
    }

    /// The command has to find something to do.
    fn change<C: Command>(&self, name: &str, command: &C) {
        let input = serde_json::to_string(command).unwrap();
        self.watch(name, |store, ask| preview::<C>(store, ask, &input));
        assert!(self.found.borrow()[name].is_answered, "{name} was refused");
    }

    fn watch(&self, name: &str, act: impl Fn(&Watched<'_>, &Ask<'_>) -> Outcome) {
        let pieces = Pieces::of(AT_ONCE / SMALLER);
        let watched = Watched {
            store: &self.studio.store,
            longest: Cell::default(),
        };
        let actor = Actor::Person {
            id: "per_0000000001000000000000000a".parse().unwrap(),
            roles: vec![RoleAt {
                role: HeldRole::Named(Role::Owner),
                at: Scope::Company,
            }],
            strength: Strength::Strong,
            held_back: Vec::new(),
        };
        let ask = Ask {
            now: now(),
            pieces: Some(&pieces),
            ..self.studio.ask(&actor)
        };
        let mut held = Held {
            in_pieces: PAGES.iter().any(|page| name.starts_with(page)),
            ..Held::default()
        };
        held.is_answered = loop {
            let outcome = act(&watched, &ask);
            if !pieces.go_on() {
                break outcome.is_ok();
            }
            held.in_pieces = true;
        };
        held.steps = watched.longest.get();
        self.found.borrow_mut().insert(name.to_owned(), held);
    }
}

impl Visit for Actions<'_> {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.ask(Q::FACTS.name, &Q::example());
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        let input = self.input(&C::example());
        self.watch(C::FACTS.name, |store, ask| preview::<C>(store, ask, &input));
    }
}

/// The longest step of a job, until it has nothing more to do.
fn runs(job: JobName, studio: &Studio) -> Held {
    // Only this one is due.
    let set = studio.store.0.transact(|tx| {
        tx.run("DELETE FROM jobs", &[])?;
        for other in JobName::INSIDE.into_iter().filter(|other| *other != job) {
            let name = serde_json::to_value(other).unwrap();
            let name = name.as_str().unwrap();
            let sql = "INSERT INTO jobs (job, next_at) VALUES (?, 9000000000000)";
            tx.run(sql, &[name.into()])?;
        }
        Ok::<_, DbFault>(())
    });
    set.unwrap();
    let watched = Watched {
        store: &studio.store,
        longest: Cell::default(),
    };
    let actor = Actor::Job(OwnWork::TimedJobs);
    let mut at = now();
    // It has the books that are counted in another way.
    Asking::at(studio, at).fill();
    let pieces = Pieces::of(AT_ONCE / SMALLER);
    for _ in 0..200 {
        let ask = Ask {
            now: at,
            pieces: Some(&pieces),
            sends_marketing: true,
            ..studio.ask(&actor)
        };
        let asking = Asking::at(studio, at);
        let next = run_due(
            &watched,
            &ask,
            &JobName::INSIDE,
            Some(&asking),
            async |now| now,
        );
        let next = next.now_or_never().unwrap().unwrap();
        if next.duration_since(at).as_secs() > 10 {
            break;
        }
        at = next;
    }
    let failed = studio.store.0.look(|tx| {
        let sql = "SELECT job FROM jobs WHERE faults_in_a_row > 0";
        tx.rows(sql, &[], |row| row.text("job"))
    });
    let failed: Result<Vec<String>, DbFault> = failed;
    assert_eq!(failed.unwrap(), Vec::<String>::new(), "no job fails here");
    Held {
        steps: watched.longest.get(),
        in_pieces: IN_STEPS.contains(&job),
        ..Held::default()
    }
}
