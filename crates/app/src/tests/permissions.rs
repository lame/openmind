//! Every action, tried by every kind of caller: each role in each place, each strength of a
//! sign-in, and an agent with each scope. What comes out stands in `who_may.txt`, so nobody opens
//! an action to someone by accident.

use std::collections::BTreeMap;
use std::fmt::Write;

use openmind_core::access::Need;

use super::office::Office;
use super::*;
use crate::actions::Visit;

/// Not the person in any example.
const CALLER: u8 = 7;
/// The studio in the examples, and another one.
const HERE: u8 = 1;
const ELSEWHERE: u8 = 11;

fn one(role: Role, at: Scope) -> Vec<RoleAt> {
    let role = HeldRole::Named(role);
    vec![RoleAt { role, at }]
}

fn person(roles: Vec<RoleAt>, strength: Strength) -> Actor {
    Actor::Person {
        id: id(CALLER),
        roles,
        held_back: Vec::new(),
        strength,
    }
}

fn agent(roles: Vec<RoleAt>, scopes: Vec<ApiScope>) -> Actor {
    Actor::Agent {
        person: id(CALLER),
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes,
    }
}

/// One action in a studio of its own. Each try has its own key, so none hears an earlier answer.
struct Door {
    office: Office,
    action: Action,
    tries: u32,
    /// Someone was answered only that the thing in the example is not there.
    looks_first: bool,
}

impl Door {
    fn answer(&mut self, actor: &Actor) -> Outcome {
        self.tries = self.tries.saturating_add(1);
        let key = format!("press-number-{:05}", self.tries);
        let input = (self.action.example)();
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        let studio = &self.office.studio;
        (self.action.run)(&studio.store, &studio.ask(actor), sent)
    }

    fn refusal(&mut self, actor: &Actor) -> Option<ProblemCode> {
        let refusal = code(self.answer(actor))?;
        self.looks_first |= refusal == ProblemCode::NotFound;
        // Any other answer comes from behind the door.
        let at_the_door = matches!(
            refusal,
            ProblemCode::NeedsSignIn
                | ProblemCode::NotAllowed
                | ProblemCode::NeedsPerson
                | ProblemCode::NeedsFreshSignIn
                | ProblemCode::NeedsStrongSignIn
                | ProblemCode::NeedsSecondFactor
        );
        at_the_door.then_some(refusal)
    }

    fn roles(&mut self, at: &Scope) -> String {
        let may = Role::ALL.into_iter().filter(|role| {
            let caller = person(one(*role, at.clone()), Strength::Strong);
            self.refusal(&caller).is_none()
        });
        words(may)
    }

    fn people(&mut self) -> String {
        if self.refusal(&Actor::Visitor).is_none() {
            return "anyone".to_owned();
        }
        if self.refusal(&person(vec![], Strength::Strong)).is_none() {
            return "anyone signed in".to_owned();
        }
        let company = self.roles(&Scope::Company);
        let here = self.roles(&Scope::Studio(id(HERE)));
        let elsewhere = self.roles(&Scope::Studio(id(ELSEWHERE)));
        format!("{company}; of the studio: {here}; of another: {elsewhere}")
    }

