//! What the numbers of all visitors say about the variations of a test.
#![expect(clippy::float_arithmetic, reason = "chances are no whole numbers")]

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::numbers::{above, float, ln_gamma, z_for};
use super::{Counting, Measure};
use crate::experiment::{Belief, Beliefs};
use crate::split::Bps;

/// How a test is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// How likely each variation is to be better, after the planned days.
    Chances,
    /// Whether chance alone could explain the difference, once, after the planned days.
    Fixed,
    /// The same, but right at any moment, so one may look every day and stop. It needs more
    /// visitors for the same answer.
    Sequential,
}

/// Many comparisons find something by chance sooner or later. How that is made up for. It does not
/// touch `chances`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Correction {
    #[default]
    None,
    /// Hardly any wrong answer among all comparisons.
    Bonferroni,
    /// Only a small part of the answers is wrong. Finds more.
    BenjaminiHochberg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Judging {
    pub method: Method,
    /// How sure it must be, in hundredths of a percent. Usually 9,500.
    pub sure_at_bps: u16,
    #[serde(default)]
    pub correction: Correction,
    /// Makes up for what the same people did before they saw it, so that a difference shows with
    /// fewer of them (CUPED). Only for averages of `order-paid` and `class-booked`, and only
    /// of those who were signed in when they first saw it.
    #[serde(default)]
    pub uses_before: bool,
}

/// The visitors of one variation, for one measure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arm {
    pub variation: String,
    /// All who saw it.
    pub seen: u32,
    /// Each number that someone has. The others did nothing.
    pub values: Vec<Had>,
}

/// So many visitors have this number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Had {
    pub value: i64,
    /// And had this one in as long a time before they saw it.
    pub before: i64,
    pub visitors: u32,
}

/// One number of a variation: a part of the visitors, an average, or a percentile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reading {
    pub variation: String,
    /// 0 while there are too few to say anything of the value.
    pub counted: u32,
    /// Missing with fewer than two visitors, or too few for the percentile. With `uses_before`, what
    /// it would be if all variations had the same people.
    pub value: Option<f64>,
    /// How likely it is to be the best of all, in hundredths of a percent.
    pub best_bps: Option<u16>,
}

/// A variation against what is there today.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Versus {
    pub variation: String,
    pub difference: f64,
    /// Between these two the true difference lies, as sure as was asked for.
    pub low: f64,
    pub high: f64,
    /// The difference as a part of the value of today. Missing where that is 0.
    pub lift: Option<f64>,
    /// How likely it is to be better, in hundredths of a percent.
    pub better_bps: u16,
    /// How likely chance alone gives such a difference, after the correction. Not for `chances`.
    pub by_chance: Option<f64>,
    /// Never with fewer visitors counted on one side than the test asks for. So with `is_worse`.
    pub is_better: bool,
    pub is_worse: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Judged {
    pub readings: Vec<Reading>,
    pub versus: Vec<Versus>,
}

#[derive(Clone, Copy, Debug)]
pub struct Measured<'a> {
    pub measure: &'a Measure,
    pub arms: &'a [Arm],
}

/// What is known of one variation for one measure.
#[derive(Clone, Copy, Debug)]
struct Known {
    counted: u32,
    value: f64,
    /// How much one visitor differs from another.
    spread: f64,
    belief: Belief,
}

/// A comparison before the correction.
struct Raw<'a> {
    measure: usize,
    present: Known,
    new: Known,
    arm: &'a Arm,
    more_is_better: bool,
    by_chance: f64,
}

/// The same numbers always say the same. `present` is the variation that is there today. No side is
/// called better or worse before each has at least `least` visitors that count: two buyers who paid
/// the same would look sure.
pub fn compare(
    measured: &[Measured<'_>],
    present: &str,
    judging: Judging,
    least: u32,
) -> Vec<Judged> {
    let mut judged: Vec<Judged> = Vec::new();
    let mut raw = Vec::new();
    for (place, one) in measured.iter().enumerate() {
        let known = known_of(one, judging.uses_before);
        judged.push(Judged {
            readings: readings(one, &known),
            versus: Vec::new(),
        });
        raw.extend(against(place, one, &known, present, judging));
    }
    let chances: Vec<_> = raw.iter().map(|raw| raw.by_chance).collect();
    let (corrected, unsure) = corrected(&chances, judging);
    for (raw, by_chance) in raw.iter().zip(corrected) {
        if let Some(judged) = judged.get_mut(raw.measure) {
            let versus = raw.versus(by_chance, unsure, judging);
            let is_enough = raw.present.counted.min(raw.new.counted) >= least;
            judged.versus.push(Versus {
                is_better: versus.is_better && is_enough,
                is_worse: versus.is_worse && is_enough,
                ..versus
            });
        }
    }
    judged
}

fn against<'a>(
    place: usize,
    one: &Measured<'a>,
    known: &[Option<Known>],
    present: &str,
    judging: Judging,
) -> Vec<Raw<'a>> {
    let arms = || one.arms.iter().zip(known);
    let base = arms().find(|(arm, _)| arm.variation == present);
    let Some((_, Some(base))) = base else {
        return Vec::new();
    };
    let others = arms().filter(|(arm, _)| arm.variation != present);
    others
        .filter_map(|(arm, new)| {
            let new = (*new)?;
            Some(Raw {
                measure: place,
                present: *base,
                new,
                arm,
                more_is_better: one.measure.more_is_better,
                by_chance: by_chance(*base, new, judging.method),
            })
        })
        .collect()
}

