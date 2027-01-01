//! Feature flags: which variation of something each visitor gets, and why.
//!
//! The same flag, visitor and moment always give the same answer. Nothing here fails: whatever does
//! not fit is skipped, and in the end a flag falls back to what it serves when it is off.

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::looks::As;
use crate::slug::Slug;
use crate::split::Bps;

mod check;
mod clause;
mod decide;
mod rollout;
mod semver;
mod step;
mod travel;
mod who;

pub use check::{Others, check_segment, check_setting, check_variations};
pub use decide::{Deciding, Decision, Known, Why};
pub use rollout::Gradual;
pub use step::{FlagStep, NoSuchRule, apply};
pub use travel::{Travels, Whole};
pub use who::{PERSON, Traits, VISITOR, Who};

/// What the values of a flag are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// True or false.
    Switch,
    Text,
    Number,
    /// Any JSON.
    Data,
}

/// What a flag is there for. It changes nothing about who gets what, only when we advise to take it
/// out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// Shows something new to more and more people, and goes when all have it.
    Release,
    /// Stays, to turn something off in a hurry.
    KillSwitch,
    /// Goes when the test is over.
    Experiment,
    /// Stays: who may have something, such as members.
    Access,
    Other,
}

impl Purpose {
    /// Whether the flag is meant to go away once everybody gets the same.
    pub fn is_for_a_while(self) -> bool {
        matches!(self, Self::Release | Self::Experiment)
    }
}

/// Where a flag is set. What is tried out in one never shows in the other.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    /// What visitors see.
    Live,
    /// For trying a flag out before it is live.
    Test,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Variation {
    /// Its name in rules, such as `new-heading`. Small letters, digits and dashes.
    #[schemars(with = "As<Slug>")]
    pub key: String,
    /// For staff.
    #[serde(default)]
    #[schemars(length(max = 80))]
    pub name: String,
    pub value: Value,
}

/// How a flag decides in one environment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub is_on: bool,
    /// What everyone gets while it is off, and when another flag that it needs says no.
    pub off: String,
    /// Other flags that must be on and give this variation first.
    #[serde(default)]
    pub needs: Vec<Needed>,
    /// Named visitors, before any rule.
    #[serde(default)]
    pub chosen: Vec<Chosen>,
    /// The first one that fits decides.
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// For everyone whom no rule fits.
    pub otherwise: Serve,
    /// Goes up to draw everyone anew.
    #[serde(default)]
    pub draw: u32,
}

impl Setting {
    /// Off, or the same for everyone whom nobody named. For a switch the variations are `on` and
    /// `off`; of other values the first is what is there today.
    pub fn first(variations: &[Variation]) -> Option<Self> {
        let first = variations.first()?.key.clone();
        let switch = |wanted: bool| {
            let mut of_switch = variations.iter();
            let found = of_switch.find(|one| one.value == Value::Bool(wanted));
            found.map(|one| one.key.clone())
        };
        Some(Self {
            is_on: false,
            off: switch(false).unwrap_or_else(|| first.clone()),
            needs: Vec::new(),
            chosen: Vec::new(),
            rules: Vec::new(),
            otherwise: Serve::One {
                variation: switch(true).unwrap_or(first),
            },
            draw: 0,
        })
    }

    /// The variation that everyone gets, whoever they are. Then the flag decides nothing any more.
    pub fn same_for_all(&self, now: Timestamp) -> Option<&str> {
        if !self.is_on {
            return Some(&self.off);
        }
        if !(self.needs.is_empty() && self.chosen.is_empty() && self.rules.is_empty()) {
            return None;
        }
        match &self.otherwise {
            Serve::One { variation } => Some(variation),
            Serve::Gradual(gradual) if gradual.is_over(now) => Some(&gradual.to),
            Serve::Split { .. } | Serve::Gradual(_) => None,
        }
    }