    fn sign_in(&mut self) -> &'static str {
        match self.refusal(&person(owns_all(), Strength::Usual)) {
            Some(ProblemCode::NeedsFreshSignIn) => "again",
            Some(ProblemCode::NeedsStrongSignIn) => "again, with all factors",
            _ => "usual",
        }
    }

    fn agents(&mut self) -> String {
        assert!(
            self.refusal(&agent(owns_all(), vec![])).is_some(),
            "{} asks an agent for no scope",
            self.action.facts.name
        );
        let mut found = Vec::new();
        for scope in ApiScope::ALL {
            match self.refusal(&agent(owns_all(), vec![scope])) {
                None => found.push(format!("with {scope:?}")),
                Some(ProblemCode::NeedsPerson) if self.action.facts.scope == Some(scope) => {
                    found.push(format!("proposes with {scope:?}"));
                }
                Some(_) => {}
            }
        }
        if !found.is_empty() {
            return found.join(", ");
        }
        let with_all = self.refusal(&agent(owns_all(), ApiScope::ALL.to_vec()));
        let words = if with_all.is_none() {
            "with more than one scope"
        } else {
            "never"
        };
        words.to_owned()
    }

    /// An agent of someone who may not is refused with every scope there is.
    fn agent_goes_no_further_than_its_person(&mut self) {
        for roles in [vec![], one(Role::Bookkeeper, Scope::Company)] {
            let as_person = self.refusal(&person(roles.clone(), Strength::Strong));
            let as_agent = self.refusal(&agent(roles, ApiScope::ALL.to_vec()));
            let name = self.action.facts.name;
            assert!(as_person.is_none() || as_agent.is_some(), "{name}");
        }
    }
}

fn words(roles: impl Iterator<Item = Role>) -> String {
    let words: Vec<_> = roles.map(|role| format!("{role:?}")).collect();
    if words.is_empty() {
        "nobody".to_owned()
    } else {
        words.join(" ")
    }
}

struct Needs(BTreeMap<&'static str, Need>);

impl Visit for Needs {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.0.insert(Q::FACTS.name, Q::example().needs());
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        self.0.insert(C::FACTS.name, C::example().needs());
    }
}

fn needs_of_each() -> BTreeMap<&'static str, Need> {
    let mut needs = Needs(BTreeMap::new());
    actions::visit(&mut needs);
    needs.0
}

/// What is open to every client says nothing more to someone whose role is held back.
fn check_reads_as_a_client(door: &mut Door, context: &str, (client, held): (&Actor, &Actor)) {
    // A command changes what the next one finds, `get_me` says that the role is held back, and
    // `list_grants` names the scopes a program may ask for, which follow who works here.
    if door.action.step.is_some() || matches!(door.action.facts.name, "get_me" | "list_grants") {
        return;
    }
    let told = |outcome: Outcome| match outcome {
        Ok(answer) => Ok(answer.body),
        Err(failed) => Err(failed.problem.code),
    };
    let as_client = told(door.answer(client));
    let as_held = told(door.answer(held));
    assert!(
        as_held == as_client || as_held == Err(ProblemCode::NeedsSecondFactor),
        "{context}: {as_held:?}, client {as_client:?}"
    );
}

fn check_held_back(
    door: &mut Door,
    context: &str,
    need: &Need,
    (role, at): (Role, &Scope),
    strength: Strength,
) -> bool {
    let client = person(vec![], strength);
    let held = Actor::Person {
        id: id(CALLER),
        roles: vec![],
        held_back: one(role, at.clone()),
        strength,
    };
    let counting = person(one(role, at.clone()), Strength::Strong);
    let gets_past = counting.meets(need).is_ok();
    let Some(client_refusal) = door.refusal(&client) else {
        check_reads_as_a_client(door, context, (&client, &held));
        return false;
    };
    let Some(held_refusal) = door.refusal(&held) else {
        panic!("{context}: the held-back caller got past the door");
    };
    if gets_past {
        assert!(
            held_refusal == ProblemCode::NeedsSecondFactor || held_refusal == client_refusal,
            "{context}: {held_refusal:?}, client {client_refusal:?}"
        );
    } else {
        assert_eq!(
            held_refusal, client_refusal,
            "{context}: the role would not get past the door"
        );
    }
    held_refusal == ProblemCode::NeedsSecondFactor
}