fn off_by(present: Known, new: Known) -> f64 {
    let of = |known: Known| known.spread.powi(2) / f64::from(known.counted.max(1));
    (of(present) + of(new)).sqrt()
}

/// How far apart we expect two variations to be that differ at all, for a sequential test: a tenth
/// of what one visitor differs from another. A wrong guess costs time, never the truth.
fn expected(present: Known, new: Known) -> f64 {
    0.1 * f64::midpoint(present.spread.powi(2), new.spread.powi(2)).sqrt()
}

/// How far a sequential test must look, in parts of `off_by`, and how much it knows by now.
fn mixed(present: Known, new: Known) -> (f64, f64) {
    let own = off_by(present, new).powi(2);
    let guess = expected(present, new).powi(2);
    ((own + guess) / own, guess / (own + guess))
}

fn by_chance(present: Known, new: Known, method: Method) -> f64 {
    let off_by = off_by(present, new);
    if off_by <= 0.0 {
        return 1.0;
    }
    let z = (new.value - present.value) / off_by;
    match method {
        Method::Chances | Method::Fixed => 2.0 * above(z.abs()),
        Method::Sequential => {
            let (wider, knows) = mixed(present, new);
            (wider.sqrt() * (z * z * knows / -2.0).exp()).min(1.0)
        }
    }
}

/// Each chance made up for the number of comparisons, and how unsure each range may be.
fn corrected(chances: &[f64], judging: Judging) -> (Vec<f64>, f64) {
    let unsure = 1.0 - f64::from(judging.sure_at_bps) / 10_000.0;
    let count = f64::from(u32::try_from(chances.len()).unwrap_or(u32::MAX).max(1));
    match judging.correction {
        _ if judging.method == Method::Chances => (chances.to_vec(), unsure),
        Correction::None => (chances.to_vec(), unsure),
        Correction::Bonferroni => {
            let all = chances.iter().map(|chance| (chance * count).min(1.0));
            (all.collect(), unsure / count)
        }
        Correction::BenjaminiHochberg => {
            let all = benjamini_hochberg(chances, count);
            let found = all.iter().filter(|chance| **chance < unsure).count();
            let found = u32::try_from(found).unwrap_or(u32::MAX).max(1);
            (all, unsure * f64::from(found) / count)
        }
    }
}

fn benjamini_hochberg(chances: &[f64], count: f64) -> Vec<f64> {
    let mut order: Vec<_> = chances.iter().copied().enumerate().collect();
    order.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    let (mut least, mut rank) = (1.0_f64, count);
    let mut all = chances.to_vec();
    for (place, chance) in order {
        least = least.min(chance * count / rank);
        rank -= 1.0;
        if let Some(own) = all.get_mut(place) {
            *own = least;
        }
    }
    all
}

impl Raw<'_> {
    fn versus(&self, by_chance: f64, unsure: f64, judging: Judging) -> Versus {
        let difference = self.new.value - self.present.value;
        let off_by = off_by(self.present, self.new);
        let around = match judging.method {
            Method::Chances | Method::Fixed => z_for(unsure / 2.0),
            Method::Sequential if off_by <= 0.0 => 0.0,
            Method::Sequential => {
                let (wider, knows) = mixed(self.present, self.new);
                ((wider.ln() - 2.0 * unsure.ln()) / knows).sqrt()
            }
        } * off_by;
        let better = Beliefs(vec![self.present.belief, self.new.belief]).chances();
        let better = better.get(1).copied().filter(|_| off_by > 0.0);
        let better = better.unwrap_or(0.5);
        let sure_at = f64::from(judging.sure_at_bps) / 10_000.0;
        let is_up = (difference > 0.0) == self.more_is_better;
        let is_sure = by_chance < 1.0 - sure_at;
        let (is_better, is_worse) = match judging.method {
            Method::Chances => (better >= sure_at, better <= 1.0 - sure_at),
            Method::Fixed | Method::Sequential => (is_sure && is_up, is_sure && !is_up),
        };
        let base = self.present.value.abs();
        Versus {
            variation: self.arm.variation.clone(),
            difference,
            low: difference - around,
            high: difference + around,
            lift: (base > 0.0).then(|| difference / base),
            better_bps: Beliefs::to_bps(better).get(),
            by_chance: (judging.method != Method::Chances).then_some(by_chance),
            is_better,
            is_worse,
        }
    }
}

