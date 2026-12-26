//! What must be true of a flag or a segment before it is kept.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use super::clause::can_compare;
use super::{By, Clause, Gradual, Segment, Serve, Setting, Share, Test, ValueKind, Variation};
use crate::slug::Slug;
use crate::split::Bps;

const MOST_VARIATIONS: usize = 20;
/// Of all variations together, because a page may ask for all flags at once.
const LARGEST_VALUES: usize = 40_000;
/// Of a whole setting or segment, as JSON. Each question to the flags reads it.
const LARGEST_SETTING: usize = 100_000;
/// How many flags or segments can stand one behind the other.
const LONGEST_CHAIN: usize = 20;
const MOST_CHOSEN: usize = 1_000;
const MOST_RULES: usize = 50;
const MOST_CLAUSES: usize = 20;
const MOST_VALUES: usize = 500;
/// A pattern takes much longer than a comparison.
const MOST_PATTERNS: usize = 5;
const MOST_STEPS: usize = 20;
const MOST_NEEDS: usize = 10;
const LONGEST_KEY: usize = 200;
/// Of one step: a year.
const MOST_MINUTES: u32 = 525_600;

/// The other flags and the segments, as far as a flag can point to them.
#[derive(Clone, Debug, Default)]
pub struct Others {
    /// Each flag with its variations and the flags that it needs itself.
    pub flags: BTreeMap<String, (BTreeSet<String>, Vec<String>)>,
    /// Each segment with the segments that it asks for itself.
    pub segments: BTreeMap<String, Vec<String>>,
}

type Fields = Vec<&'static str>;

fn is_slug(text: &str) -> bool {
    text.parse::<Slug>().is_ok()
}

/// Those that are wrong, by the name of their field.
fn wrong(checks: &[(&'static str, bool)]) -> Fields {
    let wrong = checks.iter().filter(|(_, fits)| !fits);
    wrong.map(|(field, _)| *field).collect()
}

pub fn check_variations(kind: ValueKind, variations: &[Variation]) -> Fields {
    let keys: BTreeSet<_> = variations.iter().map(|one| &one.key).collect();
    let number = (2..=MOST_VARIATIONS).contains(&variations.len());
    let value_fits = |one: &Variation| match kind {
        ValueKind::Switch => one.value.is_boolean(),
        ValueKind::Text => one.value.is_string(),
        ValueKind::Number => one.value.is_number(),
        ValueKind::Data => true,
    };
    let sizes = variations.iter().map(|one| one.value.to_string().len());
    wrong(&[
        ("variations", number && keys.len() == variations.len()),
        (
            "variations.key",
            variations.iter().all(|one| is_slug(&one.key)),
        ),
        (
            "variations.value",
            variations.iter().all(value_fits) && sizes.sum::<usize>() <= LARGEST_VALUES,
        ),
    ])
}

/// `flag` is the key of the flag, and `has` its variations.
pub fn check_setting(
    flag: &str,
    has: &BTreeSet<String>,
    setting: &Setting,
    others: &Others,
) -> Fields {
    let ids: BTreeSet<_> = setting.rules.iter().map(|rule| &rule.id).collect();
    let rules_fit =
        setting.rules.len() <= MOST_RULES && ids.len() == setting.rules.len() && is_small(setting);
    let chosen = || setting.chosen.iter();
    let named: BTreeSet<_> = chosen().map(|one| (&one.kind, &one.key)).collect();
    let chosen_fit = setting.chosen.len() <= MOST_CHOSEN
        && named.len() == setting.chosen.len()
        && chosen()
            .all(|one| is_slug(&one.kind) && is_key(&one.key) && has.contains(&one.variation));
    let mut rules = setting.rules.iter();
    wrong(&[
        ("off", has.contains(&setting.off)),
        ("needs", needs_fit(flag, setting, others)),
        ("chosen", chosen_fit),
        (
            "rules",
            rules_fit && setting.rules.iter().all(|rule| is_slug(&rule.id)),
        ),
        (
            "rules.all",
            setting
                .rules
                .iter()
                .all(|rule| clauses_fit(&rule.all, others)),
        ),
        (
            "rules.serve",
            rules.all(|rule| serve_fits(&rule.serve, has)),
        ),
        ("otherwise", serve_fits(&setting.otherwise, has)),
    ])
}

fn is_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= LONGEST_KEY && !key.contains(char::is_control)
}

fn needs_fit(flag: &str, setting: &Setting, others: &Others) -> bool {
    let is_there = |needed: &super::Needed| {
        let other = others.flags.get(&needed.flag);
        other.is_some_and(|(variations, _)| variations.contains(&needed.variation))
    };
    let all = others.flags.iter();
    let all = all.map(|(flag, (_, needs))| (flag.as_str(), needs.as_slice()));
    let first: Vec<_> = setting.needs.iter().map(|need| need.flag.clone()).collect();
    setting.needs.len() <= MOST_NEEDS
        && setting.needs.iter().all(is_there)
        && chains_end(flag, &first, all.collect())
}

fn is_small(setting: &impl Serialize) -> bool {
    serde_json::to_string(setting).is_ok_and(|text| text.len() <= LARGEST_SETTING)
}

/// Whether nothing leads round in a circle or over too many others, once `name` points to `first`.
fn chains_end<'a>(
    name: &'a str,
    first: &'a [String],
    mut open: BTreeMap<&'a str, &'a [String]>,
) -> bool {
    open.insert(name, first);
    // Each round takes away those that point to nothing that is left.
    for _ in 0..LONGEST_CHAIN {
        let left: BTreeSet<_> = open.keys().copied().collect();
        open.retain(|_, points| points.iter().any(|one| left.contains(one.as_str())));
    }
    open.is_empty()
}