fn check_held_back_agent(door: &mut Door, context: &str, (role, at): (Role, &Scope)) -> bool {
    let client = agent(vec![], ApiScope::ALL.to_vec());
    let held = Actor::Agent {
        person: id(CALLER),
        roles: vec![],
        held_back: one(role, at.clone()),
        grant: id(1),
        scopes: ApiScope::ALL.to_vec(),
    };
    let Some(client_refusal) = door.refusal(&client) else {
        check_reads_as_a_client(door, context, (&client, &held));
        return false;
    };
    let Some(held_refusal) = door.refusal(&held) else {
        panic!("{context}: the held-back agent got past the door");
    };
    assert!(
        held_refusal == client_refusal || held_refusal == ProblemCode::NeedsSecondFactor,
        "{context}: {held_refusal:?}, client {client_refusal:?}"
    );
    held_refusal == ProblemCode::NeedsSecondFactor
}

#[test]
fn with_one_factor_every_role_is_only_a_client() {
    let places = [
        Scope::Company,
        Scope::Studio(id(HERE)),
        Scope::Studio(id(ELSEWHERE)),
    ];
    let needs = needs_of_each();
    let mut second_factors = 0usize;
    for action in actions::all() {
        let name = action.facts.name;
        let Some(need) = needs.get(name) else {
            panic!("no need for {name}");
        };
        let mut door = Door {
            office: Office::open(),
            action,
            tries: 0,
            looks_first: false,
        };
        let roles = Role::ALL.into_iter();
        let cases = roles.flat_map(|role| places.iter().map(move |at| (role, at)));
        for (role, at) in cases {
            for strength in [Strength::Usual, Strength::Fresh] {
                let context = format!("{name} for {role:?} at {at:?} ({strength:?})");
                let needed = check_held_back(&mut door, &context, need, (role, at), strength);
                second_factors = second_factors.saturating_add(usize::from(needed));
            }
        }
        let roles = Role::ALL.into_iter();
        let cases = roles.flat_map(|role| places.iter().map(move |at| (role, at)));
        for (role, at) in cases {
            let context = format!("{name} for an agent with {role:?} at {at:?}");
            let needed = check_held_back_agent(&mut door, &context, (role, at));
            second_factors = second_factors.saturating_add(usize::from(needed));
        }
    }
    assert!(second_factors > 0, "no answer ever needed a second factor");
}

/// Whoever learned a PIN can do all of these in the name of someone else, until they lock or leave. A
/// new one belongs here only if it is the work of the desk.
#[test]
fn a_pin_at_the_desk_opens_only_what_is_written_down() {
    let desk = Actor::Person {
        id: id(CALLER),
        roles: one(Role::FrontDesk, Scope::Studio(id(HERE))),
        held_back: one(Role::FrontDesk, Scope::Studio(id(HERE))),
        strength: Strength::Usual,
    };
    let visitor = Actor::Visitor;
    let mut found = String::new();
    for action in actions::all() {
        let name = action.facts.name;
        let mut door = Door {
            office: Office::open(),
            action,
            tries: 0,
            looks_first: false,
        };
        if door.refusal(&visitor).is_some() && door.refusal(&desk).is_none() {
            writeln!(found, "{name}").unwrap();
        }
    }
    let known = include_str!("at_desk.txt");
    assert!(found == known, "at_desk.txt should be:\n{found}");
}

#[test]
fn every_action_opens_to_those_it_is_for_and_to_nobody_else() {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for action in actions::all() {
        let name = action.facts.name;
        let mut door = Door {
            office: Office::open(),
            action,
            tries: 0,
            looks_first: false,
        };
        door.agent_goes_no_further_than_its_person();
        let (people, sign_in, agents) = (door.people(), door.sign_in(), door.agents());
        let group = format!("people: {people}\nsign-in: {sign_in}\nagents: {agents}");
        let name = if door.looks_first {
            format!("{name} *")
        } else {
            name.to_owned()
        };
        groups.entry(group).or_default().push(name);
    }
    let mut found = "* It is not there in this test. Some of these look at whose it is only then, so the list may\n  show more here than they allow. Tests of their own cover that.\n\n"
        .to_owned();
    for (group, names) in groups {
        writeln!(found, "{group}\n  {}\n", names.join("\n  ")).unwrap();
    }
    let known = include_str!("who_may.txt");
    assert!(found == known, "who_may.txt should be:\n{found}");
}
