//! The rules in `policy`, beside the check of today, for every action and every kind of caller.
//! They must give the same answer, and the same reason for a no.
//!
//! Each action is asked with its example, also what takes in or gives out a file. What an action
//! finds out only once it reads, or from what it is given, is compared in `about.rs`. No need today
//! asks a visitor or a job for a better sign-in to something public. There the two would give
//! another reason.

use openmind_core::access::{Need, OwnWork};
use openmind_core::role::Permission;
use openmind_policy::{ACTIONS, RULES, Rules};
use openmind_ports::decide::{About, Decider, Question, Verdict};

use super::*;
use crate::action::{Facts, Page, Risk, Stop};
use crate::actions::{visit, with_files};
use crate::run::{admit, allow};

const CALLER: u8 = 7;
/// The person and the studio in the examples, and another studio.
const OWNER: u8 = 1;
const HERE: u8 = 1;
const ELSEWHERE: u8 = 11;

const STRENGTHS: [Strength; 3] = [Strength::Usual, Strength::Fresh, Strength::Strong];

/// An action, and what today's check asks for.
struct Known {
    facts: Facts,
    /// `None` for one that only reads.
    risk: Option<Risk>,
    need: Need,
    about: About,
}

#[derive(Default)]
struct All(Vec<Known>);

impl All {
    fn add(&mut self, facts: Facts, risk: Option<Risk>, need: Need) {
        let mut about = About::default();
        read(&need, &mut about);
        self.0.push(Known {
            facts,
            risk,
            need,
            about,
        });
    }
}

/// What an action is about, as far as its need tells.
fn read(need: &Need, about: &mut About) {
    match need {
        Need::Public | Need::SignedIn | Need::CanSomewhere(_) => {}
        Need::Own(person) => about.owner = Some(person.clone()),
        Need::Can(_, place) => {
            if !about.places.contains(place) {
                about.places.push(place.clone());
            }
        }
        Need::AnyOf(needs) => needs.iter().for_each(|need| read(need, about)),
        Need::Fresh(need) | Need::Strong(need) => read(need, about),
    }
}

impl Visit for All {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.add(Q::FACTS, None, Q::example().needs());
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        let example = C::example();
        self.add(C::FACTS, Some(example.risk()), example.needs());
    }
}

pub fn groups_of(action: &str) -> &'static str {
    let mut lines = ACTIONS.lines().filter_map(|line| line.split_once(": "));
    lines.find(|(name, _)| *name == action).unwrap().1
}

fn every_action() -> Vec<Known> {
    let mut all = All::default();
    visit(&mut all);
    for (facts, need) in with_files() {
        all.add(facts, None, need);
    }
    // Those that say what they are about are compared as a whole, in `about`.
    let by_need = |known: &Known| !groups_of(known.facts.name).contains("by.about");
    all.0.retain(by_need);
    all.0
}

fn todays(known: &Known, ask: &Ask<'_>) -> Verdict {
    let open = verdict(allow(ask, &known.facts, &known.need));
    let answer = if let Some(risk) = known.risk {
        let answer = verdict(admit(ask, &known.facts, risk, &known.need));
        // Today both an agent that may never, and one that may propose, hear that it needs a person.
        if open == Verdict::Yes && answer == Verdict::PersonOnly {
            Verdict::PersonAgrees
        } else {
            answer
        }
    } else {
        open
    };
    let checks_held_back = matches!(
        known.facts.name,
        "get_access_asked"
            | "allow_agent"
            | "create_api_key"
            | "start_my_email"
            | "finish_my_email"
            | "make_my_main_email"
            | "remove_my_email"
    );
    let asks_more = matches!(answer, Verdict::Yes | Verdict::StrongSignIn);
    if checks_held_back && ask.actor.is_held_back() && asks_more {
        Verdict::SecondFactor
    } else {
        answer
    }
}

fn verdict(answer: Result<(), Stop>) -> Verdict {
    let code = match answer {
        Ok(()) => return Verdict::Yes,
        Err(Stop::Refused(refusal)) => refusal.code,
        Err(other) => panic!("{other:?}"),
    };
    let known = [
        (ProblemCode::OnOurPagesOnly, Verdict::OnOurPages),
        (ProblemCode::NeedsSignIn, Verdict::SignIn),
        (ProblemCode::NotAllowed, Verdict::NotAllowed),
        (ProblemCode::NeedsPerson, Verdict::PersonOnly),
        (ProblemCode::NeedsFreshSignIn, Verdict::FreshSignIn),
        (ProblemCode::NeedsStrongSignIn, Verdict::StrongSignIn),
        (ProblemCode::NeedsSecondFactor, Verdict::SecondFactor),
    ];
    let found = known.iter().find(|(one, _)| *one == code);
    found.unwrap_or_else(|| panic!("{code:?}")).1
}

/// A caller, and whether they ask from a page of a website.
type Asking = (Actor, bool);

struct Compared {
    asked: usize,
    allowed: usize,
    different: Vec<String>,
}

