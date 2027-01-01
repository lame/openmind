use std::collections::BTreeSet;
use std::fmt::Write;

use cedar_policy::{Entities, PolicySet, Request, Schema, ValidationMode, Validator};
use openmind_core::access::{Actor, ApiScope, HeldRole, Permission, Role, RoleAt, Scope, Strength};
use openmind_core::id::Id;
use openmind_core::note::Audience;
use openmind_ports::decide::{About, Broken, Decider, Question, Verdict, Writing};

use crate::facts::{Caller, Now, context, thing};
use crate::names::Names;
use crate::{ACTIONS, RULES, Rules};

const TYPES: &str = concat!(
    include_str!("../rules/types.cedarschema"),
    include_str!("../rules/generated/holds.cedarschema")
);

/// The types, and every action with its groups, as the engine wants to read them.
fn schema() -> Schema {
    let mut text = TYPES.to_owned();
    let mut groups = Vec::new();
    for line in ACTIONS.lines().filter(|line| !line.starts_with('#')) {
        let (name, of) = line.split_once(": ").unwrap();
        let of: Vec<_> = of.split(' ').collect();
        writeln!(
            text,
            "action \"{name}\" in {of:?} appliesTo {{
                principal: [Person, Agent, Visitor, Job], resource: [Thing], context: Now }};"
        )
        .unwrap();
        groups.extend(of);
    }
    groups.sort_unstable();
    groups.dedup();
    for group in groups {
        writeln!(text, "action \"{group}\";").unwrap();
    }
    Schema::from_cedarschema_str(&text).unwrap().0
}

fn about() -> About {
    About {
        places: vec![Scope::Company, Scope::Studio(Id::example(1))],
        owner: Some(Id::example(1)),
        guardians: vec![Id::example(2)],
        calendar: Some(Id::example(5)),
        writing: Some(Writing {
            author: Some(Id::example(6)),
            audience: Audience::Managers,
            is_sensitive: true,
        }),
        payers: vec![Id::example(4)],
        gains: vec![Id::example(8)],
        leads: vec![Id::example(3)],
        takes: Some(vec![Permission::PeopleEdit]),
        takes_company: vec![Permission::RolesEdit],
        scopes: vec![ApiScope::ReadMoney],
        role: owner_role().pop(),
        needs_strong: true,
        proposed_by: Some(Id::example(7)),
        needs_person: true,
        is_serious: true,
    }
}

fn owner_role() -> Vec<RoleAt> {
    vec![RoleAt {
        role: HeldRole::Named(Role::Owner),
        at: Scope::Company,
    }]
}

fn owner(strength: Strength) -> Actor {
    Actor::Person {
        id: Id::example(7),
        roles: owner_role(),
        held_back: Vec::new(),
        strength,
    }
}

fn agent() -> Actor {
    Actor::Agent {
        person: Id::example(7),
        roles: owner_role(),
        held_back: Vec::new(),
        grant: Id::example(1),
        scopes: ApiScope::ALL.to_vec(),
    }
}

fn asked(rules: &Rules, actor: &Actor, action: &str) -> Result<Verdict, Broken> {
    rules.decide(&Question {
        actor,
        action,
        about: &about(),
        from_elsewhere: false,
    })
}

fn ask(rules: &Rules, actor: &Actor, action: &str) -> Verdict {
    asked(rules, actor, action).unwrap()
}

#[test]
fn every_rule_fits_the_types() {
    let rules: PolicySet = RULES.parse().unwrap();
    let found = Validator::new(schema()).validate(&rules, ValidationMode::Strict);
    let wrong: Vec<_> = found.validation_errors().map(ToString::to_string).collect();
    let odd: Vec<_> = found
        .validation_warnings()
        .map(ToString::to_string)
        .collect();
    assert_eq!((wrong, odd), (vec![], vec![]));
}

