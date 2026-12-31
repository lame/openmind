//! What the rules in `crates/policy` need from the list of actions: the groups each action is in,
//! and a rule for each permission and each scope.

use std::collections::BTreeSet;
use std::fmt::Write;

use openmind_app::action::{CalledFrom, Command, Facts, Query, Risk, RuledBy};
use openmind_app::actions::Visit;
use openmind_core::access::{ApiScope, Need, Permission};
use schemars::JsonSchema;
use serde::Serialize;

const ACTIONS: &str = "\
# Made by `npm run gen`. Do not edit.
# Each action, and the groups it is in. The rules speak of groups. It is worked out from its example.
";
const RULES: &str = "// Made by `npm run gen`. Do not edit.\n";

#[derive(Default)]
pub struct Groups {
    actions: String,
    used: BTreeSet<String>,
    /// The actions that the rules could not say rightly.
    wrong: Vec<&'static str>,
}

/// The rules ask whether a permission is held at one of the places of an action, so all its needs
/// must name the same one.
fn has_one_place(need: &Need) -> bool {
    let mut places = Vec::new();
    let mut left = vec![need];
    while let Some(need) = left.pop() {
        match need {
            Need::Can(_, place) => places.push(place),
            Need::AnyOf(needs) => left.extend(needs),
            Need::Fresh(need) | Need::Strong(need) => left.push(need),
            Need::Public | Need::SignedIn | Need::Own(_) | Need::CanSomewhere(_) => {}
        }
    }
    places.windows(2).all(|two| two.first() == two.last())
}

/// The name that also stands in the API, such as `company.edit`.
fn name(of: impl Serialize) -> String {
    let name = serde_json::to_value(of).unwrap_or_default();
    // A name that is no text shows in the file, and its rule cannot be read.
    name.as_str()
        .map_or_else(|| "\"none\"".to_owned(), str::to_owned)
}

/// The groups that open an action, and those that ask for more. Either one of several needs opens
/// it, so none of several may ask for more.
fn groups(need: &Need, into: &mut Vec<String>) {
    let group = match need {
        Need::Public => "open.anyone".to_owned(),
        Need::SignedIn => "open.signed_in".to_owned(),
        Need::Own(_) => "own".to_owned(),
        Need::Can(permission, _) => format!("at.{}", name(permission)),
        Need::CanSomewhere(permission) => format!("any.{}", name(permission)),
        Need::AnyOf(needs) => {
            for need in needs {
                groups(need, into);
            }
            return;
        }
        Need::Fresh(need) => {
            groups(need, into);
            "step.fresh".to_owned()
        }
        Need::Strong(need) => {
            groups(need, into);
            "step.strong".to_owned()
        }
    };
    into.push(group);
}

/// Whether one of several needs asks for a better sign-in than the others. A group cannot say that. An
/// action with rules of its own says it by what it is about.
fn is_uneven(need: &Need) -> bool {
    match need {
        Need::AnyOf(needs) => needs.iter().any(Need::asks_for_a_sign_in),
        Need::Fresh(need) | Need::Strong(need) => is_uneven(need),
        Need::Public | Need::SignedIn | Need::Own(_) | Need::Can(..) | Need::CanSomewhere(_) => {
            false
        }
    }
}

/// The groups that its needs put it in.
fn opened_by(need: &Need, ruled_by: RuledBy) -> Vec<String> {
    let mut found = Vec::new();
    groups(need, &mut found);
    match ruled_by {
        RuledBy::Needs => {}
        RuledBy::There => {
            // What is needed somewhere is needed where the thing is.
            // Only at the start: "at.company.edit" has "any." in it too.
            for group in &mut found {
                if let Some(permission) = group.strip_prefix("any.") {
                    *group = format!("at.{permission}");
                }
            }
        }
        // Its own rules say who may. What they need to have shown stays, if it is the same for all.
        RuledBy::TakesThere
        | RuledBy::TakesAnywhere
        | RuledBy::About
        | RuledBy::Hidden
        | RuledBy::Own
        | RuledBy::Family => found.retain(|group| group.starts_with("step.") && !is_uneven(need)),
    }
    found
}

