//! Actions whose rules ask what they are about, beside the whole action as it runs today: for the
//! bookings of oneself, of a child, of others, for classes one teaches and those of another
//! studio. The rules must give the same answer, and the same reason for a no.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use openmind_contract::people::SetGuardian;
use openmind_core::access::{OwnWork, Scope};
use openmind_core::role::Permission;
use openmind_policy::{ACTIONS, RULES, Rules};
use openmind_ports::decide::{About, Decider, Question, Verdict};
use openmind_ports::repos::{Repos, Store};

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, on_website};
use super::rules::{asks_what_it_is_about, custom, groups_of, named, places};
use super::*;
use crate::action::{CalledFrom, Facts, Stop};

mod classes;
mod clients;
mod teaching;

/// What an action says it is about, for an input.
type AboutOf = fn(&dyn Store, &Ask<'_>, &str) -> About;
/// The whole action. Nothing of it is kept.
type WholeOf = fn(&dyn Store, &Ask<'_>, &str) -> Outcome;

#[derive(Clone)]
struct Case {
    facts: Facts,
    input: String,
    about: AboutOf,
    whole: WholeOf,
    /// What it asks for is not there. Then the rules may say yes, and the action finds nothing.
    is_missing: bool,
    /// Whoever works there may hear that it is not theirs, where the rules say that it is not there.
    is_for_staff: bool,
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
        is_for_staff: false,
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
        is_for_staff: false,
    }
}

fn staff_command<C: Command>(input: &C) -> Case {
    Case {
        is_for_staff: true,
        ..command(input)
    }
}

fn staff_query<Q: Query>(input: &Q) -> Case {
    Case {
        is_for_staff: true,
        ..query(input)
    }
}

/// Whether the rules answer as the whole action does. A yes must be the same yes. The reason for a no
/// may differ where today's answer comes before anything is read, or after the door.
fn is_as_good(case: &Case, actor: &Actor, new: Verdict, old: Verdict) -> bool {
    let is_no = new != Verdict::Yes;
    let is_own_later_answer = case.facts.from == CalledFrom::StudioSites;
    new == old
        || match old {
            Verdict::Yes => false,
            _ if case.is_missing => true,
            Verdict::NotAllowed => {
                case.is_for_staff && matches!(new, Verdict::NotFound | Verdict::PersonOnly)
            }
            Verdict::PersonOnly => case.is_for_staff && is_no,
            Verdict::OnOurPages => is_own_later_answer,
            Verdict::SignIn => is_no && matches!(actor, Actor::Job(_)),
            Verdict::NotFound
            | Verdict::PersonAgrees
            | Verdict::FreshSignIn
            | Verdict::StrongSignIn => false,
        }
}

fn missing(case: Case) -> Case {
    Case {
        is_missing: true,
        ..case
    }
}

/// Real things that people ask about, and what is asked.
struct Scene {
    desk: Desk,
    cases: Vec<Case>,
}

impl Scene {
    fn all() -> [Self; 3] {
        [classes::scene(), clients::scene(), teaching::scene()]
    }
}

/// Eve may book for Gus. Flo looks after Gus too, and may not.
fn look_after(desk: &Desk) {
    for (guardian, may_book) in [(EVE, true), (FLO, false)] {
        let set = SetGuardian {
            guardian_id: id(guardian),
            dependent_id: id(GUS),
            can_book: may_book,
            can_pay: true,
        };
        assert!(desk.act(ANA, &set).is_ok());
    }
}

/// Permissions that the named roles hold only together with others.
const SOME: [&[Permission]; 4] = [
    &[Permission::ScheduleView],
    &[Permission::ScheduleEdit],
    &[Permission::ScheduleView, Permission::ScheduleEdit],
    &[Permission::BookingsEdit],
];

/// Every role in each place, and none.
fn every_role() -> Vec<Vec<RoleAt>> {
    let mut roles = vec![vec![]];
    for at in &places() {
        roles.extend(Role::ALL.map(|role| vec![named(role, at)]));
        for permissions in SOME {
            roles.push(vec![custom(permissions, at)]);
        }
    }
    roles
}

/// Clients, the one who teaches, and others, each with every role in each place, and their agents.
fn callers(roles: &[Vec<RoleAt>]) -> Vec<Actor> {
    let mut callers = vec![Actor::Visitor, Actor::Job(OwnWork::TimedJobs)];
    for number in [BO, EVE, FLO, GUS] {
        callers.push(on_website(number).0);
        for roles in roles {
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

/// One question, what it is about, and what the whole action answered.
struct Asked {
    case: Case,
    actor: Actor,
    about: About,
    from_elsewhere: bool,
    today: Verdict,
}

/// Worked out once for all tests, because each whole action takes a while.
static ASKED: LazyLock<Vec<Asked>> = LazyLock::new(|| {
    let scenes = Scene::all().into_iter();
    scenes.flat_map(|scene| ask_all(&scene)).collect()
});

fn ask_all(scene: &Scene) -> Vec<Asked> {
    let office = &scene.desk.classes.office;
    let store = &office.studio.store;
    let (every, few) = (
        every_role(),
        [vec![], vec![named(Role::Owner, &Scope::Company)]],
    );
    let mut all = Vec::new();
    for case in &scene.cases {
        // No role gives anything of a client's own, so none and all of it are enough there.
        let is_own = groups_of(case.facts.name).contains("of.owner");
        for actor in callers(if is_own { &few } else { &every }) {
            let ask = Ask {
                now: office.now,
                ..office.studio.ask(&actor)
            };
            all.push(Asked {
                about: (case.about)(store, &ask, &case.input),
                today: of_whole((case.whole)(store, &ask, &case.input)),
                from_elsewhere: ask.is_from_elsewhere(),
                case: case.clone(),
                actor,
            });
        }
    }
    all
}

impl Asked {
    fn answer(&self, rules: &Rules) -> Verdict {
        let answer = rules.decide(&Question {
            actor: &self.actor,
            action: self.case.facts.name,
            about: &self.about,
            from_elsewhere: self.from_elsewhere,
        });
        answer.unwrap()
    }

    /// What is wrong with this answer, if anything is.
    fn differs(&self, new: Verdict) -> Option<String> {
        let (case, actor, today) = (&self.case, &self.actor, self.today);
        let (name, input) = (case.facts.name, &case.input);
        let is_good = is_as_good(case, actor, new, today);
        (!is_good).then(|| format!("{name} {input}: {new:?}, today {today:?}, {actor:?}"))
    }
}

#[test]
fn the_rules_agree_with_the_whole_action() {
    let rules = Rules::read().unwrap();
    let (mut different, mut allowed) = (Vec::new(), BTreeSet::new());
    for asked in ASKED.iter() {
        let new = asked.answer(&rules);
        different.extend(asked.differs(new));
        if new == Verdict::Yes {
            allowed.insert(asked.case.facts.name);
        }
    }
    let first: Vec<_> = different.iter().take(20).collect();
    assert!(first.is_empty(), "{} differ: {first:#?}", different.len());
    let lines = ACTIONS.lines().filter(|line| line.contains("by.about"));
    let known: BTreeSet<_> = lines.filter_map(|line| line.split(':').next()).collect();
    assert_eq!(allowed, known, "each is allowed to someone here");
}

#[test]
fn each_rule_about_a_thing_is_missed_when_it_is_taken_away() {
    let parts: Vec<_> = RULES.split("\n\n").collect();
    let about = parts.iter().filter(|part| asks_what_it_is_about(part));
    let mut count = 0_u32;
    for rule in about {
        let others = parts.iter().filter(|part| *part != rule).copied();
        let others = others.collect::<Vec<_>>().join("\n\n");
        let others = Rules::from_text(&others).unwrap();
        let speaks_of = |name| {
            let mut groups = groups_of(name).split(' ').chain([name]);
            groups.any(|one| rule.contains(&format!("Action::\"{one}\"")))
        };
        let mut answers = ASKED
            .iter()
            .filter(|asked| speaks_of(asked.case.facts.name));
        let is_missed = answers.any(|asked| asked.differs(asked.answer(&others)).is_some());
        assert!(is_missed, "nothing misses {rule}");
        count = count.saturating_add(1);
    }
    assert_eq!(count, 9);
}
