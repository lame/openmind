//! What the counts of a test say. The only place in the rules that needs decimal numbers.
//!
//! Before the test, every goal rate is taken to be equally likely. After `goals` of `seen`, what we
//! believe about a rate is then a Beta distribution. The chance that a version is the best is the
//! chance that its rate is above all the others, added up over a fine grid of rates.

use super::{Chance, ExperimentRules, Verdict, VersionCounts};
use crate::split::Bps;

/// Points of the grid. Fine enough that the answers do not change in their last digit.
const POINTS: u32 = 4_000;

/// The same counts always give the same answer. `days` is how long the test has run.
///
/// Whoever looks every day and stops at the first good moment is wrong more often than the chance
/// says. The least number of days and visitors is there to keep that small.
pub fn judge(counts: &[VersionCounts], days: u16, rules: &ExperimentRules) -> Verdict {
    if let Some(early) = too_early(counts, days, rules) {
        return early;
    }
    let result = Beliefs::from(counts).result();
    let chances: Vec<_> = counts
        .iter()
        .zip(result.chances)
        .map(|(count, best)| Chance {
            version: count.version.clone(),
            best,
        })
        .collect();
    let front = chances.iter().max_by_key(|chance| chance.best);
    match front {
        Some(front) if front.best.get() >= rules.sure_at_bps => Verdict::Winner {
            chance: front.clone(),
        },
        _ if days >= rules.most_days || result.loss_bps <= rules.small_loss_bps => {
            Verdict::NoRealDifference
        }
        _ => Verdict::Leaning { chances },
    }
}

fn too_early(counts: &[VersionCounts], days: u16, rules: &ExperimentRules) -> Option<Verdict> {
    let missing = |count: &VersionCounts| rules.smallest_sample.saturating_sub(count.seen);
    let more_visitors_needed = counts.iter().map(missing).fold(0, u32::saturating_add);
    let more_days_needed = rules.least_days.saturating_sub(days);
    (more_visitors_needed > 0 || more_days_needed > 0).then_some(Verdict::TooEarly {
        more_visitors_needed,
        more_days_needed,
    })
}

struct Judged {
    chances: Vec<Bps>,
    /// What picking the version in front costs on average, as a part of its goal rate.
    loss_bps: u16,
}

/// What we believe about one number of a version.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Belief {
    /// A rate, from those who did it and those who did not.
    Rate { goals: f64, misses: f64 },
    /// An average, and how far it may be off.
    Mean { mean: f64, spread: f64 },
}

#[derive(Debug)]
pub(crate) struct Beliefs(pub Vec<Belief>);

impl Beliefs {
    fn from(counts: &[VersionCounts]) -> Self {
        let belief = |count: &VersionCounts| Belief::Rate {
            goals: f64::from(count.goals.min(count.seen)),
            misses: f64::from(count.seen.saturating_sub(count.goals)),
        };
        Self(counts.iter().map(belief).collect())
    }
}

#[expect(clippy::float_arithmetic, reason = "chances are no whole numbers")]
impl Belief {
    fn mean(self) -> f64 {
        match self {
            Self::Rate { goals, misses } => (goals + 1.0) / (goals + misses + 2.0),
            Self::Mean { mean, .. } => mean,
        }
    }

    fn spread(self) -> f64 {
        match self {
            Self::Rate { goals, misses } => {
                let mean = self.mean();
                (mean * (1.0 - mean) / (goals + misses + 3.0)).sqrt()
            }
            Self::Mean { spread, .. } => spread,
        }
    }

    /// The logarithm of how likely this value is, less something that is the same for all.
    fn height(self, value: f64) -> f64 {
        match self {
            Self::Rate { goals, misses } => goals * value.ln() + misses * (1.0 - value).ln(),
            Self::Mean { mean, spread } => ((value - mean) / spread).powi(2) / -2.0,
        }
    }

    fn keep_in(self, value: f64) -> f64 {
        match self {
            Self::Rate { .. } => value.clamp(0.0, 1.0),
            Self::Mean { .. } => value,
        }
    }

