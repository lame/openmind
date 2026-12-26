//! What a test on a flag measures: how the events of one visitor become one number, and what the
//! numbers of all visitors say.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::slug::Slug;

mod judge;
mod numbers;
mod verdict;

pub use judge::{
    Arm, Correction, Had, Judged, Judging, Measured, Method, Reading, Versus, compare, shares_fit,
};
pub use verdict::{Says, Thresholds, Watched, says, went_worse};

/// A paid order, with its amount after discounts and before tax, in cents. Only Openmind says it.
pub const ORDER_PAID: &str = "order-paid";
/// A place in a class or a private session was booked. Only Openmind says it.
pub const CLASS_BOOKED: &str = "class-booked";

const OWN_EVENTS: [&str; 2] = [ORDER_PAID, CLASS_BOOKED];
const MOST_STEPS: usize = 10;
/// Ninety days.
const MOST_HOURS: u32 = 2_160;
/// Of one event. A page can send anything.
pub const LARGEST_AMOUNT: i64 = 1_000_000_000;
/// Of one visitor.
const LARGEST_TOTAL: i64 = 1_000 * LARGEST_AMOUNT;

/// Whether only Openmind itself says when it happens, so that no page can make it up.
pub fn is_own_event(event: &str) -> bool {
    OWN_EVENTS.contains(&event)
}

/// What is counted of each visitor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(rename = "MetricCounting")]
pub enum Counting {
    /// Whether it happened at all.
    Happened { event: String },
    /// How many times it happened.
    HowOften { event: String },
    /// The numbers that came with it, such as money in cents or milliseconds.
    Amount {
        event: String,
        of: AmountOf,
        /// Whether a visitor without the event counts as 0. Otherwise they are left out.
        nothing_is_zero: bool,
        /// Instead of the average of all visitors, the value that this part of them stays under,
        /// from 1 to 99. For how long something takes, 95 is usual.
        #[serde(default)]
        percentile: Option<u8>,
    },
    /// Whether all of these happened, one after the other.
    Steps { events: Vec<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AmountOf {
    /// All of one visitor added up.
    Total,
    /// The average of one visitor.
    Average,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "MetricMeasure")]
pub struct Measure {
    pub counting: Counting,
    pub more_is_better: bool,
    /// How long after they first saw what is tested an event still counts.
    #[schemars(range(min = 1, max = 2160))]
    pub hours: u32,
}

/// What one visitor did so far, for one measure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub times: u32,
    pub total: i64,
}

impl Measure {
    /// The events it listens to.
    pub fn events(&self) -> &[String] {
        match &self.counting {
            Counting::Happened { event }
            | Counting::HowOften { event }
            | Counting::Amount { event, .. } => std::slice::from_ref(event),
            Counting::Steps { events } => events,
        }
    }

