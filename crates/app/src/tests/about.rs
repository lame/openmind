//! Actions whose rules ask what they are about, beside the whole action as it runs today: for the
//! bookings of oneself, of a child, of others, for classes one teaches and those of another
//! studio. The rules must give the same answer, and the same reason for a no.

use std::collections::BTreeSet;
use std::sync::LazyLock;
use std::thread;

use openmind_contract::people::SetGuardian;
use openmind_core::access::{OwnWork, Scope};
use openmind_core::role::Permission;
use openmind_policy::{ACTIONS, RULES, Rules};
use openmind_ports::decide::{About, Decider, Question, Verdict};
use openmind_ports::repos::{Repos, Store};

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, Office, on_website};
use super::rules::{asks_what_it_is_about, custom, groups_of, named, places};
use super::*;
use crate::action::{Facts, Risk, RuledBy, Stop};

mod access;
mod classes;
mod clients;
mod flags;
mod marketing;
mod money;
mod people;
mod proposals;
mod reports;
mod teaching;
mod team;

/// What an action says it is about, for an input.
type AboutOf = fn(&dyn Store, &Ask<'_>, &str) -> Vec<About>;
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

type Reading<'a> = dyn Fn(&dyn Repos) -> Result<Vec<About>, Stop> + 'a;

fn seen(store: &dyn Store, about: &Reading<'_>) -> Vec<About> {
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
            let about = seen(store, &|repos| command.about_each(repos, ask));
            let is_serious = command.risk() >= Risk::ReachesPeople;
            if matches!(C::RULED_BY, RuledBy::TakesThere | RuledBy::TakesAnywhere) {
                let mut there = about.iter().filter(|about| about.takes.is_some());
                assert!(there.all(|about| about.is_serious == is_serious), "{input}");
            } else {
                let is_known = groups_of(C::FACTS.name).contains("risk.serious");
                assert!(is_known || !is_serious, "{input}");
            }
            about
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
            seen(store, &|repos| query.about_each(repos, ask))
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

/// Whether the rules answer as the whole action does. A yes must be the same yes.
fn is_as_good(asked: &Asked, new: Verdict) -> bool {
    if new == asked.today || asked.today == Verdict::Yes {
        return new == asked.today;
    }
    if new == Verdict::SecondFactor {
        return true;
    }
    if asked.case.is_missing {
        return new != Verdict::Yes || asked.today == Verdict::NotFound;
    }
    comes_later(asked, new)
}

/// The reason for a no may differ where today's answer comes before anything is read, or after the
/// door.
fn comes_later(asked: &Asked, new: Verdict) -> bool {
    let is_no = new != Verdict::Yes;
    let is_for_staff = asked.case.is_for_staff;
    match asked.today {
        Verdict::NotAllowed => {
            is_for_staff && matches!(new, Verdict::NotFound | Verdict::PersonOnly)
        }
        Verdict::PersonOnly => is_for_staff && is_no,
        // The action itself keeps every website out, and the rules do not know it.
        Verdict::OnOurPages => asked.case.facts.name == "pay_my_bill",
        Verdict::SignIn => is_no && matches!(asked.actor, Actor::Job(_)),
        // Today asks for a better sign-in before it looks at the rest. Whoever could do it with one
        // must hear that a better sign-in is missing.
        Verdict::FreshSignIn | Verdict::StrongSignIn => {
            let is_told = matches!(new, Verdict::FreshSignIn | Verdict::StrongSignIn);
            is_told || is_no && asked.is_refused_anyway
        }
        // Today stops at the door before reading what the action is about.
        Verdict::SecondFactor => is_no,
        Verdict::Yes | Verdict::NotFound | Verdict::PersonAgrees => false,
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
    office: Office,
    cases: Vec<Case>,
    /// Who asks. Where nothing is about one person, one of them is enough.
    who: &'static [u8],
}

const EVERYONE: &[u8] = &[BO, EVE, FLO, GUS];

const SCENES: [fn() -> Scene; 13] = [
    access::scene,
    classes::scene,
    clients::scene,
    flags::scene,
    marketing::scene,
    money::scene,
    people::scene,
    proposals::scene,
    reports::scene,
    teaching::scene,
    teaching::visit_scene,
    team::scene,
    team::pay_scene,
];

/// Eve may book for Gus. Flo looks after Gus too, and may not.
pub(super) fn look_after(desk: &Desk) {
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
const SOME: [&[Permission]; 20] = [
    &[Permission::ScheduleView],
    &[Permission::ScheduleEdit],
    &[Permission::ScheduleView, Permission::ScheduleEdit],
    &[Permission::BookingsEdit],
    &[Permission::BookingsEdit, Permission::PeopleSensitive],
    &[Permission::ScheduleView, Permission::PeopleSensitive],
    &[Permission::TasksEdit],
    &[Permission::TeamView],
    &[Permission::TeamEdit],
    &[Permission::MarketingEdit],
    &[Permission::MarketingApprove],
    &[Permission::PayEdit],
    &[Permission::PayEdit, Permission::RolesEdit],
    &[Permission::PeopleEdit],
    &[Permission::CompanyEdit],
    &[Permission::MarketingEdit, Permission::PeopleView],
    &[
        Permission::MarketingEdit,
        Permission::PeopleView,
        Permission::MoneyView,
    ],
    &[Permission::MarketingApprove, Permission::PassesAdjust],
    &[Permission::ReportsView],
    &[Permission::MarketingEdit, Permission::MarketingApprove],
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
    // What a report takes, but not all of it in one studio.
    let [here, elsewhere] = [1, 11].map(|number| Scope::Studio(id(number)));
    roles.push(vec![
        custom(&[Permission::ReportsView], &here),
        custom(&[Permission::PeopleView, Permission::MoneyView], &elsewhere),
    ]);
    roles
}

/// Clients, the one who teaches, and others, each with every role in each place, however they signed
/// in, and their agents.
fn callers(roles: &[Vec<RoleAt>], who: &[u8]) -> Vec<Actor> {
    let mut callers = vec![Actor::Visitor, Actor::Job(OwnWork::TimedJobs)];
    let no_money = ApiScope::ALL.into_iter();
    let no_money: Vec<_> = no_money
        .filter(|scope| *scope != ApiScope::ReadMoney)
        .collect();
    for number in who.iter().copied() {
        callers.push(on_website(number).0);
        for roles in roles {
            // The strongest last, just before their agents.
            for strength in [Strength::Usual, Strength::Fresh, Strength::Strong] {
                callers.push(Actor::Person {
                    id: id(number),
                    roles: roles.clone(),
                    held_back: Vec::new(),
                    strength,
                });
            }
            for scopes in [vec![], no_money.clone(), ApiScope::ALL.to_vec()] {
                callers.push(Actor::Agent {
                    person: id(number),
                    roles: roles.clone(),
                    held_back: Vec::new(),
                    grant: id(number),
                    scopes,
                });
            }
        }
        callers.extend(held_back_callers(number));
    }
    callers
}

fn held_back_callers(number: u8) -> Vec<Actor> {
    let mut callers = Vec::new();
    for role in Role::ALL {
        for at in &places() {
            for strength in [Strength::Usual, Strength::Fresh] {
                callers.push(held_back_person(number, role, at, strength));
            }
        }
    }
    callers
}

fn held_back_person(number: u8, role: Role, at: &Scope, strength: Strength) -> Actor {
    Actor::Person {
        id: id(number),
        roles: Vec::new(),
        held_back: vec![named(role, at)],
        strength,
    }
}

/// How the whole action answers. Whatever comes from behind the door is a yes.
fn of_whole(case: &Case, outcome: Outcome) -> Verdict {
    let Err(failed) = outcome else {
        return Verdict::Yes;
    };
    // The place of someone else, which it says in this way.
    if case.facts.name == "start_checkout" && failed.problem.code == ProblemCode::DoesNotFit {
        return Verdict::NotFound;
    }
    let at_the_door = [
        (ProblemCode::NotFound, Verdict::NotFound),
        (ProblemCode::NeedsSignIn, Verdict::SignIn),
        (ProblemCode::NotAllowed, Verdict::NotAllowed),
        (ProblemCode::NeedsPerson, Verdict::PersonOnly),
        (ProblemCode::NeedsFreshSignIn, Verdict::FreshSignIn),
        (ProblemCode::NeedsStrongSignIn, Verdict::StrongSignIn),
        (ProblemCode::NeedsSecondFactor, Verdict::SecondFactor),
        (ProblemCode::OnOurPagesOnly, Verdict::OnOurPages),
    ];
    let code = failed.problem.code;
    // These are about who asks too, so they must not pass for a yes. No case here meets them.
    let is_of_two = matches!(
        code,
        ProblemCode::NeedsReview | ProblemCode::NeedsSecondPerson
    );
    assert!(!is_of_two, "{} says {code:?}", case.facts.name);
    let found = at_the_door.iter().find(|(one, _)| *one == code);
    found.map_or(Verdict::Yes, |(_, verdict)| *verdict)
}

/// One question, what it is about, and what the whole action answered.
struct Asked {
    case: Case,
    actor: Actor,
    about: Vec<About>,
    from_elsewhere: bool,
    today: Verdict,
    /// An agent with every scope, of someone who may. Only a person's own yes is missing.
    lacks_a_person: bool,
    /// Someone who may not do it with the strongest sign-in either.
    is_refused_anyway: bool,
}

/// Worked out once for all tests, because each whole action takes a while.
static ASKED: LazyLock<Vec<Asked>> = LazyLock::new(|| {
    thread::scope(|scope| {
        let scenes = SCENES.map(|scene| scope.spawn(move || ask_all(&scene())));
        let asked = scenes.into_iter().map(|one| one.join().unwrap());
        asked.flatten().collect()
    })
});

/// What the rules said to one of them, and which rules settled it.
struct Answered {
    new: Verdict,
    settled_by: BTreeSet<String>,
}

/// The answers to all of `ASKED`, in the same order. Worked out once too.
static ANSWERED: LazyLock<Vec<Answered>> = LazyLock::new(|| {
    let answers = |part: &[Asked]| {
        let rules = Rules::read().unwrap().noting();
        let answer = |asked: &Asked| Answered {
            new: asked.answer(&rules),
            settled_by: rules.take_noted(),
        };
        part.iter().map(answer).collect::<Vec<_>>()
    };
    thread::scope(|scope| {
        let parts = ASKED.chunks(ASKED.len().div_ceil(8));
        let parts: Vec<_> = parts
            .map(|part| scope.spawn(move || answers(part)))
            .collect();
        let answered = parts.into_iter().map(|one| one.join().unwrap());
        answered.flatten().collect()
    })
});

/// The same one with the same roles, however they signed in.
fn is_same_person(one: &Actor, other: &Actor) -> bool {
    let who = |actor: &Actor| {
        if let Actor::Person {
            id,
            roles,
            held_back,
            ..
        } = actor
        {
            return Some((id.clone(), roles.clone(), held_back.clone()));
        }
        None
    };
    who(one).is_some() && who(one) == who(other)
}

fn ask_all(scene: &Scene) -> Vec<Asked> {
    let office = &scene.office;
    let store = &office.studio.store;
    let (every, few) = (
        every_role(),
        [vec![], vec![named(Role::Owner, &Scope::Company)]],
    );
    let mut all = Vec::new();
    for case in &scene.cases {
        // No role gives anything of a client's own, so none and all of it are enough there.
        let is_own = groups_of(case.facts.name).contains("of.owner");
        let mut may_the_person = false;
        let roles: &[_] = if is_own { &few } else { &every };
        for actor in callers(roles, scene.who) {
            let ask = Ask {
                now: office.now,
                ..office.studio.ask(&actor)
            };
            let today = of_whole(case, (case.whole)(store, &ask, &case.input));
            if matches!(actor, Actor::Person { .. }) {
                // Their agents come right after them.
                may_the_person = today == Verdict::Yes;
                // The strongest sign-in comes last, and settles it for the weaker ones before it.
                let same = all.iter_mut().rev();
                let same =
                    same.take_while(|asked: &&mut Asked| is_same_person(&asked.actor, &actor));
                same.for_each(|asked| asked.is_refused_anyway = !may_the_person);
            }
            let has_every_scope = matches!(
                &actor,
                Actor::Agent { scopes, .. } if *scopes == ApiScope::ALL
            );
            all.push(Asked {
                about: (case.about)(store, &ask, &case.input),
                today,
                is_refused_anyway: false,
                lacks_a_person: may_the_person && has_every_scope && today == Verdict::PersonOnly,
                from_elsewhere: ask.is_from_elsewhere(),
                case: case.clone(),
                actor,
            });
        }
    }
    all
}

impl Asked {
    /// The first no, or yes.
    fn answer(&self, rules: &Rules) -> Verdict {
        let mut answers = self.about.iter().map(|about| {
            let question = Question {
                actor: &self.actor,
                action: self.case.facts.name,
                about,
                from_elsewhere: self.from_elsewhere,
            };
            rules.decide(&question).unwrap()
        });
        assert!(
            answers.len() > 0,
            "what is about nothing is about `About::default`"
        );
        let no = answers.find(|answer| *answer != Verdict::Yes);
        no.unwrap_or(Verdict::Yes)
    }

    /// What is wrong with this answer, if anything is.
    fn differs(&self, new: Verdict) -> Option<String> {
        let (case, actor, today) = (&self.case, &self.actor, self.today);
        let (name, input) = (case.facts.name, &case.input);
        let is_told = matches!(new, Verdict::PersonOnly | Verdict::PersonAgrees);
        let is_good = is_as_good(self, new) && (is_told || !self.lacks_a_person);
        (!is_good).then(|| format!("{name} {input}: {new:?}, today {today:?}, {actor:?}"))
    }
}

#[test]
fn the_rules_agree_with_the_whole_action() {
    let (mut different, mut allowed) = (Vec::new(), BTreeSet::new());
    for (asked, answered) in ASKED.iter().zip(ANSWERED.iter()) {
        different.extend(asked.differs(answered.new));
        if answered.new == Verdict::Yes && asked.today == Verdict::Yes {
            allowed.insert(asked.case.facts.name);
        }
    }
    let first: Vec<_> = different.iter().step_by(different.len() / 40 + 1).collect();
    assert!(first.is_empty(), "{} differ: {first:#?}", different.len());
    let lines = ACTIONS.lines().filter(|line| line.contains("by.about"));
    let known: BTreeSet<_> = lines.filter_map(|line| line.split(':').next()).collect();
    assert_eq!(allowed, known, "each is allowed to someone here");
}

/// Whether a comparison notices that this rule is gone. Only where the rule settled something can
/// an answer change without it, so only that is asked again.
fn is_missed(rule: &str, parts: &[&str]) -> bool {
    let others = parts.iter().filter(|part| **part != rule).copied();
    let others = others.collect::<Vec<_>>().join("\n\n");
    let others = Rules::from_text(&others).unwrap();
    let id = rule
        .split_once("@id(\"")
        .and_then(|(_, rest)| rest.split('"').next());
    let id = id.expect("each rule has a name");
    let all = ASKED.iter().zip(ANSWERED.iter());
    let mut settled = all.filter(|(_, answered)| answered.settled_by.contains(id));
    settled.any(|(asked, _)| asked.differs(asked.answer(&others)).is_some())
}

#[test]
fn each_rule_about_a_thing_is_missed_when_it_is_taken_away() {
    let parts: Vec<_> = RULES.split("\n\n").collect();
    let about = parts.iter().filter(|part| asks_what_it_is_about(part));
    let about: Vec<_> = about.copied().collect();
    thread::scope(|scope| {
        for some in about.chunks(about.len().div_ceil(8)) {
            let parts = &parts;
            let missed =
                move |rule: &&str| assert!(is_missed(rule, parts), "nothing misses {rule}");
            scope.spawn(move || some.iter().for_each(missed));
        }
    });
    assert_eq!(about.len(), 39);
}