fn compare(studio: &Studio, rules: &Rules, actions: &[Known], callers: &[Asking]) -> Compared {
    let page = Page {
        origin: "https://yoga.example".to_owned(),
        site: None,
        is_server: false,
        cookie: None,
    };
    let mut found = Compared {
        asked: 0,
        allowed: 0,
        different: vec![],
    };
    for known in actions {
        for (actor, on_a_page) in callers {
            let ask = Ask {
                page: on_a_page.then_some(&page),
                ..studio.ask(actor)
            };
            let old = todays(known, &ask);
            let new = rules.decide(&Question {
                actor,
                action: known.facts.name,
                about: &known.about,
                from_elsewhere: ask.page.is_some(),
            });
            let new = new.unwrap();
            found.asked = found.asked.saturating_add(1);
            let is_yes = usize::from(new == Verdict::Yes);
            found.allowed = found.allowed.saturating_add(is_yes);
            if new != old {
                let name = known.facts.name;
                let line = format!("{name}: {new:?}, today {old:?}, for {actor:?} {on_a_page}");
                found.different.push(line);
            }
        }
    }
    found
}

fn all_agree(callers: &[Asking]) {
    let rules = Rules::read().unwrap();
    let found = compare(&Studio::set_up(), &rules, &every_action(), callers);
    let first: Vec<_> = found.different.iter().take(20).collect();
    let (asked, allowed) = (found.asked, found.allowed);
    assert!(
        first.is_empty(),
        "{} of {asked}: {first:#?}",
        found.different.len()
    );
    // Otherwise nothing was compared.
    assert!(allowed > 0 && allowed < asked, "{allowed} of {asked}");
}

pub fn places() -> [Scope; 3] {
    [
        Scope::Company,
        Scope::Studio(id(HERE)),
        Scope::Studio(id(ELSEWHERE)),
    ]
}

pub fn named(role: Role, at: &Scope) -> RoleAt {
    RoleAt {
        role: HeldRole::Named(role),
        at: at.clone(),
    }
}

/// A role that the company put together. In here also with what it may never hold.
pub fn custom(permissions: &[Permission], at: &Scope) -> RoleAt {
    RoleAt {
        role: HeldRole::Custom {
            id: id(1),
            name: "Weekend desk".to_owned(),
            permissions: permissions.to_vec(),
        },
        at: at.clone(),
    }
}

fn person(number: u8, roles: Vec<RoleAt>, strength: Strength) -> Actor {
    Actor::Person {
        id: id(number),
        roles,
        held_back: Vec::new(),
        strength,
    }
}

fn held_back_person(number: u8, held_back: Vec<RoleAt>, strength: Strength) -> Actor {
    Actor::Person {
        id: id(number),
        roles: Vec::new(),
        held_back,
        strength,
    }
}

fn agent(number: u8, roles: Vec<RoleAt>, scopes: Vec<ApiScope>) -> Actor {
    Actor::Agent {
        person: id(number),
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes,
    }
}

fn held_back_agent(number: u8, held_back: Vec<RoleAt>, scopes: Vec<ApiScope>) -> Actor {
    Actor::Agent {
        person: id(number),
        roles: Vec::new(),
        held_back,
        grant: id(1),
        scopes,
    }
}

/// Everybody with one role or none, with each sign-in.
fn people_with_one_role() -> Vec<Asking> {
    let mut callers = vec![
        (Actor::Visitor, false),
        (Actor::Job(OwnWork::TimedJobs), false),
    ];
    for strength in STRENGTHS {
        callers.push((person(OWNER, vec![], strength), false));
        callers.push((person(CALLER, vec![], strength), false));
        for role in Role::ALL {
            for at in &places() {
                callers.push((person(CALLER, vec![named(role, at)], strength), false));
            }
        }
    }
    for number in [OWNER, CALLER] {
        for strength in [Strength::Usual, Strength::Fresh] {
            callers.extend(held_back_callers(number, strength));
        }
    }
    callers
}

fn held_back_callers(number: u8, strength: Strength) -> Vec<Asking> {
    let mut callers = Vec::new();
    for role in Role::ALL {
        for at in &places() {
            let held_back = vec![named(role, at)];
            callers.push((held_back_person(number, held_back, strength), false));
        }
    }
    callers
}

#[test]
fn the_rules_agree_for_everybody_with_one_role_or_none() {
    all_agree(&people_with_one_role());
}

/// Roles that the company put together, each with one permission, with none, or with all.
fn people_with_a_custom_role() -> Vec<Asking> {
    let mut callers = Vec::new();
    for at in &places() {
        for permission in Permission::ALL {
            let roles = vec![custom(&[permission], at)];
            callers.push((person(CALLER, roles, Strength::Usual), false));
        }
        for strength in STRENGTHS {
            let roles = vec![custom(&Permission::ALL, at)];
            callers.push((person(CALLER, roles, strength), false));
            callers.push((person(CALLER, vec![custom(&[], at)], strength), false));
        }
    }
    callers
}

