//! The decision of a flag for one visitor.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;

use super::clause::fits;
use super::{By, Clause, Gradual, Segment, SegmentRule, Serve, Setting, Share, Test, Who};
use crate::experiment::Draw;
use crate::split::Bps;

/// How far flags and segments may point to each other. Fewer are allowed when they are saved, so
/// this only stops what came in some other way.
const DEEPEST: u8 = 40;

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
    /// Whether a test on this place counts them: the draw decided, and both sides of it are alike.
    pub is_compared: bool,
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

/// Decides for one visitor. Each flag and each segment is looked at once, however many ask for it.
pub struct Deciding<'a> {
    who: &'a Who,
    known: &'a dyn Known,
    flags: BTreeMap<&'a str, Option<Decision<'a>>>,
    segments: BTreeMap<&'a str, bool>,
    depth: u8,
}

impl fmt::Debug for Deciding<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Deciding").finish_non_exhaustive()
    }
}

impl<'a> Deciding<'a> {
    pub fn new(who: &'a Who, known: &'a dyn Known) -> Self {
        Self {
            who,
            known,
            flags: BTreeMap::new(),
            segments: BTreeMap::new(),
            depth: 0,
        }
    }

    /// `None` for a flag that is not there.
    pub fn decide(&mut self, flag: &'a str) -> Option<Decision<'a>> {
        if let Some(found) = self.flags.get(flag) {
            return *found;
        }
        // Whoever comes back here in a loop finds a flag that is not there.
        self.flags.insert(flag, None);
        let setting = self.known.setting(flag)?;
        let decision = self.deeper(|deciding| deciding.first(flag, setting))?;
        self.flags.insert(flag, Some(decision));
        Some(decision)
    }

    pub fn is_in(&mut self, segment: &'a str) -> bool {
        if let Some(found) = self.segments.get(segment) {
            return *found;
        }
        self.segments.insert(segment, false);
        let is_in = self.deeper(|deciding| Some(deciding.belongs(segment)));
        let is_in = is_in.unwrap_or(false);
        self.segments.insert(segment, is_in);
        is_in
    }

    fn deeper<T>(&mut self, work: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth >= DEEPEST {
            return None;
        }
        self.depth = self.depth.saturating_add(1);
        let done = work(self);
        self.depth = self.depth.saturating_sub(1);
        done
    }

    fn first(&mut self, flag: &str, setting: &'a Setting) -> Option<Decision<'a>> {
        let off = |why| {
            Some(Decision {
                variation: &setting.off,
                why,
                is_compared: false,
            })
        };
        if !setting.is_on {
            return off(Why::Off);
        }
        for need in &setting.needs {
            let given = self.decide(&need.flag);
            let is_met =
                |given: Decision<'_>| given.why != Why::Off && given.variation == need.variation;
            if !given.is_some_and(is_met) {
                return off(Why::Needs { flag: &need.flag });
            }
        }
        Some(self.among(flag, setting))
    }

    fn among(&mut self, flag: &str, setting: &'a Setting) -> Decision<'a> {
        let now = self.known.now();
        let chosen = setting.chosen.iter().find(|chosen| {
            let is_over = chosen.until.is_some_and(|until| until <= now);
            !is_over && self.who.key(&chosen.kind) == Some(&chosen.key)
        });
        if let Some(chosen) = chosen {
            return Decision {
                variation: &chosen.variation,
                why: Why::Chosen,
                is_compared: false,
            };
        }
        let mut rules = setting.rules.iter();
        let rule = rules.find(|rule| self.all_fit(&rule.all));
        let (serve, why) = match rule {
            Some(rule) => (&rule.serve, Why::Rule { id: &rule.id }),
            None => (&setting.otherwise, Why::Otherwise),
        };
        let draw = |by: &By| {
            let drawn = self.who.drawn_by(&by.kind, by.attribute.as_deref())?;
            Some(self.known.draw(&setting.draws(flag, &by.kind, &drawn)))
        };
        let (variation, is_compared) = served(serve, &draw, now);
        Decision {
            variation,
            why,
            is_compared,
        }
    }

    fn all_fit(&mut self, clauses: &'a [Clause]) -> bool {
        clauses.iter().all(|clause| {
            if clause.is != Test::InSegment {
                return fits(clause, self.who);
            }
            let mut names = clause.values.iter().filter_map(|value| value.as_str());
            names.any(|name| self.is_in(name)) != clause.not
        })
    }

    fn belongs(&mut self, name: &'a str) -> bool {
        let Some(segment) = self.known.segment(name) else {
            return false;
        };
        if let Some(listed) = self.known.listed(name, self.who) {
            return listed;
        }
        let mut rules = segment.rules.iter();
        rules.any(|rule| self.all_fit(&rule.all) && self.is_drawn(name, rule))
    }

    fn is_drawn(&self, name: &str, rule: &SegmentRule) -> bool {
        let Some(share) = rule.share else {
            return true;
        };
        let by = &rule.by;
        let drawn = self.who.drawn_by(&by.kind, by.attribute.as_deref());
        drawn.is_some_and(|drawn| {
            let text = format!("segment {name}:{}:{drawn}", by.kind);
            self.known.draw(&text).is_below(share.get())
        })
    }
}

impl Setting {
    /// The text that is drawn for one visitor of this flag.
    pub fn draws(&self, flag: &str, kind: &str, key: &str) -> String {
        format!("{flag}:{}:{kind}:{key}", self.draw)
    }
}

impl Serve {
    /// What someone gets here who is drawn like this. `None` when a test would not compare them.
    pub fn compared(&self, draw: Draw, now: Timestamp) -> Option<&str> {
        let (variation, is_compared) = served(self, &|_| Some(draw), now);
        is_compared.then_some(variation)
    }
}

/// Someone who cannot be drawn gets what most would call the safe one: the first of a split, and
/// the old one while it changes. Also says whether a test compares them.
fn served<'a>(
    serve: &'a Serve,
    draw: &dyn Fn(&By) -> Option<Draw>,
    now: Timestamp,
) -> (&'a str, bool) {
    match serve {
        Serve::One { variation } => (variation, false),
        Serve::Split { by, shares } => {
            let draw = draw(by);
            (split(shares, draw), draw.is_some())
        }
        Serve::Gradual(gradual) => {
            let draw = draw(&gradual.by);
            let share = gradual.share_at(now);
            let is_compared = draw.is_some_and(|draw| is_like(draw, share));
            (changing(gradual, draw, now), is_compared)
        }
    }
}

/// During a gradual change, those with the new variation are compared with as many who get it last.
/// So both sides come at the same time, and nobody changes sides before half of all have it.
fn is_like(draw: Draw, share: Bps) -> bool {
    let share = share.get();
    let last = Bps::WHOLE.get().saturating_sub(share);
    share <= last && (draw.is_below(share) || !draw.is_below(last))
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
        None => gradual.is_over(now),
    };
    if has_it { &gradual.to } else { &gradual.from }
}
