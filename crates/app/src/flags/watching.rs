//! What a test found, and what happens by itself: a flag goes back when a measure gets worse, and
//! a test ends when what it tests was changed.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::flag_tests::{
    FlagTestFound, FlagTestState, MetricFound, WhenWorse, WhyEnded,
};
use openmind_core::flag::{FlagStep, Gradual, Rule, Serve, Setting};
use openmind_core::measure::{
    Arm, Judging, Measure, Measured, Method, Says, Thresholds, Watched, compare, says, shares_fit,
    went_worse,
};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::flag_tests::FlagTestRow;
use openmind_ports::repos::flags::SettingRow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::setting::{change, stepped};
use super::{kept, setting_of};
use crate::action::{Ask, Stop};

/// How often a test is looked at that does something by itself.
pub const LOOKED_AT: SignedDuration = SignedDuration::from_mins(5);
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// How long the marks of its visitors are kept after a test.
const KEPT_AFTER: SignedDuration = SignedDuration::from_hours(24 * 30);

/// What is tested: the split or the gradual change in one place of a setting.
pub fn serve_at<'a>(setting: &'a Setting, rule: Option<&str>) -> Option<&'a Serve> {
    let Some(id) = rule else {
        return Some(&setting.otherwise);
    };
    let mut rules = setting.rules.iter();
    rules.find(|rule| rule.id == id).map(|rule| &rule.serve)
}

/// Everything a test found until now. `None` before the start.
struct Found {
    says: Says,
    /// The place of the first metric that got worse.
    worse: Option<usize>,
    all: FlagTestFound,
}

fn days(test: &FlagTestRow, now: Timestamp) -> u16 {
    let started = test.started_at.unwrap_or(now);
    let days = now.duration_since(started).as_hours() / 24;
    u16::try_from(days).unwrap_or(u16::MAX)
}

/// The visitors of each variation that is compared, for one metric.
fn arms(
    test: &FlagTestRow,
    metric: &str,
    seen: &[u32],
    repos: &dyn Repos,
) -> Result<Vec<Arm>, DbFault> {
    let values = repos.flag_tests().values(&test.id, metric)?;
    let arms = test.compared.iter().zip(seen).map(|(share, seen)| {
        let own = values.iter().filter(|one| one.variation == share.variation);
        Arm {
            variation: share.variation.clone(),
            seen: *seen,
            values: own.map(|one| (one.value, one.visitors)).collect(),
        }
    });
    Ok(arms.collect())
}

/// The metrics of a test in its own order. The first one decides.
fn measures(test: &FlagTestRow, repos: &dyn Repos) -> Result<Vec<(String, Measure)>, DbFault> {
    let mut all = Vec::new();
    let there = repos.flag_tests().metrics()?;
    for key in &test.plan.metrics {
        let metric = there.iter().find(|metric| metric.key == *key);
        all.extend(metric.map(|metric| (key.clone(), metric.measure.clone())));
    }
    Ok(all)
}

fn look(test: &FlagTestRow, repos: &dyn Repos, now: Timestamp) -> Result<Found, DbFault> {
    let saw = repos.flag_tests().seen(&test.id)?;
    let of = |variation: &str| {
        let found = saw.iter().find(|(name, _)| name == variation);
        found.map_or(0, |(_, visitors)| *visitors)
    };
    let seen: Vec<_> = test.compared.iter().map(|one| of(&one.variation)).collect();
    let shares: Vec<_> = seen
        .iter()
        .zip(&test.compared)
        .map(|(seen, one)| (*seen, one.share))
        .collect();
    let mut all = Vec::new();
    for (key, measure) in measures(test, repos)? {
        let arms = arms(test, &key, &seen, repos)?;
        all.push((key, measure, arms));
    }
    let measured: Vec<_> = all
        .iter()
        .map(|(_, measure, arms)| Measured { measure, arms })
        .collect();
    let judged = compare(&measured, &test.plan.present, test.plan.judging);
    // Someone looks every few minutes, so only this way of judging is right about harm.
    let harm = compare(&measured, &test.plan.present, for_harm(test.plan.judging));
    let least = Thresholds {
        visitors: test.plan.visitors,
        days: test.plan.days,
    };
    let watched = Watched {
        seen: &seen,
        days: days(test, now),
        shares_fit: shares_fit(&shares),
        judged: &judged,
    };
    let says = says(&watched, test.plan.judging.method, least);
    let harmed = Watched {
        judged: &harm,
        ..watched
    };
    let worse = went_worse(&harmed, least);
    let (days, shares_fit) = (watched.days, watched.shares_fit);
    let metrics = all.into_iter().zip(judged);
    let metrics = metrics.map(|((key, _, _), judged)| MetricFound {
        key,
        readings: judged.readings,
        versus: judged.versus,
    });
    Ok(Found {
        all: FlagTestFound {
            says: says.clone(),
            days,
            shares_fit,
            metrics: metrics.collect(),
            seen,
        },
        says,
        worse,
    })
}

fn for_harm(judging: Judging) -> Judging {
    Judging {
        method: Method::Sequential,
        ..judging
    }
}

