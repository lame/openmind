//! The flags that a website's own server can decide by itself, without a question to us for each
//! visitor. What only we know stays here: who signed in, and who stands on a list.

use std::collections::{BTreeMap, BTreeSet};

use super::{By, Clause, PERSON, Segment, Serve, Setting, Test};

/// Everything the flags of one environment are decided by.
#[derive(Clone, Copy, Debug)]
pub struct Whole<'a> {
    pub flags: &'a BTreeMap<String, Setting>,
    pub segments: &'a BTreeMap<String, Segment>,
    /// The segments that name someone in a list.
    pub named: &'a BTreeSet<String>,
}

/// What a server gets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Travels {
    /// Without what is only for staff.
    pub flags: BTreeMap<String, Setting>,
    pub segments: BTreeMap<String, Segment>,
    /// For these it asks us, visitor by visitor.
    pub asks: BTreeSet<String>,
}

impl Whole<'_> {
    pub fn travels(self) -> Travels {
        let mut looking = Looking {
            whole: self,
            flags: BTreeMap::new(),
            segments: BTreeMap::new(),
        };
        let mut travels = Travels::default();
        for (key, setting) in self.flags {
            if looking.flag(key) {
                travels.flags.insert(key.clone(), bare(setting));
            } else {
                travels.asks.insert(key.clone());
            }
        }
        let used = travels.flags.values().flat_map(Setting::asks);
        let mut next: Vec<_> = used.collect();
        while let Some(key) = next.pop() {
            let there = self.segments.get(&key);
            if let Some(segment) = there.filter(|_| !travels.segments.contains_key(&key)) {
                next.extend(segment.asks());
                travels.segments.insert(key, segment.clone());
            }
        }
        travels
    }
}

/// The names of rules are for staff.
fn bare(setting: &Setting) -> Setting {
    let mut setting = setting.clone();
    for rule in &mut setting.rules {
        rule.name.clear();
    }
    setting
}

struct Looking<'a> {
    whole: Whole<'a>,
    flags: BTreeMap<&'a str, bool>,
    segments: BTreeMap<&'a str, bool>,
}

impl<'a> Looking<'a> {
    fn flag(&mut self, key: &'a str) -> bool {
        if let Some(found) = self.flags.get(key) {
            return *found;
        }
        // One that comes back to itself does not travel.
        self.flags.insert(key, false);
        let setting = self.whole.flags.get(key);
        let travels = setting.is_some_and(|setting| self.setting(setting));
        self.flags.insert(key, travels);
        travels
    }

    fn setting(&mut self, setting: &'a Setting) -> bool {
        let mut serves = setting.rules.iter().map(|rule| &rule.serve);
        let otherwise = drawn_by(&setting.otherwise);
        otherwise.is_none_or(is_known)
            && serves.all(|serve| drawn_by(serve).is_none_or(is_known))
            && setting.chosen.iter().all(|chosen| chosen.kind != PERSON)
            && setting.needs.iter().all(|need| self.flag(&need.flag))
            && setting.rules.iter().all(|rule| self.clauses(&rule.all))
    }

    fn segment(&mut self, key: &'a str) -> bool {
        if let Some(found) = self.segments.get(key) {
            return *found;
        }
        self.segments.insert(key, false);
        let is_named = self.whole.named.contains(key);
        let segment = self.whole.segments.get(key).filter(|_| !is_named);
        let travels = segment.is_some_and(|segment| {
            let mut rules = segment.rules.iter();
            rules.all(|rule| is_known(&rule.by) && self.clauses(&rule.all))
        });
        self.segments.insert(key, travels);
        travels
    }

    fn clauses(&mut self, clauses: &'a [Clause]) -> bool {
        clauses.iter().all(|clause| match clause.is {
            Test::InSegment => {
                let mut keys = clause.values.iter().filter_map(|value| value.as_str());
                keys.all(|key| self.segment(key))
            }
            // Other languages read patterns and times a little differently.
            Test::Matches | Test::Before | Test::After => false,
            Test::OneOf
            | Test::StartsWith
            | Test::EndsWith
            | Test::Contains
            | Test::Less
            | Test::AtMost
            | Test::Greater
            | Test::AtLeast
            | Test::VersionIs
            | Test::VersionBelow
            | Test::VersionAbove => clause.kind != PERSON,
        })
    }
}

fn is_known(by: &By) -> bool {
    by.kind != PERSON
}

fn drawn_by(serve: &Serve) -> Option<&By> {
    match serve {
        Serve::One { .. } => None,
        Serve::Split { by, .. } => Some(by),
        Serve::Gradual(gradual) => Some(&gradual.by),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn flag(facts: &Value) -> Value {
        let mut flag = json!({
            "is_on": true, "off": "old", "otherwise": { "type": "one", "variation": "old" },
        });
        let facts = facts.as_object().unwrap().clone();
        flag.as_object_mut().unwrap().extend(facts);
        flag
    }

    fn rule(clause: &Value) -> Value {
        flag(&json!({ "rules": [{
            "id": "r", "name": "Only for staff", "all": [clause],
            "serve": { "type": "one", "variation": "new" },
        }] }))
    }

    #[test]
    fn only_what_a_server_can_know_travels() {
        let in_segment = |key: &str| rule(&json!({ "is": "in_segment", "values": [key] }));
        let split = |kind: &str| {
            flag(
                &json!({ "otherwise": { "type": "split", "by": { "kind": kind }, "shares": [
                { "variation": "old", "share_bps": 5000 }, { "variation": "new", "share_bps": 5000 },
            ] } }),
            )
        };
        let needs = |key: &str| flag(&json!({ "needs": [{ "flag": key, "variation": "old" }] }));
        let named = |kind: &str| {
            flag(&json!({ "chosen": [{ "kind": kind, "key": "a", "variation": "new" }] }))
        };
        let flags = json!({
            "country": rule(&json!({ "attribute": "country", "is": "one_of", "values": ["US"] })),
            "drawn": split("visitor"),
            "studio": split("studio"),
            "in-spain": in_segment("in-spain"),
            "named": named("visitor"),
            "needs-country": needs("country"),
            "ask-level": rule(&json!({ "kind": PERSON, "attribute": "level", "is": "one_of", "values": ["gold"] })),
            "ask-pattern": rule(&json!({ "attribute": "country", "is": "matches", "values": ["U"] })),
            "ask-person": split(PERSON),
            "ask-named": named(PERSON),
            "ask-list": in_segment("list"),
            "ask-inner": in_segment("inner"),
            "ask-gone": in_segment("gone"),
            "ask-needs": needs("ask-level"),
            "ask-loop": needs("ask-loop"),
        });
        let spain = json!({ "attribute": "country", "is": "one_of", "values": ["ES"] });
        let inner = json!({ "is": "in_segment", "values": ["list"] });
        let segments = json!({
            "in-spain": { "rules": [{ "all": [spain], "share_bps": 5000 }] },
            "inner": { "rules": [{ "all": [inner] }] },
            "list": {},
            "not-used": {},
        });
        let flags = serde_json::from_value(flags).unwrap();
        let segments = serde_json::from_value(segments).unwrap();
        let whole = Whole {
            flags: &flags,
            segments: &segments,
            named: &["list".to_owned()].into(),
        };
        let travels = whole.travels();
        assert!(travels.asks.iter().all(|key| key.starts_with("ask-")));
        assert!(travels.flags.keys().all(|key| !key.starts_with("ask-")));
        let segments: Vec<_> = travels.segments.keys().collect();
        assert_eq!(segments, ["in-spain"]);
        assert_eq!(travels.flags["country"].rules[0].name, "");
    }
}