    /// The names of the fields that are wrong.
    pub fn check(&self) -> Vec<&'static str> {
        let events = self.events();
        let names: BTreeSet<_> = events.iter().collect();
        let is_slug = |event: &String| event.parse::<Slug>().is_ok();
        let number_fits = match &self.counting {
            Counting::Steps { .. } => (2..=MOST_STEPS).contains(&events.len()),
            Counting::Happened { .. } | Counting::HowOften { .. } | Counting::Amount { .. } => true,
        };
        let percentile_fits = match self.counting {
            Counting::Amount {
                percentile: Some(percentile),
                ..
            } => (1..=99).contains(&percentile),
            Counting::Amount { .. }
            | Counting::Happened { .. }
            | Counting::HowOften { .. }
            | Counting::Steps { .. } => true,
        };
        let checks = [
            (
                "counting.event",
                number_fits && names.len() == events.len() && events.iter().all(is_slug),
            ),
            ("counting.percentile", percentile_fits),
            ("hours", (1..=MOST_HOURS).contains(&self.hours)),
        ];
        let wrong = checks.into_iter().filter(|(_, fits)| !fits);
        wrong.map(|(field, _)| field).collect()
    }

    /// What they did with this event too. `None` when it changes nothing.
    pub fn with(&self, before: Tally, event: &str, amount: Option<i64>) -> Option<Tally> {
        let once_more = before.times.saturating_add(1);
        match &self.counting {
            Counting::Happened { event: own } => {
                (event == own && before.times == 0).then_some(Tally { times: 1, total: 0 })
            }
            Counting::HowOften { event: own } => (event == own).then_some(Tally {
                times: once_more,
                total: 0,
            }),
            Counting::Amount { event: own, .. } => {
                let amount = amount.filter(|_| event == own)?;
                let amount = amount.clamp(-LARGEST_AMOUNT, LARGEST_AMOUNT);
                Some(Tally {
                    times: once_more,
                    total: before
                        .total
                        .saturating_add(amount)
                        .clamp(-LARGEST_TOTAL, LARGEST_TOTAL),
                })
            }
            Counting::Steps { events } => {
                let next = events.get(usize::try_from(before.times).ok()?)?;
                (next == event).then_some(Tally {
                    times: once_more,
                    total: 0,
                })
            }
        }
    }

    /// The number of this visitor.
    pub fn value(&self, tally: Tally) -> i64 {
        match &self.counting {
            Counting::Happened { .. } => i64::from(tally.times > 0),
            Counting::HowOften { .. } => tally.times.into(),
            Counting::Amount { of, .. } => match of {
                AmountOf::Total => tally.total,
                AmountOf::Average => {
                    let average = tally.total.checked_div(tally.times.into());
                    average.unwrap_or(0)
                }
            },
            Counting::Steps { events } => {
                i64::from(usize::try_from(tally.times).is_ok_and(|done| done >= events.len()))
            }
        }
    }

    /// Whether it can be compared with what the same person did before: only of our own events we
    /// know that, and only an average can be made up for it.
    pub fn knows_before(&self) -> bool {
        match &self.counting {
            Counting::HowOften { event } => is_own_event(event),
            Counting::Amount {
                event,
                nothing_is_zero,
                percentile,
                ..
            } => is_own_event(event) && *nothing_is_zero && percentile.is_none(),
            Counting::Happened { .. } | Counting::Steps { .. } => false,
        }
    }

    /// Whether each visitor is a yes or a no.
    pub fn is_yes_or_no(&self) -> bool {
        matches!(
            self.counting,
            Counting::Happened { .. } | Counting::Steps { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(counting: Counting) -> Measure {
        Measure {
            counting,
            more_is_better: true,
            hours: 24,
        }
    }

    fn event(name: &str) -> String {
        name.to_owned()
    }

    fn after(measure: &Measure, events: &[(&str, Option<i64>)]) -> i64 {
        let tally = events
            .iter()
            .fold(Tally::default(), |tally, (event, amount)| {
                measure.with(tally, event, *amount).unwrap_or(tally)
            });
        measure.value(tally)
    }

    #[test]
    fn each_way_of_counting_makes_one_number_of_a_visitor() {
        let happened = measure(Counting::Happened {
            event: event("click"),
        });
        let often = measure(Counting::HowOften {
            event: event("click"),
        });
        let events = [("click", None), ("look", None), ("click", Some(5))];
        assert_eq!(after(&happened, &events), 1);
        assert_eq!(after(&happened, &[("look", None)]), 0);
        assert_eq!(after(&often, &events), 2);
        let amount = |of| {
            measure(Counting::Amount {
                event: event("sale"),
                of,
                nothing_is_zero: true,
                percentile: None,
            })
        };
        let sales = [("sale", Some(100)), ("sale", None), ("sale", Some(50))];
        assert_eq!(after(&amount(AmountOf::Total), &sales), 150);
        assert_eq!(after(&amount(AmountOf::Average), &sales), 75);
        let huge = [("sale", Some(i64::MAX))];
        assert_eq!(after(&amount(AmountOf::Total), &huge), LARGEST_AMOUNT);
    }

    #[test]
    fn steps_count_only_in_their_order() {
        let steps = measure(Counting::Steps {
            events: vec![event("look"), event("pick"), event("pay")],
        });
        let all = [("look", None), ("pick", None), ("pay", None)];
        assert_eq!(after(&steps, &all), 1);
        assert_eq!(after(&steps, &[all[2], all[0], all[1]]), 0);
        assert_eq!(after(&steps, &[all[0], all[2], all[1], all[2]]), 1);
    }

    #[test]
    fn a_measure_must_make_sense() {
        let steps = |events: &[&str]| Counting::Steps {
            events: events.iter().map(|name| event(name)).collect(),
        };
        assert_eq!(measure(steps(&["a", "b"])).check(), Vec::<&str>::new());
        for wrong in [&["a"][..], &["a", "a"], &["a", "B!"]] {
            assert_eq!(measure(steps(wrong)).check(), ["counting.event"]);
        }
        let amount = Measure {
            counting: Counting::Amount {
                event: event("sale"),
                of: AmountOf::Total,
                nothing_is_zero: true,
                percentile: Some(100),
            },
            more_is_better: true,
            hours: 0,
        };
        assert_eq!(amount.check(), ["counting.percentile", "hours"]);
    }
}