    /// How likely each rate of the grid is. The parts add up to 1.
    fn on(self, grid: &[f64]) -> Vec<f64> {
        let heights = grid.iter().map(|value| self.height(*value));
        let heights: Vec<f64> = heights.collect();
        // Against the highest, because the numbers themselves are too small to hold.
        let top = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let parts: Vec<f64> = heights.iter().map(|height| (height - top).exp()).collect();
        let sum: f64 = parts.iter().sum();
        parts.iter().map(|part| part / sum).collect()
    }
}

#[expect(clippy::float_arithmetic, reason = "chances are no whole numbers")]
impl Beliefs {
    /// Rates from well below the lowest to well above the highest that is likely.
    fn grid(&self) -> Vec<f64> {
        let edge = |side: f64| {
            let beliefs = self.0.iter();
            beliefs.map(move |belief| belief.keep_in(belief.mean() + side * 10.0 * belief.spread()))
        };
        let low = edge(-1.0).fold(f64::INFINITY, f64::min);
        let high = edge(1.0).fold(f64::NEG_INFINITY, f64::max);
        let step = (high - low) / f64::from(POINTS);
        (0..POINTS)
            .map(|point| low + (f64::from(point) + 0.5) * step)
            .collect()
    }

    /// How likely each is to be the highest of all. Together they are 1.
    pub(crate) fn chances(&self) -> Vec<f64> {
        self.chances_on(&self.grid()).0
    }

    /// Also how likely each is to be below each point.
    fn chances_on(&self, grid: &[f64]) -> (Vec<f64>, Vec<Vec<f64>>) {
        let parts: Vec<_> = self.0.iter().map(|belief| belief.on(grid)).collect();
        let below: Vec<_> = parts.iter().map(|parts| Self::running_sum(parts)).collect();
        let is_best = |own: usize| -> f64 {
            let others = |point: usize| -> f64 {
                let others = below.iter().enumerate().filter(|(other, _)| *other != own);
                others.map(|(_, below)| at(below, point)).product()
            };
            let own = parts.get(own).map(Vec::as_slice).unwrap_or_default();
            let points = own.iter().enumerate();
            points.map(|(point, part)| part * others(point)).sum()
        };
        let chances: Vec<f64> = (0..parts.len()).map(is_best).collect();
        // Rounding on the grid leaves the sum a hair off 1.
        let sum: f64 = chances.iter().sum();
        let chances = chances.iter().map(|chance| chance / sum).collect();
        (chances, below)
    }

    fn result(&self) -> Judged {
        let grid = self.grid();
        let (chances, below) = self.chances_on(&grid);
        Judged {
            loss_bps: Self::to_bps(self.loss(&chances, &grid, &below)).get(),
            chances: chances.into_iter().map(Self::to_bps).collect(),
        }
    }

    /// The best rate we may expect among all, less that of the version in front.
    fn loss(&self, chances: &[f64], grid: &[f64], below: &[Vec<f64>]) -> f64 {
        let front = chances
            .iter()
            .zip(&self.0)
            .max_by(|(one, _), (other, _)| one.total_cmp(other));
        let Some((_, front)) = front else {
            return 0.0;
        };
        let all_below = |point: usize| -> f64 { below.iter().map(|sum| at(sum, point)).product() };
        let mut best = 0.0;
        let mut before = 0.0;
        for (point, rate) in grid.iter().enumerate() {
            let now = all_below(point);
            best += rate * (now - before);
            before = now;
        }
        (best / before / front.mean() - 1.0).max(0.0)
    }

    /// For each point, how likely it is to be there or below. Half of the point's own part counts,
    /// so two equal versions come out equal.
    fn running_sum(parts: &[f64]) -> Vec<f64> {
        let mut sum = 0.0;
        let sums = parts.iter().map(|part| {
            sum += part;
            sum - part / 2.0
        });
        sums.collect()
    }

    /// The nearest hundredth of a percent.
    pub(crate) fn to_bps(part: f64) -> Bps {
        let wanted = part * 10_000.0 - 0.5;
        let mut steps = 0..Bps::WHOLE.get();
        let nearest = steps.find(|bps| f64::from(*bps) >= wanted);
        nearest
            .and_then(|bps| Bps::new(bps).ok())
            .unwrap_or(Bps::WHOLE)
    }
}