fn serve_fits(serve: &Serve, has: &BTreeSet<String>) -> bool {
    match serve {
        Serve::One { variation } => has.contains(variation),
        Serve::Split { by, shares } => by_fits(by) && shares_fit(shares, has),
        Serve::Gradual(gradual) => by_fits(&gradual.by) && gradual_fits(gradual, has),
    }
}

fn by_fits(by: &By) -> bool {
    let attribute = by.attribute.as_deref();
    is_slug(&by.kind) && attribute.is_none_or(is_key)
}

fn shares_fit(shares: &[Share], has: &BTreeSet<String>) -> bool {
    let sum: u32 = shares.iter().map(|one| u32::from(one.share.get())).sum();
    let named: BTreeSet<_> = shares.iter().map(|one| &one.variation).collect();
    sum == u32::from(Bps::WHOLE.get())
        && named.len() == shares.len()
        && shares.iter().all(|one| has.contains(&one.variation))
}

/// The share only grows, or someone would have the new variation and lose it again.
fn gradual_fits(gradual: &Gradual, has: &BTreeSet<String>) -> bool {
    let steps = &gradual.steps;
    gradual.from != gradual.to
        && has.contains(&gradual.from)
        && has.contains(&gradual.to)
        && (1..=MOST_STEPS).contains(&steps.len())
        && steps.is_sorted_by_key(|step| step.share)
        && steps
            .iter()
            .all(|step| (1..=MOST_MINUTES).contains(&step.minutes))
}

fn clauses_fit(clauses: &[Clause], others: &Others) -> bool {
    (1..=MOST_CLAUSES).contains(&clauses.len())
        && clauses.iter().all(|clause| clause_fits(clause, others))
}

fn clause_fits(clause: &Clause, others: &Others) -> bool {
    let is_there = |value: &Value| {
        let segment = value.as_str();
        segment.is_some_and(|segment| others.segments.contains_key(segment))
    };
    let mut values = clause.values.iter();
    let most = if clause.is == Test::Matches {
        MOST_PATTERNS
    } else {
        MOST_VALUES
    };
    let values_fit = (1..=most).contains(&clause.values.len())
        && values.all(|value| can_compare(clause.is, value));
    let asks_fit = if clause.is == Test::InSegment {
        clause.values.iter().all(is_there)
    } else {
        is_key(&clause.attribute)
    };
    is_slug(&clause.kind) && values_fit && asks_fit
}

/// The segments that these questions name.
pub(super) fn asked<'a>(clauses: impl Iterator<Item = &'a Clause>) -> Vec<String> {
    let asks = clauses.filter(|clause| clause.is == Test::InSegment);
    let names = asks.flat_map(|clause| clause.values.iter().filter_map(Value::as_str));
    names.map(str::to_owned).collect()
}

pub fn check_segment(name: &str, segment: &Segment, others: &Others) -> Fields {
    let all = others.segments.iter();
    let all = all.map(|(name, asks)| (name.as_str(), asks.as_slice()));
    let first = segment.asks();
    let mut rules = segment.rules.iter();
    wrong(&[
        (
            "rules",
            segment.rules.len() <= MOST_RULES
                && is_small(segment)
                && chains_end(name, &first, all.collect()),
        ),
        (
            "rules.all",
            rules.all(|rule| by_fits(&rule.by) && clauses_fit(&rule.all, others)),
        ),
    ])
}
