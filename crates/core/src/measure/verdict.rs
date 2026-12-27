//! What a test says in the end, in one word.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Judged, Method, Versus};

/// Shares this unlikely mean that something counts wrong.
const SHARES_ARE_WRONG: f64 = 0.001;

/// What must be there before anything is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    /// Of each variation.
    pub visitors: u32,
    pub days: u16,
}

/// What came in until now.
#[derive(Clone, Copy, Debug)]
pub struct Watched<'a> {
    pub seen: &'a [u32],
    pub days: u16,
    /// From `shares_fit`.
    pub shares_fit: f64,
    /// The first one decides. The others must not get worse.
    pub judged: &'a [Judged],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Says {
    TooEarly {
        /// Over all variations together.
        more_visitors_needed: u32,
        /// Always 0 for `sequential`, which may be looked at any day.
        more_days_needed: u16,
    },
    /// The numbers of visitors are not as the shares say. Something counts wrong, so the rest means
    /// nothing.
    SharesWrong,
    /// Better on the first measure, and worse on none.
    Better {
        variation: String,
    },
    /// Better on the first measure, but worse on another one.
    Mixed {
        variation: String,
    },
    /// Every other variation is worse than what is there today.
    PresentIsBest,
    NothingSure,
}

/// How many are missing before anything can be said. Where the first measure leaves some out, such
/// as those who bought nothing, so many must be left.
fn missing(watched: &Watched<'_>, least: Thresholds) -> (u32, u16) {
    let main = watched.judged.first();
    let counted = |place: usize| {
        let reading = main.and_then(|main| main.readings.get(place));
        reading.map_or(u32::MAX, |reading| reading.counted)
    };
    let visitors = watched.seen.iter().enumerate();
    let visitors = visitors.map(|(place, seen)| {
        let counted = counted(place).min(*seen);
        least.visitors.saturating_sub(counted)
    });
    (
        visitors.fold(0, u32::saturating_add),
        least.days.saturating_sub(watched.days),
    )
}

pub fn says(watched: &Watched<'_>, method: Method, least: Thresholds) -> Says {
    if watched.shares_fit < SHARES_ARE_WRONG {
        return Says::SharesWrong;
    }
    let least = match method {
        Method::Sequential => Thresholds { days: 0, ..least },
        Method::Chances | Method::Fixed => least,
    };
    let (more_visitors_needed, more_days_needed) = missing(watched, least);
    if more_visitors_needed > 0 || more_days_needed > 0 {
        return Says::TooEarly {
            more_visitors_needed,
            more_days_needed,
        };
    }
    let Some((main, others)) = watched.judged.split_first() else {
        return Says::NothingSure;
    };
    let better = main.versus.iter().filter(|versus| versus.is_better);
    let front = better.max_by_key(|versus| best(main, versus));
    match front {
        Some(front) if is_worse_in(others, &front.variation) => Says::Mixed {
            variation: front.variation.clone(),
        },
        Some(front) => Says::Better {
            variation: front.variation.clone(),
        },
        None if !main.versus.is_empty() && main.versus.iter().all(|versus| versus.is_worse) => {
            Says::PresentIsBest
        }
        None => Says::NothingSure,
    }
}

fn best(main: &Judged, versus: &Versus) -> Option<u16> {
    let mut readings = main.readings.iter();
    let reading = readings.find(|reading| reading.variation == versus.variation);
    reading.and_then(|reading| reading.best_bps)
}

fn is_worse_in(judged: &[Judged], variation: &str) -> bool {
    let mut all = judged.iter().flat_map(|judged| &judged.versus);
    all.any(|versus| versus.variation == variation && versus.is_worse)
}