fn at(list: &[f64], point: usize) -> f64 {
    list.get(point).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use proptest::prelude::*;

    fn counts(all: &[(u32, u32)]) -> Vec<VersionCounts> {
        let numbered = (1_u8..).zip(all);
        numbered
            .map(|(number, (seen, goals))| VersionCounts {
                version: Id::example(number),
                seen: *seen,
                goals: *goals,
            })
            .collect()
    }

    fn chances(all: &[(u32, u32)]) -> Vec<u16> {
        let result = Beliefs::from(&counts(all)).result();
        result.chances.into_iter().map(Bps::get).collect()
    }

    fn after(days: u16, all: &[(u32, u32)]) -> Verdict {
        judge(&counts(all), days, &ExperimentRules::default())
    }

    /// From the exact sum for two versions, worked out apart from this code.
    #[test]
    fn two_versions_agree_with_the_exact_answer() {
        for (present, new, wanted) in [
            ((100, 10), (100, 10), 5_000),
            ((1_000, 100), (1_000, 130), 9_822),
            ((500, 20), (500, 31), 9_418),
            ((120, 0), (120, 3), 9_391),
            ((200, 20), (20_000, 2_100), 5_437),
            ((50_000, 2_500), (50_000, 2_600), 9_247),
            ((100, 100), (100, 99), 2_488),
        ] {
            let found = chances(&[present, new]);
            assert!(
                found[1].abs_diff(wanted) <= 1,
                "{present:?} {new:?} {found:?}"
            );
            assert!((9_999..=10_001).contains(&found.iter().sum::<u16>()));
        }
    }

    #[test]
    fn versions_that_did_the_same_have_the_same_chance() {
        assert_eq!(chances(&[(400, 40); 2]), [5_000, 5_000]);
        assert_eq!(chances(&[(400, 40); 4]), [2_500; 4]);
        assert_eq!(chances(&[(100, 0); 2]), [5_000, 5_000]);
    }

    #[test]
    fn nothing_is_said_before_two_weeks_and_enough_visitors() {
        assert_eq!(
            after(3, &[(1_000, 10), (1_000, 200)]),
            Verdict::TooEarly {
                more_visitors_needed: 0,
                more_days_needed: 11
            }
        );
        assert_eq!(
            after(20, &[(90, 10), (60, 20)]),
            Verdict::TooEarly {
                more_visitors_needed: 50,
                more_days_needed: 0
            }
        );
    }

    #[test]
    fn a_clear_difference_has_a_winner_and_a_small_one_leans() {
        let Verdict::Winner { chance } = after(14, &[(1_000, 100), (1_000, 150)]) else {
            panic!("no winner");
        };
        assert_eq!(chance.version, Id::example(2));
        assert!(chance.best.get() > 9_900);
        // What is there today can win too.
        let Verdict::Winner { chance } = after(14, &[(1_000, 150), (1_000, 100)]) else {
            panic!("no winner");
        };
        assert_eq!(chance.version, Id::example(1));
        let Verdict::Leaning { chances } = after(14, &[(300, 30), (300, 36)]) else {
            panic!("not leaning");
        };
        assert_eq!(chances.len(), 2);
    }

    #[test]
    fn as_good_as_each_other_is_an_answer_too() {
        let same = [(40_000, 4_000), (40_000, 4_010)];
        assert_eq!(after(14, &same), Verdict::NoRealDifference);
        // After three months, waiting longer is not worth it.
        let leaning = [(300, 30), (300, 36)];
        assert!(matches!(after(91, &leaning), Verdict::Leaning { .. }));
        assert_eq!(after(92, &leaning), Verdict::NoRealDifference);
    }

    #[test]
    fn chances_add_up_and_more_goals_never_hurt() {
        let sum = |chances: &[u16]| chances.iter().sum::<u16>();
        proptest!(ProptestConfig::with_cases(40), |(a in (1_u32..5_000).prop_flat_map(|seen| (Just(seen), 0..=seen)), b in (1_u32..5_000).prop_flat_map(|seen| (Just(seen), 0..seen)))| {
            let less = chances(&[a, b]);
            let more = chances(&[a, (b.0, b.1.saturating_add(1))]);
            prop_assert!((9_999..=10_001).contains(&sum(&less)));
            prop_assert!(more[1].saturating_add(1) >= less[1]);
        });
    }
}
