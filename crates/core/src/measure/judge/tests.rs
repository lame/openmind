use super::super::AmountOf;
use super::*;

fn clicked(more_is_better: bool) -> Measure {
    Measure {
        counting: Counting::Happened {
            event: "click".to_owned(),
        },
        more_is_better,
        hours: 24,
    }
}

fn spent(percentile: Option<u8>, nothing_is_zero: bool) -> Measure {
    Measure {
        counting: Counting::Amount {
            event: "sale".to_owned(),
            of: AmountOf::Total,
            nothing_is_zero,
            percentile,
        },
        more_is_better: true,
        hours: 24,
    }
}

fn arm(variation: &str, seen: u32, values: &[(i64, u32)]) -> Arm {
    Arm {
        variation: variation.to_owned(),
        seen,
        values: values
            .iter()
            .map(|&(value, visitors)| Had {
                value,
                before: 0,
                visitors,
            })
            .collect(),
    }
}

fn judging(method: Method) -> Judging {
    Judging {
        method,
        sure_at_bps: 9_500,
        correction: Correction::None,
        uses_before: false,
    }
}

fn one(measure: &Measure, arms: &[Arm], judging: Judging) -> Judged {
    let measured = Measured { measure, arms };
    compare(&[measured], "off", judging, 2).remove(0)
}

const FIXED: f64 = 0.035_377_1;
const OFF_BY: f64 = 0.014_258_4;

fn is_near(found: f64, wanted: f64) -> bool {
    (found - wanted).abs() < 1e-4
}

/// Worked out apart from this code.
#[test]
fn a_fixed_test_agrees_with_the_exact_answer() {
    let arms = [
        arm("off", 1_000, &[(1, 100)]),
        arm("on", 1_000, &[(1, 130)]),
    ];
    let judged = one(&clicked(true), &arms, judging(Method::Fixed));
    let versus = &judged.versus[0];
    assert!(is_near(versus.difference, 0.03));
    assert!(is_near(versus.lift.unwrap(), 0.3));
    assert!(is_near(versus.by_chance.unwrap(), FIXED), "{versus:?}");
    assert!(is_near(versus.low, 0.03 - 1.959_964 * OFF_BY));
    assert!(is_near(versus.high, 0.03 + 1.959_964 * OFF_BY));
    assert!(versus.is_better && !versus.is_worse);
    assert!(versus.better_bps.abs_diff(9_822) <= 1);
    // Someone who looks every day has to see more before they may say so.
    let judged = one(&clicked(true), &arms, judging(Method::Sequential));
    let versus = &judged.versus[0];
    assert!(versus.by_chance.unwrap() > 0.05 && !versus.is_better);
    assert!(versus.low < 0.0 && versus.high > 0.06);
}

#[test]
fn less_can_be_better() {
    let arms = [
        arm("off", 1_000, &[(1, 100)]),
        arm("on", 1_000, &[(1, 150)]),
    ];
    for method in [Method::Chances, Method::Fixed, Method::Sequential] {
        let judged = one(&clicked(false), &arms, judging(method));
        assert!(judged.versus[0].is_worse, "{method:?}");
        assert!(judged.versus[0].better_bps < 100);
        assert!(judged.readings[0].best_bps > Some(9_900));
        assert!(one(&clicked(true), &arms, judging(method)).versus[0].is_better);
    }
}

#[test]
fn amounts_count_those_who_spent_nothing_or_leave_them_out() {
    let arms = [
        arm("off", 100, &[(1_000, 5), (3_000, 5)]),
        arm("on", 100, &[(2_000, 10)]),
    ];
    let judged = one(&spent(None, true), &arms, judging(Method::Chances));
    assert_eq!(judged.readings[0].value, Some(200.0));
    assert_eq!(judged.readings[0].counted, 100);
    let judged = one(&spent(None, false), &arms, judging(Method::Chances));
    assert_eq!(judged.readings[1].value, Some(2_000.0));
    assert_eq!(judged.readings[1].counted, 10);
    assert!(judged.versus[0].better_bps.abs_diff(5_000) <= 1);
}

