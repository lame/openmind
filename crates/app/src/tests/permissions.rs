//! Every action, tried by every kind of caller: each role in each place, each strength of a
//! sign-in, and an agent with each scope. What comes out stands in `who_may.txt`, so nobody opens
//! an action to someone by accident.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::office::Office;
use super::*;

/// Not the person in any example.
const CALLER: u8 = 7;
/// The studio in the examples, and another one.
const HERE: u8 = 1;
const ELSEWHERE: u8 = 11;

const SCOPES: [ApiScope; 16] = [
    ApiScope::ReadPublic,
    ApiScope::ReadStudio,
    ApiScope::ReadPeople,
    ApiScope::ReadSensitive,
    ApiScope::ReadMoney,
    ApiScope::Draft,
    ApiScope::EditSite,
    ApiScope::EditOffer,
    ApiScope::EditSchedule,
    ApiScope::EditPeople,
    ApiScope::BookForPeople,
    ApiScope::Publish,
    ApiScope::SendMessages,
    ApiScope::MoveMoney,
    ApiScope::MySchedule,
    ApiScope::BookForMe,
];

fn one(role: Role, at: Scope) -> Vec<RoleAt> {
    let role = HeldRole::Named(role);
    vec![RoleAt { role, at }]
}

fn person(roles: Vec<RoleAt>, strength: Strength) -> Actor {
    Actor::Person {
        id: id(CALLER),
        roles,
        strength,
    }
}

fn agent(roles: Vec<RoleAt>, scopes: Vec<ApiScope>) -> Actor {
    Actor::Agent {
        person: id(CALLER),
        roles,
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
    fn refusal(&mut self, actor: &Actor) -> Option<ProblemCode> {
        self.tries = self.tries.saturating_add(1);
        let key = format!("press-number-{:05}", self.tries);
        let input = (self.action.example)();
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        let studio = &self.office.studio;
        let refusal = code((self.action.run)(&studio.store, &studio.ask(actor), sent))?;
        self.looks_first |= refusal == ProblemCode::NotFound;
        // Any other answer comes from behind the door.
        let at_the_door = matches!(
            refusal,
            ProblemCode::NeedsSignIn
                | ProblemCode::NotAllowed
                | ProblemCode::NeedsPerson
                | ProblemCode::NeedsFreshSignIn
                | ProblemCode::NeedsStrongSignIn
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
        for scope in SCOPES {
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
        let with_all = self.refusal(&agent(owns_all(), SCOPES.to_vec()));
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
            let as_agent = self.refusal(&agent(roles, SCOPES.to_vec()));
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