    /// Every variation that someone could get.
    pub fn names(&self) -> Vec<&str> {
        let mut names = vec![self.off.as_str()];
        names.extend(self.chosen.iter().map(|chosen| chosen.variation.as_str()));
        let serves = self.rules.iter().map(|rule| &rule.serve);
        for serve in serves.chain([&self.otherwise]) {
            match serve {
                Serve::One { variation } => names.push(variation),
                Serve::Split { shares, .. } => {
                    names.extend(shares.iter().map(|share| share.variation.as_str()));
                }
                Serve::Gradual(gradual) => names.extend([&*gradual.from, &*gradual.to]),
            }
        }
        names
    }

    /// The segments that its rules ask for.
    pub fn asks(&self) -> Vec<String> {
        check::asked(self.rules.iter().flat_map(|rule| &rule.all))
    }
}

impl Segment {
    /// The segments that its rules ask for.
    pub fn asks(&self) -> Vec<String> {
        check::asked(self.rules.iter().flat_map(|rule| &rule.all))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Needed {
    pub flag: String,
    pub variation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chosen {
    /// The kind of thing the keys name, such as `visitor` or `person`.
    pub kind: String,
    pub key: String,
    pub variation: String,
    /// From then on they are treated like everyone else.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub until: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Made up by whoever adds it, and different from the others of this flag.
    pub id: String,
    /// For staff.
    #[serde(default)]
    #[schemars(length(max = 80))]
    pub name: String,
    /// All of them must be true.
    pub all: Vec<Clause>,
    pub serve: Serve,
}

/// One question about the visitor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    #[serde(default = "who::visitor")]
    pub kind: String,
    /// Such as `country`, or `/address/city` for something inside. `key`, `name` and `anonymous`
    /// are always there. Not used by `in_segment`.
    #[serde(default)]
    pub attribute: String,
    pub is: Test,
    /// One of them is enough. Up to 500, or 5 patterns.
    pub values: Vec<Value>,
    /// Turns the answer around. Someone without the attribute never fits, either way.
    #[serde(default)]
    pub not: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    OneOf,
    StartsWith,
    EndsWith,
    Contains,
    /// A regular expression.
    Matches,
    Less,
    AtMost,
    Greater,
    AtLeast,
    /// Times are written like `2027-01-05T14:30:00Z`, or as milliseconds since 1970.
    Before,
    After,
    /// Version numbers, such as `2.1.0`.
    VersionIs,
    VersionBelow,
    VersionAbove,
    /// The values are the keys of segments.
    InSegment,
}

/// What those get whom a rule fits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Serve {
    One {
        variation: String,
    },
    /// Each variation gets its share of them. Whoever got one keeps it while the shares stay.
    Split {
        #[serde(default)]
        by: By,
        /// Together exactly 10,000.
        shares: Vec<Share>,
    },
    /// From one variation to another, step by step.
    Gradual(Gradual),
}

/// What stays together in a draw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct By {
    pub kind: String,
    /// Everyone with the same value gets the same. Without it each key is drawn by itself.
    #[serde(default)]
    pub attribute: Option<String>,
}

impl By {
    /// How it is written in one word, such as `visitor.country`.
    pub fn name(&self) -> String {
        let attribute = self.attribute.as_deref().unwrap_or("key");
        format!("{}.{attribute}", self.kind)
    }
}

impl Default for By {
    fn default() -> Self {
        Self {
            kind: VISITOR.to_owned(),
            attribute: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Share {
    pub variation: String,
    /// In hundredths of a percent.
    #[serde(rename = "share_bps")]
    #[schemars(with = "u16")]
    pub share: Bps,
}

/// A group of visitors, to use in many flags. Its lists of keys are kept apart from it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    /// Whoever fits one of them is in it, unless a list says otherwise.
    #[serde(default)]
    pub rules: Vec<SegmentRule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SegmentRule {
    pub all: Vec<Clause>,
    /// Only this part of those who fit, in hundredths of a percent.
    #[serde(default, rename = "share_bps")]
    #[schemars(with = "Option<u16>")]
    pub share: Option<Bps>,
    #[serde(default)]
    pub by: By,
}

#[cfg(test)]
mod tests;