/// The server hands its facts over unchecked, so this shows that they fit.
#[test]
fn what_the_rules_get_to_know_fits_the_types() {
    let (schema, names) = (schema(), Names::read().unwrap());
    let now = Now {
        strength: Strength::Usual,
        is_agreed: false,
        from_elsewhere: false,
    };
    let owner = Caller::person(&Id::example(7), &owner_role(), false, &about(), &names).unwrap();
    let callers = [
        Caller::person(&Id::example(7), &owner_role(), false, &about(), &names).unwrap(),
        Caller::person(&Id::example(7), &[], true, &About::default(), &names).unwrap(),
        Caller::agent("a", owner, &ApiScope::ALL, &names).unwrap(),
        Caller::without_facts(&names.visitor),
        Caller::without_facts(&names.job),
    ];
    for caller in callers {
        for about in [about(), About::default()] {
            let action = names.action("refund_order");
            let id = caller.id.clone();
            let context = context(now).unwrap();
            Request::new(id, action, names.thing.clone(), context, Some(&schema)).unwrap();
            let mut facts = vec![caller.facts.clone(), thing(&about, &names).unwrap()];
            facts.extend(caller.person.clone());
            Entities::from_entities(facts, Some(&schema)).unwrap();
        }
    }
}

#[test]
fn a_rule_that_fails_is_a_no_for_everybody() {
    let sum = "context.strength + 9223372036854775807 > 0";
    let stops = format!("\n@id(\"sum\") forbid (principal, action, resource) when {{ {sum} }};");
    let broken = Rules::from_text(&format!("{RULES}{stops}")).unwrap();
    let whole = Rules::read().unwrap();
    // Nothing is added for a visitor, so the rule holds and stops them.
    let action = "get_instance";
    assert_eq!(ask(&whole, &Actor::Visitor, action), Verdict::Yes);
    assert_eq!(ask(&broken, &Actor::Visitor, action), Verdict::SignIn);
    // For a strong sign-in the sum is too large. The engine alone would leave the rule out.
    let strong = owner(Strength::Strong);
    assert_eq!(ask(&whole, &strong, action), Verdict::Yes);
    asked(&broken, &strong, action).unwrap_err();
}

#[test]
fn an_action_without_groups_is_a_no() {
    let rules = Rules::read().unwrap();
    let strong = owner(Strength::Strong);
    asked(&rules, &strong, "do_anything").unwrap_err();
    // Nor is a group an action.
    asked(&rules, &strong, "open.anyone").unwrap_err();
}

#[test]
fn rules_that_cannot_be_read_are_an_error() {
    let error = Rules::from_text("permit (everyone);").unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("the rules of who may do what are broken: ")
    );
}

#[test]
fn nobody_is_asked_for_a_better_sign_in_and_then_refused() {
    let rules = Rules::read().unwrap();
    let client = Actor::Person {
        id: Id::example(7),
        roles: vec![],
        held_back: Vec::new(),
        strength: Strength::Usual,
    };
    let action = "refund_order";
    assert_eq!(ask(&rules, &Actor::Visitor, action), Verdict::SignIn);
    assert_eq!(ask(&rules, &client, action), Verdict::NotAllowed);
    let usual = owner(Strength::Usual);
    assert_eq!(ask(&rules, &usual, action), Verdict::StrongSignIn);
    assert_eq!(ask(&rules, &owner(Strength::Strong), action), Verdict::Yes);
    assert_eq!(ask(&rules, &agent(), action), Verdict::PersonOnly);
}

/// The answer is asked for only by its rule, so a word that no rule says would go unheard.
#[test]
fn every_word_of_a_rule_is_understood() {
    let words = RULES.split("@answer(\"").skip(1);
    let words: BTreeSet<_> = words.filter_map(|rest| rest.split('"').next()).collect();
    let known = [
        "on_our_pages",
        "fresh_sign_in",
        "strong_sign_in",
        "person_only",
        "person_agrees",
        "not_found",
        "second_factor",
    ];
    assert_eq!(words, BTreeSet::from(known));
}

#[test]
fn who_signed_in_on_a_website_never_counts_as_on_our_pages() {
    let client = Actor::OnSite {
        person: Id::example(1),
        site: Id::example(1),
        session: Id::example(1),
    };
    let rules = Rules::read().unwrap();
    assert_eq!(ask(&rules, &client, "get_me"), Verdict::OnOurPages);
}