pub fn found(
    test: &FlagTestRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<FlagTestFound>, DbFault> {
    match test.state {
        FlagTestState::Running => Ok(Some(look(test, repos, now)?.all)),
        FlagTestState::Draft | FlagTestState::Ended | FlagTestState::Cancelled => {
            Ok(test.found.clone())
        }
    }
}

pub fn tell(test: &FlagTestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let event = DomainEvent::FlagTestChanged {
        test: test.id.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

/// Keeps what it found, because the marks of the visitors go after a month.
pub fn end(
    test: FlagTestRow,
    why: WhyEnded,
    worse_metric: Option<String>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let found = look(&test, repos, ask.now)?.all;
    let test = FlagTestRow {
        state: FlagTestState::Ended,
        why_ended: Some(why),
        worse_metric,
        ended_at: Some(ask.now),
        found: Some(found),
        ..test
    };
    kept(repos.flag_tests().change(&test)?)?;
    Ok(tell(&test, repos, ask)?)
}

/// The same split or change, also when it was held: then it only stands still.
fn is_same(before: Option<&Serve>, now: Option<&Serve>) -> bool {
    match (before, now) {
        (Some(Serve::Gradual(before)), Some(Serve::Gradual(now))) => {
            let still = |gradual: &Gradual| Gradual {
                held_at: None,
                ..gradual.clone()
            };
            still(before) == still(now)
        }
        (before, now) => before == now,
    }
}

/// Ends the tests of what is about to change here. Their visitors would get something else.
pub fn end_changed(
    row: &SettingRow,
    new: &Setting,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for test in repos.flag_tests().running()? {
        if test.flag != row.flag || test.environment != row.environment {
            continue;
        }
        let rule = test.rule.as_deref();
        let same = is_same(serve_at(&row.setting, rule), serve_at(new, rule));
        if !same || row.setting.draw != new.draw {
            end(test, WhyEnded::FlagChanged, None, repos, ask)?;
        }
    }
    Ok(())
}

/// What a test does by itself now.
struct Move {
    why: WhyEnded,
    metric: Option<String>,
    does: Option<WhenWorse>,
}

fn next_move(test: &FlagTestRow, serve: &Serve, found: &Found, now: Timestamp) -> Option<Move> {
    if let (Some(does), Some(place)) = (test.plan.when_worse, found.worse) {
        return Some(Move {
            why: WhyEnded::GotWorse,
            metric: test.plan.metrics.get(place).cloned(),
            does: Some(does),
        });
    }
    let Serve::Gradual(gradual) = serve else {
        return None;
    };
    if test.plan.when_worse.is_some() && found.says == Says::SharesWrong {
        // Nobody can say whether it does harm, so it must not grow.
        return Some(Move {
            why: WhyEnded::SharesWrong,
            metric: None,
            does: Some(WhenWorse::Hold),
        });
    }
    gradual.is_over(now).then_some(Move {
        why: WhyEnded::Finished,
        metric: None,
        does: None,
    })
}

/// Whether a gradual change would reach everyone before enough visitors have shown that it does
/// no harm.
fn must_wait(test: &FlagTestRow, serve: &Serve, found: &Found, now: Timestamp) -> bool {
    let Serve::Gradual(gradual) = serve else {
        return false;
    };
    let is_early = matches!(
        found.says,
        Says::TooEarly { more_visitors_needed, .. } if more_visitors_needed > 0
    );
    let soon = after(now, LOOKED_AT.saturating_mul(2));
    let ends_soon = gradual.held_at.is_none() && gradual.is_over(soon);
    test.plan.when_worse.is_some() && is_early && ends_soon
}

pub fn give_everyone(rule: Option<&str>, setting: &Setting, variation: &str) -> FlagStep {
    let serve = Serve::One {
        variation: variation.to_owned(),
    };
    let mut rules = setting.rules.iter();
    let found = rules.find(|one| Some(one.id.as_str()) == rule);
    match found {
        Some(found) => FlagStep::ChangeRule {
            rule: Rule {
                serve,
                ..found.clone()
            },
        },
        None => FlagStep::SetOtherwise { serve },
    }
}

fn set(
    row: &SettingRow,
    test: &FlagTestRow,
    does: WhenWorse,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let rule = test.rule.as_deref();
    let (step, note) = match does {
        WhenWorse::GoBack => (
            give_everyone(rule, &row.setting, &test.plan.present),
            format!("{}: went back, because a measure got worse", test.plan.name),
        ),
        WhenWorse::Hold => (
            FlagStep::Hold {
                rule_id: test.rule.clone(),
            },
            format!("{}: held by its test", test.plan.name),
        ),
    };
    let flag = repos.flags().flag(&row.flag)?;
    let Some(flag) = flag else {
        return Ok(());
    };
    let setting = stepped(&flag, row, &[step], repos, ask)?;
    change(row, &setting, (&note, None), repos, ask)
}

fn watch(test: &FlagTestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let row = setting_of(&test.flag, test.environment, repos)?;
    let Some(serve) = serve_at(&row.setting, test.rule.as_deref()) else {
        return Ok(());
    };
    let found = look(test, repos, ask.now)?;
    match next_move(test, serve, &found, ask.now) {
        Some(next) => {
            // It ends first, or its own change would count as one by a person.
            end(test.clone(), next.why, next.metric, repos, ask)?;
            match next.does {
                Some(does) => set(&row, test, does, repos, ask),
                None => Ok(()),
            }
        }
        None if must_wait(test, serve, &found, ask.now) => {
            set(&row, test, WhenWorse::Hold, repos, ask)
        }
        None => Ok(()),
    }
}

/// Looks at every test that runs, and answers when to come back.
pub fn watch_all(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let mut soon = false;
    for test in repos.flag_tests().running()? {
        soon |= test.plan.when_worse.is_some();
        match watch(&test, repos, ask) {
            Err(Stop::Db(fault)) => return Err(fault),
            // One flag that does not fit must not stop the others.
            Ok(()) | Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => {}
        }
    }
    let kept_since = ask.now.saturating_sub(KEPT_AFTER).unwrap_or(ask.now);
    repos.flag_tests().forget_units(kept_since)?;
    Ok(after(ask.now, if soon { LOOKED_AT } else { DAY }))
}
