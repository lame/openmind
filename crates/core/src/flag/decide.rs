//! The decision of a flag for one visitor.

use jiff::Timestamp;

use super::clause::fits;
use super::{By, Clause, Gradual, Segment, SegmentRule, Serve, Setting, Share, Test, Who};
use crate::experiment::Draw;

/// How far flags and segments may point to each other. A loop is refused when it is saved, so this
/// only stops one that came in some other way.
const DEEPEST: u8 = 20;

/// What a decision looks up. Everything is read before, so that deciding never waits.
pub trait Known {
    fn setting(&self, flag: &str) -> Option<&Setting>;
    fn segment(&self, segment: &str) -> Option<&Segment>;
    /// Whether a list of the segment names one of them: `Some(false)` is a list of those left out.
    fn listed(&self, segment: &str, who: &Who) -> Option<bool>;
    /// The same text always draws the same.
    fn draw(&self, text: &str) -> Draw;
    fn now(&self) -> Timestamp;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision<'a> {
    pub variation: &'a str,
    pub why: Why<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why<'a> {
    Off,
    /// Another flag that it needs is off or gives something else.
    Needs {
        flag: &'a str,
    },
    Chosen,
    Rule {
        id: &'a str,
    },
    Otherwise,
}

/// `None` for a flag that is not there.
pub fn decide<'a>(flag: &'a str, who: &Who, known: &'a dyn Known) -> Option<Decision<'a>> {
    decide_at(flag, who, known, 0)
}

fn decide_at<'a>(
    flag: &'a str,
    who: &Who,
    known: &'a dyn Known,
    depth: u8,
) -> Option<Decision<'a>> {
    let setting = known.setting(flag)?;
    let off = |why| {
        Some(Decision {
            variation: &setting.off,
            why,
        })
    };
    if !setting.is_on {
        return off(Why::Off);
    }
    let is_met = |flag: &'a str, wanted: &str| {
        let given = (depth < DEEPEST)
            .then(|| decide_at(flag, who, known, depth.saturating_add(1)))
            .flatten();
        given.is_some_and(|given| given.why != Why::Off && given.variation == wanted)
    };
    let mut needs = setting.needs.iter();
    if let Some(unmet) = needs.find(|need| !is_met(&need.flag, &need.variation)) {
        return off(Why::Needs { flag: &unmet.flag });
    }
    Some(among(flag, setting, who, known))
}

fn among<'a>(flag: &str, setting: &'a Setting, who: &Who, known: &'a dyn Known) -> Decision<'a> {
    let now = known.now();
    let chosen = setting.chosen.iter().find(|chosen| {
        let is_over = chosen.until.is_some_and(|until| until <= now);
        !is_over && who.key(&chosen.kind) == Some(&chosen.key)
    });
    if let Some(chosen) = chosen {
        return Decision {
            variation: &chosen.variation,
            why: Why::Chosen,
        };
    }
    let mut rules = setting.rules.iter();
    let rule = rules.find(|rule| all_fit(&rule.all, who, known, 0));
    let (serve, why) = match rule {
        Some(rule) => (&rule.serve, Why::Rule { id: &rule.id }),
        None => (&setting.otherwise, Why::Otherwise),
    };
    let draw = |by: &By| {
        let drawn = who.drawn_by(&by.kind, by.attribute.as_deref())?;
        Some(known.draw(&format!("{flag}:{}:{}:{drawn}", setting.draw, by.kind)))
    };
    Decision {
        variation: served(serve, &draw, now),
        why,
    }
}

/// Someone who cannot be drawn gets what most would call the safe one: the first of a split, and
/// the old one while it changes.
fn served<'a>(serve: &'a Serve, draw: &dyn Fn(&By) -> Option<Draw>, now: Timestamp) -> &'a str {
    match serve {
        Serve::One { variation } => variation,
        Serve::Split { by, shares } => split(shares, draw(by)),
        Serve::Gradual(gradual) => changing(gradual, draw(&gradual.by), now),
    }
}

fn split(shares: &[Share], draw: Option<Draw>) -> &str {
    let mut end = 0_u16;
    let drawn = draw.and_then(|draw| {
        shares.iter().find(|share| {
            end = end.saturating_add(share.share.get());
            draw.is_below(end)
        })
    });
    let share = drawn.or_else(|| shares.first());
    share.map_or("", |share| &share.variation)
}

fn changing(gradual: &Gradual, draw: Option<Draw>, now: Timestamp) -> &str {
    let share = gradual.share_at(now);
    let has_it = match draw {
        Some(draw) => draw.is_below(share.get()),
        None => now >= gradual.ends_at(),
    };
    if has_it { &gradual.to } else { &gradual.from }
}

fn all_fit(clauses: &[Clause], who: &Who, known: &dyn Known, depth: u8) -> bool {
    clauses.iter().all(|clause| {
        if clause.is != Test::InSegment {
            return fits(clause, who);
        }
        let mut names = clause.values.iter().filter_map(|value| value.as_str());
        names.any(|name| is_in(name, who, known, depth)) != clause.not
    })
}

pub fn is_in_segment(segment: &str, who: &Who, known: &dyn Known) -> bool {
    is_in(segment, who, known, 0)
}

fn is_in(name: &str, who: &Who, known: &dyn Known, depth: u8) -> bool {
    let Some(segment) = known.segment(name).filter(|_| depth < DEEPEST) else {
        return false;
    };
    known.listed(name, who).unwrap_or_else(|| {
        let mut rules = segment.rules.iter();
        rules.any(|rule| {
            all_fit(&rule.all, who, known, depth.saturating_add(1))
                && is_drawn(name, rule, who, known)
        })
    })
}

fn is_drawn(name: &str, rule: &SegmentRule, who: &Who, known: &dyn Known) -> bool {
    let Some(share) = rule.share else {
        return true;
    };
    let drawn = who.drawn_by(&rule.by.kind, rule.by.attribute.as_deref());
    drawn.is_some_and(|drawn| {
        let text = format!("segment {name}:{}:{drawn}", rule.by.kind);
        known.draw(&text).is_below(share.get())
    })
}
