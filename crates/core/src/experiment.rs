//! A/B tests: who sees which version, how long a test takes, and what its counts say.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{ExperimentVersion, Id};
use crate::split::Bps;

mod judge;

pub use judge::judge;
pub(crate) use judge::{Belief, Beliefs};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentState {
    Draft,
    Running,
    Paused,
    Decided,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExperimentStep {
    /// Also goes on after a pause.
    Start,
    Pause,
    Decide,
    Cancel,
}

impl ExperimentState {
    pub fn is_going_on(self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }

    /// `None` when the step does not fit. What has ended stays ended.
    pub fn after(self, step: ExperimentStep) -> Option<Self> {
        match (self, step) {
            (Self::Draft | Self::Paused, ExperimentStep::Start) => Some(Self::Running),
            (Self::Running, ExperimentStep::Pause) => Some(Self::Paused),
            (Self::Running | Self::Paused, ExperimentStep::Decide) => Some(Self::Decided),
            (Self::Draft | Self::Running | Self::Paused, ExperimentStep::Cancel) => {
                Some(Self::Cancelled)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionFacts {
    pub id: Id<ExperimentVersion>,
    /// What is there today, and the answer to every problem.
    pub is_present: bool,
    pub share: Bps,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestFacts {
    pub state: ExperimentState,
    pub versions: Vec<VersionFacts>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assignment {
    In {
        version: Id<ExperimentVersion>,
    },
    /// Sees this version, and is not counted.
    Out {
        shows: Id<ExperimentVersion>,
        why: OutReason,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutReason {
    NotRunning,
    /// The shares leave some visitors out of the test.
    NotDrawn,
}

/// Where a visitor stands in the draw of one test: from 0 to 9,999, always the same for the same
/// keyed hash of test and visitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw(u16);

impl Draw {
    pub fn of(hash: [u8; 32]) -> Self {
        let number = hash
            .iter()
            .take(8)
            .fold(0_u64, |number, byte| (number << 8) | u64::from(*byte));
        let place = number.checked_rem(u64::from(Bps::WHOLE.get()));
        Self(place.and_then(|place| place.try_into().ok()).unwrap_or(0))
    }

    /// Whether it falls in the first part of this size.
    pub fn is_below(self, end: u16) -> bool {
        self.0 < end
    }
}

/// What a visitor sees. A stored answer wins over a new draw, so nobody sees the page change when
/// the shares move. `None` only for a test without a present version, which cannot be saved.
pub fn assign(
    test: &TestFacts,
    draw: Draw,
    stored: Option<&Id<ExperimentVersion>>,
) -> Option<Assignment> {
    let out = |why| {
        let present = test.versions.iter().find(|version| version.is_present)?;
        Some(Assignment::Out {
            shows: present.id.clone(),
            why,
        })
    };
    if test.state != ExperimentState::Running {
        return out(OutReason::NotRunning);
    }
    let before = test
        .versions
        .iter()
        .find(|version| Some(&version.id) == stored);
    match before.or_else(|| drawn(&test.versions, draw)) {
        Some(version) => Some(Assignment::In {
            version: version.id.clone(),
        }),
        None => out(OutReason::NotDrawn),
    }
}

fn drawn(versions: &[VersionFacts], draw: Draw) -> Option<&VersionFacts> {
    let mut end = 0_u16;
    versions.iter().find(|version| {
        end = end.saturating_add(version.share.get());
        draw.is_below(end)
    })
}

/// Why a set of versions is no test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotATest {
    FewerThanTwo,
    /// More would never find enough visitors in a studio.
    TooMany,
    /// Exactly one must be what is there today.
    OnePresent,
    /// Every version needs visitors, or nothing can be said about it.
    ShareTooSmall,
    SharesOverWhole,
}

pub const MOST_VERSIONS: usize = 4;
/// Also when the shares move to the better version: each keeps this much.
pub const LEAST_SHARE: u16 = 1_000;

pub fn check_versions(versions: &[(bool, Bps)]) -> Result<(), NotATest> {
    let present = versions
        .iter()
        .filter(|(is_present, _)| *is_present)
        .count();
    let sum: u32 = versions
        .iter()
        .map(|(_, share)| u32::from(share.get()))
        .sum();
    let too_small = versions.iter().any(|(_, share)| share.get() < LEAST_SHARE);
    let checks = [
        (versions.len() < 2, NotATest::FewerThanTwo),
        (versions.len() > MOST_VERSIONS, NotATest::TooMany),
        (present != 1, NotATest::OnePresent),
        (too_small, NotATest::ShareTooSmall),
        (sum > u32::from(Bps::WHOLE.get()), NotATest::SharesOverWhole),
    ];
    match checks.into_iter().find(|(is_wrong, _)| *is_wrong) {
        Some((_, why)) => Err(why),
        None => Ok(()),
    }
}

/// When a test may say something, and when it has said enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExperimentRules {
    /// Visitors who saw each version.
    pub smallest_sample: u32,
    /// Two full weeks, because studios have weekly rhythms.
    pub least_days: u16,
    /// After this, no winner means no difference worth more waiting.
    pub most_days: u16,
    /// How likely a version must be the best to be called the winner.
    pub sure_at_bps: u16,
    /// A part of the goal rate. If picking the version in front would cost less than this on
    /// average, the versions are as good as each other.
    pub small_loss_bps: u16,
}

impl Default for ExperimentRules {
    fn default() -> Self {
        Self {
            smallest_sample: 100,
            least_days: 14,
            most_days: 92,
            sure_at_bps: 9_500,
            small_loss_bps: 200,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionCounts {
    pub version: Id<ExperimentVersion>,
    pub seen: u32,
    /// Of those who saw it, how many reached the goal in time.
    pub goals: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chance {
    pub version: Id<ExperimentVersion>,
    /// That this version is the best of all.
    pub best: Bps,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    TooEarly {
        /// Over all versions together.
        more_visitors_needed: u32,
        more_days_needed: u16,
    },
    Leaning {
        chances: Vec<Chance>,
    },
    Winner {
        chance: Chance,
    },
    NoRealDifference,
}

/// How many visitors each version needs to show a change of `lift` in the goal rate. By the usual
/// rule of thumb: 16 times the spread over the squared change, which finds a real change in four of
/// five tests. `None` when it can never be shown.
pub fn visitors_needed(rate: Bps, lift: Bps) -> Option<u64> {
    let (rate, lift) = (u64::from(rate.get()), u64::from(lift.get()));
    let whole = u64::from(Bps::WHOLE.get());
    whole
        .saturating_sub(rate)
        .saturating_mul(16)
        .saturating_mul(whole)
        .saturating_mul(whole)
        .checked_div(rate.saturating_mul(lift).saturating_mul(lift))
        .map(|visitors| visitors.max(1))
}

/// What a studio knows before a test, to say how long it will take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outlook {
    /// To the tested part of the site, whether they are in the test or not.
    pub visitors_a_week: u32,
    /// How many of them reach the goal today.
    pub rate: Bps,
    /// The part of the visitors who see the version that is shown least.
    pub least_share: Bps,
}

/// How many days a test runs until the version that is shown least had visitors enough to show a
/// change of `lift`. Never less than the rules ask for. `None` when it can never be shown.
pub fn days_needed(outlook: Outlook, lift: Bps, rules: &ExperimentRules) -> Option<u32> {
    let visitors = visitors_needed(outlook.rate, lift)?.max(rules.smallest_sample.into());
    let a_week = u64::from(outlook.visitors_a_week);
    let a_week = a_week.saturating_mul(outlook.least_share.get().into());
    let days = visitors
        .saturating_mul(7)
        .saturating_mul(Bps::WHOLE.get().into());
    let days = days
        .saturating_add(a_week.checked_sub(1)?)
        .checked_div(a_week)?;
    let days = u32::try_from(days).unwrap_or(u32::MAX);
    Some(days.max(rules.least_days.into()))
}

/// The shares for the next day when they move to the better version: each keeps the least share,
/// and the rest goes by the chance of being the best. What rounding leaves goes to the front one.
/// Together they stay as large as `whole`, so nobody comes into the test who was left out of it.
pub fn moved_shares(chances: &[Chance], whole: Bps) -> Vec<(Id<ExperimentVersion>, Bps)> {
    let whole = u32::from(whole.get());
    let floor = u32::from(LEAST_SHARE);
    let count = u32::try_from(chances.len()).unwrap_or(u32::MAX);
    let free = whole.saturating_sub(floor.saturating_mul(count));
    let part = |chance: &Chance| {
        let own = free.saturating_mul(u32::from(chance.best.get())) / 10_000;
        floor.saturating_add(own)
    };
    let left = whole.saturating_sub(chances.iter().map(part).sum());
    let front = chances.iter().max_by_key(|chance| chance.best);
    let share = |chance: &Chance| {
        let extra = if Some(chance) == front { left } else { 0 };
        let share = part(chance).saturating_add(extra);
        let share = u16::try_from(share).ok().and_then(|bps| Bps::new(bps).ok());
        (chance.version.clone(), share.unwrap_or(Bps::WHOLE))
    };
    chances.iter().map(share).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{Purpose, RootKey};

    fn bps(share: u16) -> Bps {
        Bps::new(share).unwrap()
    }

    fn test(state: ExperimentState, shares: &[u16]) -> TestFacts {
        let versions = (1_u8..).zip(shares).map(|(number, share)| VersionFacts {
            id: Id::example(number),
            is_present: number == 1,
            share: bps(*share),
        });
        TestFacts {
            state,
            versions: versions.collect(),
        }
    }

    fn shown(test: &TestFacts, draw: u16) -> Assignment {
        assign(test, Draw(draw), None).unwrap()
    }

    fn sees(number: u8) -> Assignment {
        Assignment::In {
            version: Id::example(number),
        }
    }

    #[test]
    fn what_has_ended_stays_ended() {
        use ExperimentState::{Cancelled, Decided, Draft, Paused, Running};
        use ExperimentStep::{Cancel, Decide, Pause, Start};
        let fits = [
            (Draft, vec![(Start, Running), (Cancel, Cancelled)]),
            (
                Running,
                vec![(Pause, Paused), (Decide, Decided), (Cancel, Cancelled)],
            ),
            (
                Paused,
                vec![(Start, Running), (Decide, Decided), (Cancel, Cancelled)],
            ),
            (Decided, vec![]),
            (Cancelled, vec![]),
        ];
        for (state, steps) in fits {
            for step in [Start, Pause, Decide, Cancel] {
                let wanted = steps.iter().find(|(fits, _)| *fits == step);
                assert_eq!(state.after(step), wanted.map(|(_, to)| *to));
            }
        }
    }

    #[test]
    fn a_draw_falls_in_the_shares() {
        let test = test(ExperimentState::Running, &[5_000, 3_000]);
        let out = Assignment::Out {
            shows: Id::example(1),
            why: OutReason::NotDrawn,
        };
        for (draw, wanted) in [
            (0, sees(1)),
            (4_999, sees(1)),
            (5_000, sees(2)),
            (7_999, sees(2)),
            (8_000, out.clone()),
            (9_999, out),
        ] {
            assert_eq!(shown(&test, draw), wanted, "{draw}");
        }
    }

    #[test]
    fn what_someone_saw_stays_when_the_shares_move() {
        let moved = test(ExperimentState::Running, &[9_000, 1_000]);
        let before = Id::example(2);
        assert_eq!(assign(&moved, Draw(0), Some(&before)), Some(sees(2)));
        // A version of another test says nothing.
        let other = Id::example(9);
        assert_eq!(assign(&moved, Draw(0), Some(&other)), Some(sees(1)));
    }

    #[test]
    fn a_test_that_does_not_run_shows_what_is_there_today() {
        for state in [
            ExperimentState::Draft,
            ExperimentState::Paused,
            ExperimentState::Decided,
            ExperimentState::Cancelled,
        ] {
            let still = test(state, &[1_000, 9_000]);
            let present = Assignment::Out {
                shows: Id::example(1),
                why: OutReason::NotRunning,
            };
            let stored = Id::example(2);
            assert_eq!(assign(&still, Draw(5_000), Some(&stored)), Some(present));
        }
    }

    #[test]
    fn draws_of_many_visitors_fill_the_shares_evenly() {
        let root = RootKey::read(&"A".repeat(43)).unwrap();
        let test = test(ExperimentState::Running, &[5_000, 5_000]);
        let first = (0..10_000)
            .filter(|visitor| {
                let hash = root.mark(Purpose::ExperimentDraw, &format!("exp_1:{visitor}"));
                assign(&test, Draw::of(hash), None) == Some(sees(1))
            })
            .count();
        assert!((4_800..=5_200).contains(&first), "{first}");
    }

    #[test]
    fn a_set_of_versions_must_make_a_test() {
        let check = |versions: &[(bool, u16)]| {
            let versions: Vec<_> = versions
                .iter()
                .map(|(is_present, share)| (*is_present, bps(*share)))
                .collect();
            check_versions(&versions)
        };
        assert_eq!(check(&[(true, 5_000), (false, 5_000)]), Ok(()));
        assert_eq!(check(&[(true, 1_000), (false, 1_000)]), Ok(()));
        for (versions, why) in [
            (vec![(true, 10_000)], NotATest::FewerThanTwo),
            (vec![(true, 2_000); 5], NotATest::TooMany),
            (vec![(false, 5_000); 2], NotATest::OnePresent),
            (vec![(true, 5_000); 2], NotATest::OnePresent),
            (vec![(true, 9_001), (false, 999)], NotATest::ShareTooSmall),
            (
                vec![(true, 5_000), (false, 5_001)],
                NotATest::SharesOverWhole,
            ),
        ] {
            assert_eq!(check(&versions), Err(why), "{versions:?}");
        }
    }

    #[test]
    fn a_rare_goal_or_a_small_change_needs_many_visitors() {
        // One in ten books, and we hope for a fifth more.
        assert_eq!(visitors_needed(bps(1_000), bps(2_000)), Some(3_600));
        assert_eq!(visitors_needed(bps(100), bps(2_000)), Some(39_600));
        assert_eq!(visitors_needed(bps(1_000), bps(1_000)), Some(14_400));
        assert_eq!(visitors_needed(bps(0), bps(2_000)), None);
        assert_eq!(visitors_needed(bps(1_000), bps(0)), None);
    }

    #[test]
    fn a_test_takes_longer_with_few_visitors_or_a_small_share() {
        let days = |visitors_a_week, rate, least_share| {
            let outlook = Outlook {
                visitors_a_week,
                rate: bps(rate),
                least_share: bps(least_share),
            };
            days_needed(outlook, bps(2_000), &ExperimentRules::default())
        };
        // 3,600 for each of two versions, at 500 a week for each.
        assert_eq!(days(1_000, 1_000, 5_000), Some(51));
        assert_eq!(days(1_000, 1_000, 1_000), Some(252));
        assert_eq!(
            days(7_200, 1_000, 5_000),
            Some(14),
            "never less than two weeks"
        );
        assert_eq!(
            days(70, 10_000, 5_000),
            Some(20),
            "never fewer than the least sample"
        );
        assert_eq!(days(0, 1_000, 5_000), None);
        assert_eq!(days(1_000, 0, 5_000), None);
    }

    #[test]
    fn moved_shares_keep_the_least_and_add_up() {
        let chances = |best: &[u16]| -> Vec<Chance> {
            let numbered = (1_u8..).zip(best);
            numbered
                .map(|(number, best)| Chance {
                    version: Id::example(number),
                    best: bps(*best),
                })
                .collect()
        };
        let moved = |best: &[u16]| -> Vec<u16> {
            let shares = moved_shares(&chances(best), Bps::WHOLE);
            shares.into_iter().map(|(_, share)| share.get()).collect()
        };
        assert_eq!(moved(&[10_000, 0]), [9_000, 1_000]);
        assert_eq!(moved(&[5_000, 5_000]), [5_000, 5_000]);
        assert_eq!(moved(&[3_333, 3_333, 3_334]), [3_333, 3_333, 3_334]);
        assert_eq!(moved(&[9_999, 1]).iter().sum::<u16>(), 10_000);
        let some = moved_shares(&chances(&[2_500, 7_500]), bps(3_000));
        let some: Vec<_> = some.into_iter().map(|(_, share)| share.get()).collect();
        assert_eq!(some, [1_250, 1_750], "most visitors stay out of this test");
    }
}