impl Groups {
    pub fn add(&mut self, facts: &Facts, is_serious: bool, need: &Need, ruled_by: RuledBy) {
        let has_own_rules = !matches!(ruled_by, RuledBy::Needs | RuledBy::There);
        if !has_one_place(need) || is_uneven(need) && !has_own_rules {
            self.wrong.push(facts.name);
        }
        let mut found = opened_by(need, ruled_by);
        let more: &[&str] = match ruled_by {
            RuledBy::Needs => &[],
            RuledBy::There | RuledBy::About => &["by.about"],
            RuledBy::TakesThere => &["by.about", "takes.there"],
            RuledBy::TakesAnywhere => &["by.about", "takes.anywhere"],
            RuledBy::Hidden => &["by.about", "hidden"],
            RuledBy::Own => &["by.about", "of.owner", "hidden"],
            RuledBy::Family => &["by.about", "of.owner", "of.family", "hidden"],
        };
        found.extend(more.iter().map(|group| (*group).to_owned()));
        if facts.from == CalledFrom::OwnPages {
            found.push("pages.ours".to_owned());
        }
        if let Some(scope) = facts.scope {
            found.push(format!("scope.{}", name(scope)));
        }
        if facts.scope.is_none() || need.asks_for_a_sign_in() {
            found.push("people.only".to_owned());
        }
        // Those that take more for one thing than for another also say whether this one is serious.
        let says_it_itself = matches!(ruled_by, RuledBy::TakesThere | RuledBy::TakesAnywhere);
        if is_serious && !says_it_itself {
            found.push("risk.serious".to_owned());
        }
        // Writing to a String cannot fail.
        writeln!(self.actions, "{}: {}", facts.name, found.join(" ")).ok();
        self.used.extend(found);
    }

    pub fn actions(&self) -> Result<String, String> {
        if self.wrong.is_empty() {
            Ok(format!("{ACTIONS}{}", self.actions))
        } else {
            Err(format!("needs at different places: {:?}", self.wrong))
        }
    }

    /// Where someone holds each permission.
    pub fn types() -> String {
        let mut types = format!("{RULES}\ntype Holds = {{\n");
        for permission in Permission::ALL {
            writeln!(types, "  \"{}\": Set<Place>,", name(permission)).ok();
        }
        types.push_str("};\n");
        types
    }

    /// Only for groups that an action is in, so each rule can be tried.
    pub fn rules(&self) -> String {
        let mut rules = RULES.to_owned();
        for permission in Permission::ALL {
            let held = name(permission);
            self.rule(
                &mut rules,
                &format!("at.{held}"),
                &format!("principal.holds[\"{held}\"].containsAny(resource.places)"),
            );
            self.rule(
                &mut rules,
                &format!("any.{held}"),
                &format!("!principal.holds[\"{held}\"].isEmpty()"),
            );
        }
        for scope in ApiScope::ALL {
            let scope = name(scope);
            self.rule(
                &mut rules,
                &format!("scope.{scope}"),
                &format!("principal.scopes.contains(\"{scope}\")"),
            );
        }
        rules
    }

    fn rule(&self, rules: &mut String, group: &str, when: &str) {
        if !self.used.contains(group) {
            return;
        }
        let who = if group.starts_with("scope.") {
            "Agent"
        } else {
            "Person"
        };
        write!(
            rules,
            "\n@id(\"{group}\")\npermit (principal is {who}, action in Action::\"{group}\", resource)\nwhen {{ {when} }};\n"
        )
        .ok();
    }
}

impl Visit for Groups {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.add(&Q::FACTS, false, &Q::example().needs(), Q::RULED_BY);
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        let example = C::example();
        self.add(
            &C::FACTS,
            example.risk() >= Risk::ReachesPeople,
            &example.needs(),
            C::RULED_BY,
        );
    }
}