/// The place of the first measure that got worse with a new variation. The days do not matter,
/// because harm is stopped as soon as it shows. Each measure was judged only with enough visitors.
pub fn went_worse(watched: &Watched<'_>) -> Option<usize> {
    if watched.shares_fit < SHARES_ARE_WRONG {
        return None;
    }
    let mut judged = watched.judged.iter();
    judged.position(|judged| judged.versus.iter().any(|versus| versus.is_worse))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Reading;

    /// Each variation with whether it is better (1), worse (-1) or neither.
    fn judged(all: &[(&str, i8, u16)]) -> Judged {
        let readings = all.iter().map(|(variation, _, best)| Reading {
            variation: (*variation).to_owned(),
            counted: 100,
            value: Some(1.0),
            best_bps: Some(*best),
        });
        let versus = all.iter().map(|(variation, way, _)| Versus {
            variation: (*variation).to_owned(),
            difference: 0.0,
            low: 0.0,
            high: 0.0,
            lift: None,
            better_bps: 5_000,
            by_chance: None,
            is_better: *way > 0,
            is_worse: *way < 0,
        });
        Judged {
            readings: readings.collect(),
            versus: versus.collect(),
        }
    }

    const LEAST: Thresholds = Thresholds {
        visitors: 100,
        days: 14,
    };

    fn watched(judged: &[Judged]) -> Watched<'_> {
        Watched {
            seen: &[100, 100, 100],
            days: 14,
            shares_fit: 0.5,
            judged,
        }
    }

    #[test]
    fn the_first_measure_decides_and_the_others_must_not_get_worse() {
        let say = |all: &[Judged]| says(&watched(all), Method::Chances, LEAST);
        let main = judged(&[("a", 1, 3_000), ("b", 1, 7_000)]);
        let b = || "b".to_owned();
        assert_eq!(
            say(std::slice::from_ref(&main)),
            Says::Better { variation: b() }
        );
        let worse = judged(&[("a", 0, 0), ("b", -1, 0)]);
        assert_eq!(say(&[main, worse]), Says::Mixed { variation: b() });
        let all_worse = judged(&[("a", -1, 0), ("b", -1, 0)]);
        assert_eq!(say(&[all_worse]), Says::PresentIsBest);
        let one_worse = judged(&[("a", -1, 0), ("b", 0, 0)]);
        assert_eq!(say(&[one_worse]), Says::NothingSure);
        assert_eq!(say(&[]), Says::NothingSure);
        assert_eq!(say(&[Judged::default()]), Says::NothingSure);
    }

    #[test]
    fn nothing_is_said_too_early_or_with_wrong_shares() {
        let all = [judged(&[("a", 1, 9_000)])];
        let early = Watched {
            days: 10,
            ..watched(&all)
        };
        let too_early = |more_visitors_needed, more_days_needed| Says::TooEarly {
            more_visitors_needed,
            more_days_needed,
        };
        assert_eq!(says(&early, Method::Fixed, LEAST), too_early(0, 4));
        let a = "a".to_owned();
        let better = Says::Better { variation: a };
        assert_eq!(says(&early, Method::Sequential, LEAST), better);
        let few = Watched {
            seen: &[40, 100],
            ..watched(&all)
        };
        assert_eq!(says(&few, Method::Sequential, LEAST), too_early(60, 0));
        let mut buyers = judged(&[("a", 1, 9_000), ("b", 0, 0)]);
        buyers.readings[1].counted = 3;
        let few_buyers = [buyers];
        let few_buyers = watched(&few_buyers);
        assert_eq!(
            says(&few_buyers, Method::Sequential, LEAST),
            too_early(97, 0)
        );
        let uneven = Watched {
            shares_fit: 0.0001,
            ..watched(&all)
        };
        assert_eq!(says(&uneven, Method::Fixed, LEAST), Says::SharesWrong);
    }

    #[test]
    fn harm_shows_before_the_days_are_over() {
        let all = [
            judged(&[("a", 1, 9_000)]),
            judged(&[("a", 0, 0)]),
            judged(&[("a", -1, 0)]),
        ];
        let early = Watched {
            days: 0,
            ..watched(&all)
        };
        assert_eq!(went_worse(&early), Some(2));
        let uneven = Watched {
            shares_fit: 0.0001,
            ..early
        };
        assert_eq!(went_worse(&uneven), None);
    }
}