fn readings(one: &Measured<'_>, known: &[Option<Known>]) -> Vec<Reading> {
    let all: Option<Vec<_>> = known.iter().copied().collect();
    let differ = |all: &Vec<Known>| all.iter().any(|known| known.spread > 0.0);
    let best = all.filter(differ).map(|all| {
        let beliefs = all.iter().map(|known| known.belief);
        Beliefs(beliefs.collect()).chances()
    });
    let mut best = best.into_iter().flatten();
    let readings = one.arms.iter().zip(known).map(|(arm, known)| Reading {
        variation: arm.variation.clone(),
        counted: known.map_or(0, |known| known.counted),
        value: known.map(|known| known.value),
        best_bps: best.next().map(|chance| Beliefs::to_bps(chance).get()),
    });
    readings.collect()
}

/// Of each variation. One where all visitors did the same is taken to be as uneven as the others,
/// or it would look surer than it is. Of a yes or no we know how uneven it can be.
fn known_of(one: &Measured<'_>, uses_before: bool) -> Vec<Option<Known>> {
    let mut all: Vec<_> = one.arms.iter().map(|arm| known(one.measure, arm)).collect();
    if uses_before && one.measure.knows_before() {
        make_up_for_before(one.arms, &mut all);
    }
    let widest = all.iter().flatten().map(|known| known.spread);
    let widest = widest.fold(0.0, f64::max);
    for known in all.iter_mut().flatten() {
        if known.spread <= 0.0 {
            known.spread = if one.measure.is_yes_or_no() {
                known.uneven_at_least()
            } else {
                widest
            };
        }
        known.believe(one.measure);
    }
    all
}

/// What one variation has before (`x`) and after (`y`), and how the two go together.
struct Joint {
    count: f64,
    x: f64,
    y: f64,
    xx: f64,
    xy: f64,
    yy: f64,
}

impl Joint {
    fn of(arm: &Arm) -> Self {
        let count = f64::from(arm.seen.max(1));
        let all = || {
            let all = arm.values.iter();
            all.map(|had| {
                let visitors = f64::from(had.visitors);
                (float(had.before), float(had.value), visitors)
            })
        };
        let sum = |of: &dyn Fn(f64, f64) -> f64| all().map(|(x, y, n)| of(x, y) * n).sum::<f64>();
        let (x, y) = (sum(&|x, _| x) / count, sum(&|_, y| y) / count);
        Self {
            count,
            x,
            y,
            xx: sum(&|x, _| x * x) - count * x * x,
            xy: sum(&|x, y| x * y) - count * x * y,
            yy: sum(&|_, y| y * y) - count * y * y,
        }
    }
}

/// Takes away what follows from the past alone. The past must be read at the first view, where the
/// draw does not know it. Then that changes no true difference, only how much chance is in it.
fn make_up_for_before(arms: &[Arm], known: &mut [Option<Known>]) {
    let joint: Vec<_> = arms.iter().map(Joint::of).collect();
    let sum = |of: &dyn Fn(&Joint) -> f64| joint.iter().map(of).sum::<f64>();
    let apart = sum(&|one| one.xx);
    if apart <= 0.0 {
        return;
    }
    let follows = sum(&|one| one.xy) / apart;
    let usual = sum(&|one| one.x * one.count) / sum(&|one| one.count);
    for (known, one) in known.iter_mut().zip(&joint) {
        let Some(known) = known else {
            continue;
        };
        let left = one.yy - 2.0 * follows * one.xy + follows.powi(2) * one.xx;
        known.value = one.y - follows * (one.x - usual);
        known.spread = (left.max(0.0) / (one.count - 1.0).max(1.0)).sqrt();
    }
}

impl Known {
    /// As if one more had done it and one more had not.
    fn uneven_at_least(&self) -> f64 {
        let count = f64::from(self.counted);
        let part = (self.value * count + 1.0) / (count + 2.0);
        (part * (1.0 - part)).sqrt()
    }