#[test]
fn the_rules_agree_for_roles_of_the_company_itself() {
    all_agree(&people_with_a_custom_role());
}

#[test]
fn the_rules_agree_for_someone_with_several_roles() {
    let [company, here, elsewhere] = places();
    let mut callers = Vec::new();
    for one in Role::ALL {
        for other in Role::ALL {
            let roles = vec![named(one, &here), named(other, &elsewhere)];
            callers.push((person(CALLER, roles, Strength::Usual), false));
        }
        let own = custom(&[Permission::BookingsEdit, Permission::MoneyView], &here);
        let roles = vec![named(one, &elsewhere), own];
        callers.push((person(OWNER, roles, Strength::Fresh), false));
        let roles = vec![named(one, &company), named(Role::FrontDesk, &here)];
        callers.push((person(CALLER, roles, Strength::Strong), false));
    }
    all_agree(&callers);
}

/// Agents of owners, of the desk, of a client, and of someone whose own thing it is.
fn agents() -> Vec<Asking> {
    let [company, here, elsewhere] = places();
    let people = [
        (CALLER, vec![named(Role::Owner, &company)]),
        (CALLER, vec![named(Role::FrontDesk, &here)]),
        (CALLER, vec![named(Role::Manager, &elsewhere)]),
        (OWNER, vec![]),
    ];
    let mut callers = Vec::new();
    for (number, roles) in people {
        let alone = ApiScope::ALL.map(|scope| vec![scope]);
        for scopes in alone.into_iter().chain([vec![], ApiScope::ALL.to_vec()]) {
            callers.push((agent(number, roles.clone(), scopes), false));
        }
    }
    for role in Role::ALL {
        for at in &places() {
            let held_back = vec![named(role, at)];
            callers.push((held_back_agent(CALLER, held_back.clone(), vec![]), false));
            callers.push((
                held_back_agent(CALLER, held_back, ApiScope::ALL.to_vec()),
                false,
            ));
        }
    }
    callers
}

#[test]
fn the_rules_agree_for_agents() {
    all_agree(&agents());
}

/// Everybody again, on a page of a website, and those who signed in there.
fn on_websites() -> Vec<Asking> {
    let owner = || vec![named(Role::Owner, &Scope::Company)];
    let client = |number| Actor::OnSite {
        person: id(number),
        site: id(1),
        session: id(1),
    };
    vec![
        (Actor::Visitor, true),
        (person(CALLER, owner(), Strength::Strong), true),
        (person(CALLER, vec![], Strength::Usual), true),
        (agent(CALLER, owner(), ApiScope::ALL.to_vec()), true),
        (client(OWNER), true),
        (client(CALLER), true),
        // Without the page it still counts as one from elsewhere.
        (client(OWNER), false),
    ]
}

#[test]
fn the_rules_agree_for_websites() {
    all_agree(&on_websites());
}

/// A rule for actions that all look at what they are about. `about` takes those away.
pub fn asks_what_it_is_about(rule: &str) -> bool {
    let Some((_, group)) = rule.split_once("action in Action::\"") else {
        // It names its actions.
        return rule.contains("@id(");
    };
    let group = group.split('"').next();
    let lines = ACTIONS.lines().filter_map(|line| line.split_once(": "));
    let mut lines = lines.map(|(_, groups)| groups.split(' ').collect::<Vec<_>>());
    lines
        .all(|groups| !groups.iter().any(|one| Some(*one) == group) || groups.contains(&"by.about"))
}

/// The actions of the group that a rule speaks of.
fn in_group<'a>(rule: &str, actions: &'a [Known]) -> Vec<&'a Known> {
    let group = rule
        .split('"')
        .nth(if rule.contains("@answer") { 5 } else { 3 });
    let group = group.unwrap();
    let named = |known: &&Known| {
        let mut groups = groups_of(known.facts.name).split(' ');
        groups.any(|one| one == group)
    };
    actions.iter().filter(named).collect()
}

#[test]
fn each_rule_is_missed_when_it_is_taken_away() {
    let actions = every_action();
    let mut callers = people_with_one_role();
    callers.extend(people_with_a_custom_role());
    callers.extend(agents());
    callers.extend(on_websites());
    let rules: Vec<_> = RULES
        .split("\n\n")
        .filter(|it| it.contains("@id("))
        .collect();
    let studio = Studio::set_up();
    assert_eq!(rules.len(), RULES.matches("@id(").count());
    // Those that ask what an action is about are taken away in `about`.
    for rule in rules.iter().filter(|rule| !asks_what_it_is_about(rule)) {
        let others = rules.iter().filter(|other| *other != rule).copied();
        let others = others.collect::<Vec<_>>().join("\n\n");
        let others = Rules::from_text(&others).unwrap();
        let mut group = in_group(rule, &actions).into_iter();
        let missed = group.any(|known| {
            let known = std::slice::from_ref(known);
            !compare(&studio, &others, known, &callers)
                .different
                .is_empty()
        });
        assert!(missed, "nothing misses {rule}");
    }
}