#[test]
fn a_percentile_is_the_value_most_stay_under() {
    let slow: Vec<_> = (1..=1_000).map(|value| (value, 1)).collect();
    let fast: Vec<_> = (1..=1_000).map(|value| (value / 2, 1)).collect();
    let arms = [arm("off", 1_000, &slow), arm("on", 1_000, &fast)];
    let judged = one(&spent(Some(95), false), &arms, judging(Method::Fixed));
    assert_eq!(judged.readings[0].value, Some(950.0));
    assert_eq!(judged.readings[1].value, Some(475.0));
    let versus = &judged.versus[0];
    assert!(versus.is_worse && versus.low < -475.0 && versus.high > -510.0);
}

#[test]
fn nothing_is_made_up_where_nothing_is_known() {
    let few = [arm("off", 1, &[]), arm("on", 0, &[])];
    let judged = one(&clicked(true), &few, judging(Method::Fixed));
    assert_eq!(judged.readings[0].value, None);
    assert_eq!(judged.versus, []);
    // Nobody did anything: no reason to prefer one.
    let still = [arm("off", 500, &[]), arm("on", 500, &[])];
    for method in [Method::Chances, Method::Fixed, Method::Sequential] {
        let judged = one(&spent(None, true), &still, judging(method));
        let versus = &judged.versus[0];
        assert!(!versus.is_better && !versus.is_worse, "{method:?}");
        assert_eq!((versus.low, versus.high), (0.0, 0.0));
        assert_eq!(judged.readings[0].best_bps, None);
    }
    // One who spent something among many is no proof.
    let hardly = [arm("off", 500, &[]), arm("on", 500, &[(9_000, 1)])];
    let judged = one(&spent(None, true), &hardly, judging(Method::Fixed));
    assert!(!judged.versus[0].is_better);
}

#[test]
fn all_against_nobody_is_sure_and_few_are_not() {
    for (seen, is_sure) in [(40, true), (3, false)] {
        let arms = [arm("off", seen, &[]), arm("on", seen, &[(1, seen)])];
        let judged = one(&clicked(true), &arms, judging(Method::Sequential));
        assert_eq!(judged.versus[0].is_better, is_sure, "{seen}");
    }
    let still = [arm("off", 500, &[]), arm("on", 500, &[])];
    let versus = &one(&clicked(true), &still, judging(Method::Fixed)).versus[0];
    assert!(!versus.is_better && !versus.is_worse && versus.low < 0.0);
}

#[test]
fn many_comparisons_are_made_up_for() {
    let near = |all: &[f64], wanted: &[f64]| {
        all.iter()
            .zip(wanted)
            .all(|(one, other)| is_near(*one, *other))
    };
    let with = |correction| Judging {
        correction,
        ..judging(Method::Fixed)
    };
    let chances = [0.01, 0.04, 0.02, 0.5];
    let (all, unsure) = corrected(&chances, with(Correction::Bonferroni));
    assert!(near(&all, &[0.04, 0.16, 0.08, 1.0]) && is_near(unsure, 0.0125));
    let (all, unsure) = corrected(&chances, with(Correction::BenjaminiHochberg));
    assert!(near(&all, &[0.04, 0.053_333, 0.04, 0.5]), "{all:?}");
    assert!(is_near(unsure, 0.025));
}

#[test]
fn shares_that_came_out_wrong_are_found() {
    let half = Bps::new(5_000).unwrap();
    assert!(shares_fit(&[(5_000, half), (5_050, half)]) > 0.5);
    assert!(shares_fit(&[(5_000, half), (5_500, half)]) < 0.001);
    let tenth = Bps::new(1_000).unwrap();
    let rest = Bps::new(9_000).unwrap();
    assert!(shares_fit(&[(100, tenth), (900, rest)]) > 0.99);
    assert!((shares_fit(&[(0, half), (0, half)]) - 1.0).abs() < f64::EPSILON);
}