    fn believe(&mut self, measure: &Measure) {
        let count = f64::from(self.counted);
        // Then the highest is always the best.
        let turned = if measure.more_is_better { 1.0 } else { -1.0 };
        self.belief = if measure.is_yes_or_no() {
            let goals = (self.value * count).round();
            let (goals, misses) = (goals, count - goals);
            if measure.more_is_better {
                Belief::Rate { goals, misses }
            } else {
                Belief::Rate {
                    goals: misses,
                    misses: goals,
                }
            }
        } else {
            Belief::Mean {
                mean: self.value * turned,
                spread: self.spread / count.sqrt(),
            }
        };
    }
}

fn known(measure: &Measure, arm: &Arm) -> Option<Known> {
    let values = arm.values.iter().map(|had| (had.value, had.visitors));
    let mut values: Vec<_> = values.collect();
    let have = values.iter().map(|(_, count)| *count);
    let have = have.fold(0_u32, u32::saturating_add);
    let leaves_out = matches!(
        measure.counting,
        Counting::Amount {
            nothing_is_zero: false,
            ..
        }
    );
    if !leaves_out {
        values.push((0, arm.seen.saturating_sub(have)));
    }
    values.retain(|(_, count)| *count > 0);
    values.sort_unstable();
    let counted = values.iter().map(|(_, count)| *count);
    let counted = counted.fold(0_u32, u32::saturating_add);
    if counted < 2 {
        return None;
    }
    let (value, spread) = match measure.counting {
        Counting::Amount {
            percentile: Some(percentile),
            ..
        } => at_percentile(&values, counted, percentile)?,
        Counting::Amount { .. }
        | Counting::Happened { .. }
        | Counting::HowOften { .. }
        | Counting::Steps { .. } => average(&values, counted),
    };
    Some(Known {
        counted,
        value,
        spread,
        belief: Belief::Mean {
            mean: value,
            spread,
        },
    })
}

fn average(values: &[(i64, u32)], counted: u32) -> (f64, f64) {
    let counted = f64::from(counted);
    let all = || {
        values
            .iter()
            .map(|(value, n)| (float(*value), f64::from(*n)))
    };
    let mean = all().map(|(value, n)| value * n).sum::<f64>() / counted;
    let squares: f64 = all().map(|(value, n)| (value - mean).powi(2) * n).sum();
    (mean, (squares / (counted - 1.0)).sqrt())
}

/// The value at this place among all, and how far it may be off, from the values a little below
/// and above it. `None` when there are too few for those.
fn at_percentile(values: &[(i64, u32)], counted: u32, percentile: u8) -> Option<(f64, f64)> {
    let part = f64::from(percentile) / 100.0;
    let counted = f64::from(counted);
    let at = |place: f64| {
        let mut before = 0.0;
        let found = values.iter().find(|(_, n)| {
            before += f64::from(*n);
            before >= place
        });
        let found = found.or(values.last());
        found.map_or(0.0, |(value, _)| float(*value))
    };
    let middle = counted * part;
    let around = 1.96 * (counted * part * (1.0 - part)).sqrt();
    if middle - around < 1.0 || middle + around > counted {
        return None;
    }
    let off_by = (at(middle + around) - at(middle - around)) / (2.0 * 1.96);
    Some((at(middle), off_by * counted.sqrt()))
}

/// How surely the shares are taken to be right before anyone came, in visitors. The more, the longer
/// it takes to find a small fault.
const SHARES_TRUSTED: f64 = 100.0;

/// How likely chance alone ever makes the numbers of visitors as uneven as they are, against the
/// shares they should have. Right however often one looks. Next to nothing means that something
/// counts wrong, and that the results say nothing.
pub fn shares_fit(seen: &[(u32, Bps)]) -> f64 {
    let all: f64 = seen.iter().map(|(seen, _)| f64::from(*seen)).sum();
    let whole: f64 = seen.iter().map(|(_, share)| f64::from(share.get())).sum();
    if all <= 0.0 || whole <= 0.0 {
        return 1.0;
    }
    // How much better any other shares explain the numbers than those they should have.
    let parts = seen.iter().filter(|(_, share)| share.get() > 0);
    let parts = parts.map(|(seen, share)| {
        let share = f64::from(share.get()) / whole;
        let (seen, trusted) = (f64::from(*seen), SHARES_TRUSTED * share);
        ln_gamma(trusted + seen) - ln_gamma(trusted) - seen * share.ln()
    });
    let whole = ln_gamma(SHARES_TRUSTED) - ln_gamma(SHARES_TRUSTED + all);
    (-(whole + parts.sum::<f64>())).exp().min(1.0)
}

#[cfg(test)]
mod tests;