/// Two variations that are the same, looked at 40 times each. Whoever stops at the first good
/// moment must still be wrong in no more than one of twenty.
#[test]
fn a_sequential_test_can_be_looked_at_every_day() {
    let mut state = 7_u64;
    let mut draw = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % 10
    };
    let mut wrong = [0_u32; 2];
    for _ in 0..200 {
        let mut goals = [0_u32; 2];
        let mut found = [false; 2];
        for look in 1..=40_u32 {
            for goals in &mut goals {
                *goals += (0..50).map(|_| u32::from(draw() < 3)).sum::<u32>();
            }
            let arms = [
                arm("off", look * 50, &[(1, goals[0])]),
                arm("on", look * 50, &[(1, goals[1])]),
            ];
            let measure = clicked(true);
            let measured = Measured {
                measure: &measure,
                arms: &arms,
            };
            let known = known_of(&measured, false);
            for (found, method) in found.iter_mut().zip([Method::Sequential, Method::Fixed]) {
                let raw = against(0, &measured, &known, "off", judging(method));
                *found |= raw[0].by_chance < 0.05;
            }
        }
        for (wrong, found) in wrong.iter_mut().zip(found) {
            *wrong += u32::from(found);
        }
    }
    assert!(wrong[0] <= 10, "sequential: {wrong:?} of 200");
    assert!(wrong[1] > 20, "and a fixed one can't: {wrong:?} of 200");
}

/// Two or three who paid the same are no proof, however many came.
#[test]
fn a_few_buyers_do_not_decide() {
    let arms = [
        arm("off", 2_000, &[(2_000, 1), (2_010, 1)]),
        arm("on", 2_000, &[(1_500, 3)]),
    ];
    let spent = spent(None, false);
    let measured = Measured {
        measure: &spent,
        arms: &arms,
    };
    for method in [Method::Chances, Method::Fixed, Method::Sequential] {
        let found = |least| compare(&[measured], "off", judging(method), least).remove(0);
        assert!(found(2).versus[0].is_worse, "{method:?}");
        assert!(!found(20).versus[0].is_worse, "{method:?}");
    }
}

#[test]
fn a_percentile_needs_values_above_it() {
    let values: Vec<_> = (1..=70).map(|value| (value, 1)).collect();
    let arms = [arm("off", 70, &values), arm("on", 70, &values)];
    let of = |percentile| {
        let spent = spent(Some(percentile), false);
        one(&spent, &arms, judging(Method::Fixed))
    };
    assert_eq!(of(50).readings[0].value, Some(35.0));
    assert_eq!((of(95).readings[0].value, of(95).versus.len()), (None, 0));
}

/// Right shares, looked at after each visitor of 200 tests.
#[test]
fn shares_can_be_looked_at_all_the_time() {
    let half = Bps::new(5_000).unwrap();
    let mut state = 11_u64;
    let mut wrong = 0;
    for _ in 0..200 {
        let mut seen = [0_u32; 2];
        let mut least = 1.0_f64;
        for _ in 0..2_000 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            seen[usize::from((state >> 40).is_multiple_of(2))] += 1;
            least = least.min(shares_fit(&[(seen[0], half), (seen[1], half)]));
        }
        wrong += u32::from(least < 0.05);
    }
    assert!(wrong <= 10, "{wrong} of 200");
}

/// Regulars spend about what they always did. What they spent before explains most of the noise.
#[test]
fn what_people_did_before_takes_noise_away() {
    let had = |more: i64, low: u32| {
        let regulars = (0..100_i64).map(move |number| Had {
            value: number * 100 + more + (number % 7) * 10,
            before: number * 100,
            visitors: if number < 50 { low } else { 10 - low },
        });
        regulars.collect::<Vec<_>>()
    };
    // By chance, those who spend little saw the new one more often.
    let arms = [("off", had(0, 4)), ("on", had(200, 6))];
    let arms = arms.map(|(variation, values)| Arm {
        variation: variation.to_owned(),
        seen: 500,
        values,
    });
    let mut spent = spent(None, true);
    let found = |spent: &Measure, uses_before| {
        let judging = Judging {
            uses_before,
            ..judging(Method::Fixed)
        };
        one(spent, &arms, judging).versus[0].clone()
    };
    assert!(found(&spent, true).difference < -500.0, "only of our own");
    spent.counting = Counting::Amount {
        event: super::super::ORDER_PAID.to_owned(),
        of: AmountOf::Total,
        nothing_is_zero: true,
        percentile: None,
    };
    assert!(found(&spent, false).difference < -500.0);
    let versus = found(&spent, true);
    assert!((versus.difference - 200.0).abs() < 5.0, "{versus:?}");
    assert!(versus.is_better && versus.high - versus.low < 20.0);
}
