//! What a test found, and what happens by itself: a flag goes back when a measure gets worse, and
//! a test ends when what it tests was changed.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::flag_tests::{
    FlagTestFound, FlagTestState, GroupFound, MetricFound, WhenWorse, WhyEnded,
};
use openmind_core::flag::{Clause, FlagStep, Needed, Rule, Serve, Setting, apply};
use openmind_core::measure::{
    Arm, Judged, Judging, Measure, Measured, Method, Says, Thresholds, Watched, compare, says,
    shares_fit, went_worse,
};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::flag_tests::{FlagTestRow, Largest, OfGroup, ValueCount};
use openmind_ports::repos::flags::SettingRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Repos};

use super::setting::change;
use super::{kept, setting_of, telling, using};
use crate::action::{Ask, Refusal, Stop};

/// How often a test is looked at that does something by itself.
pub const LOOKED_AT: SignedDuration = SignedDuration::from_mins(5);
/// Of each thing that is known of them.
const MOST_GROUPS: u32 = 20;
/// Fewer would tell what single people did.
const LEAST_IN_GROUP: u32 = 10;
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// Of a test on a split, or on a change that is held. Its visitors' marks must go some day.
pub const MOST_DAYS: u16 = 92;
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
fn arms(test: &FlagTestRow, seen: &[u32], values: &[ValueCount]) -> Vec<Arm> {
    let arms = test.compared.iter().zip(seen).map(|(share, seen)| {
        let own = values.iter().filter(|one| one.variation == share.variation);
        Arm {
            variation: share.variation.clone(),
            seen: *seen,
            values: own.map(|one| one.had).collect(),
        }
    });
    arms.collect()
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

/// How many saw each variation that is compared.
fn seen(test: &FlagTestRow, repos: &dyn Repos) -> Result<Vec<u32>, DbFault> {
    Ok(in_order(test, &repos.flag_tests().seen(&test.id)?))
}

fn in_order(test: &FlagTestRow, saw: &[(String, u32)]) -> Vec<u32> {
    let of = |variation: &str| {
        let found = saw.iter().find(|(name, _)| name == variation);
        found.map_or(0, |(_, visitors)| *visitors)
    };
    test.compared.iter().map(|one| of(&one.variation)).collect()
}

fn look(test: &FlagTestRow, repos: &dyn Repos, now: Timestamp) -> Result<Found, DbFault> {
    let seen = seen(test, repos)?;
    let shares: Vec<_> = seen
        .iter()
        .zip(&test.compared)
        .map(|(seen, one)| (*seen, one.share))
        .collect();
    let mut all = Vec::new();
    for (key, measure) in measures(test, repos)? {
        let arms = arms(test, &seen, &repos.flag_tests().values(&test.id, &key)?);
        all.push((key, measure, arms));
    }
    let measured: Vec<_> = all
        .iter()
        .map(|(_, measure, arms)| Measured { measure, arms })
        .collect();
    let least = Thresholds {
        visitors: test.plan.visitors.get(),
        days: test.plan.days.get(),
    };
    let present = &test.plan.present;
    let judged = compare(&measured, present, test.plan.judging, least.visitors);
    // Someone looks every few minutes, so only this way of judging is right about harm.
    let harm = compare(
        &measured,
        present,
        for_harm(test.plan.judging),
        least.visitors,
    );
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
    let worse = went_worse(&harmed);
    let (days, shares_fit) = (watched.days, watched.shares_fit);
    let metrics = all.into_iter().zip(judged);
    let metrics = metrics.map(|((key, _, _), judged)| metric_found(key, judged));
    Ok(Found {
        all: FlagTestFound {
            says: says.clone(),
            days,
            shares_fit,
            metrics: metrics.collect(),
            groups: Vec::new(),
            seen,
        },
        says,
        worse,
    })
}

fn metric_found(key: String, judged: Judged) -> MetricFound {
    MetricFound {
        key,
        readings: judged.readings,
        versus: judged.versus,
    }
}

/// With what each group did. The job that looks every few minutes does without them.
fn all_found(
    test: &FlagTestRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<FlagTestFound, DbFault> {
    let mut found = look(test, repos, now)?.all;
    let measures = measures(test, repos)?;
    let mut groups = Vec::new();
    for by in &test.plan.groups_by {
        groups.extend(groups_by(test, &by.name(), &measures, repos)?);
    }
    found.groups = judged_groups(test, groups, &measures);
    Ok(found)
}

struct Group {
    by: String,
    name: String,
    seen: Vec<u32>,
    /// In the order of the metrics.
    arms: Vec<Vec<Arm>>,
}

fn by_group<T>(all: Vec<OfGroup<T>>) -> BTreeMap<String, Vec<T>> {
    let mut groups: BTreeMap<_, Vec<T>> = BTreeMap::new();
    for one in all {
        groups.entry(one.group).or_default().push(one.what);
    }
    groups
}

/// The largest groups by one thing that is known of them.
fn groups_by(
    test: &FlagTestRow,
    by: &str,
    measures: &[(String, Measure)],
    repos: &dyn Repos,
) -> Result<Vec<Group>, DbFault> {
    let which = Largest {
        test: &test.id,
        by,
        most: MOST_GROUPS,
        least: LEAST_IN_GROUP,
    };
    let saw = by_group(repos.flag_tests().seen_by(&which)?);
    let groups = saw.into_iter().map(|(name, saw)| Group {
        by: by.to_owned(),
        name,
        seen: in_order(test, &saw),
        arms: Vec::new(),
    });
    let mut groups: Vec<_> = groups.collect();
    for (key, _) in measures {
        let mut values = by_group(repos.flag_tests().values_by(&which, key)?);
        for one in &mut groups {
            let values = values.remove(&one.name).unwrap_or_default();
            one.arms.push(arms(test, &one.seen, &values));
        }
    }
    groups.sort_by_key(|one| {
        let sizes = one.seen.iter().copied().map(u64::from);
        Reverse(sizes.sum::<u64>())
    });
    Ok(groups)
}

/// All groups and metrics are judged together, so that the correction counts every comparison.
fn judged_groups(
    test: &FlagTestRow,
    groups: Vec<Group>,
    measures: &[(String, Measure)],
) -> Vec<GroupFound> {
    let all: Vec<_> = groups
        .iter()
        .flat_map(|group| measures.iter().zip(&group.arms))
        .map(|((_, measure), arms)| Measured { measure, arms })
        .collect();
    let plan = &test.plan;
    let judging = Judging {
        uses_before: false,
        ..plan.judging
    };
    let mut judged = compare(&all, &plan.present, judging, plan.visitors.get()).into_iter();
    let groups = groups.into_iter().map(|group| GroupFound {
        metrics: measures
            .iter()
            .zip(judged.by_ref())
            .map(|((key, _), judged)| metric_found(key.clone(), judged))
            .collect(),
        by: group.by,
        group: group.name,
        seen: group.seen,
    });
    groups.collect()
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
        FlagTestState::Running => Ok(Some(all_found(test, repos, now)?)),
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
    let found = all_found(&test, repos, ask.now)?;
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

/// The same split or change, also when it was held or went on: then nobody changes sides.
fn is_same(before: Option<&Serve>, new: Option<&Serve>, now: Timestamp) -> bool {
    match (before, new) {
        (Some(Serve::Gradual(before)), Some(Serve::Gradual(new))) => before.is_same(new, now),
        (before, new) => before == new,
    }
}

/// Who comes to the place that is tested: what the flag needs, and the questions up to that rule.
fn way_to<'a>(setting: &'a Setting, rule: Option<&str>) -> (&'a [Needed], Vec<&'a [Clause]>) {
    let place = setting.rules.iter().position(|one| Some(&*one.id) == rule);
    let rules = place.map_or(usize::MAX, |place| place.saturating_add(1));
    let rules = setting.rules.iter().take(rules);
    (&setting.needs, rules.map(|rule| &*rule.all).collect())
}

/// Nobody can ask for the flag any more.
pub fn end_all(flag: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for test in repos.flag_tests().running()? {
        if test.flag == flag {
            end(test, WhyEnded::FlagChanged, None, repos, ask)?;
        }
    }
    Ok(())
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
        let old = &row.setting;
        let gives_same = is_same(serve_at(old, rule), serve_at(new, rule), ask.now);
        let same_come = old.draw == new.draw && way_to(old, rule) == way_to(new, rule);
        if gives_same && same_come {
            // A change that goes on again ends at another time.
            repos
                .jobs()
                .wake(JobName::WatchFlagTests, after(ask.now, LOOKED_AT))?;
        } else {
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

/// What a watched test has to do because of what it found. `None` when all is well.
fn alarm(test: &FlagTestRow, serve: &Serve, found: &Found, now: Timestamp) -> Option<Move> {
    if let (Some(does), Some(place)) = (test.plan.when_worse, found.worse) {
        return Some(Move {
            why: WhyEnded::GotWorse,
            metric: test.plan.metrics.get(place).cloned(),
            does: Some(does),
        });
    }
    if found.says == Says::SharesWrong {
        // Nobody can say whether it does harm, so it must not grow.
        return Some(Move {
            why: WhyEnded::SharesWrong,
            metric: None,
            does: Some(WhenWorse::Hold),
        });
    }
    // Only when this comes late, or it would have been held before.
    (is_over(serve, now) && is_early(found)).then_some(Move {
        why: WhyEnded::TooFew,
        metric: None,
        does: None,
    })
}

fn is_over(serve: &Serve, now: Timestamp) -> bool {
    matches!(serve, Serve::Gradual(gradual) if gradual.is_over(now))
}

/// Whether nothing brings this test to an end but its age.
fn stands_still(serve: &Serve) -> bool {
    match serve {
        Serve::Gradual(gradual) => gradual.held_at.is_some(),
        Serve::One { .. } | Serve::Split { .. } => true,
    }
}

/// Too few visitors, not too few days.
fn is_early(found: &Found) -> bool {
    matches!(
        found.says,
        Says::TooEarly { more_visitors_needed, .. } if more_visitors_needed > 0
    )
}

/// Whether a gradual change would reach everyone before enough visitors have shown that it does
/// no harm.
fn must_wait(serve: &Serve, found: &Found, now: Timestamp) -> bool {
    let soon = after(now, LOOKED_AT.saturating_mul(2));
    !stands_still(serve) && is_over(serve, soon) && is_early(found)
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

/// The flag after what a test does by itself, and what the history says about it. Nothing else in
/// the setting is checked, because what is wrong there must not stop it from going back.
fn made(
    row: &SettingRow,
    test: &FlagTestRow,
    does: WhenWorse,
    now: Timestamp,
) -> Result<(Setting, String), Refusal> {
    let rule_id = test.rule.clone();
    let (step, note) = match does {
        WhenWorse::GoBack => (
            FlagStep::GoBack { rule_id },
            format!("{}: went back, because a measure got worse", test.plan.name),
        ),
        WhenWorse::Hold => (
            FlagStep::Hold { rule_id },
            format!("{}: held by its test", test.plan.name),
        ),
    };
    let setting = apply(&row.setting, &[step], now);
    Ok((setting.map_err(|_| Refusal::wrong("steps"))?, note))
}

/// The end of a test, and then what it does to the flag. In this order, or that would count as a
/// change by a person.
fn make(
    next: Move,
    row: &SettingRow,
    test: &FlagTestRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let does = next.does.map(|does| made(row, test, does, ask.now));
    let does = does.transpose()?;
    end(test.clone(), next.why, next.metric, repos, ask)?;
    if let Some((setting, note)) = does {
        change(row, &setting, (&note, None), repos, ask)?;
    }
    telling::plan(test, repos, ask)
}

/// Answers when to look at it again.
fn watch(test: &FlagTestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, Stop> {
    let later = after(ask.now, DAY);
    let row = setting_of(&test.flag, test.environment, repos)?;
    let Some(serve) = serve_at(&row.setting, test.rule.as_deref()) else {
        return Ok(later);
    };
    let is_watched = test.plan.when_worse.is_some();
    if is_watched {
        let found = look(test, repos, ask.now)?;
        if let Some(next) = alarm(test, serve, &found, ask.now) {
            make(next, &row, test, repos, ask)?;
            return Ok(later);
        }
        if must_wait(serve, &found, ask.now) {
            let (setting, note) = made(&row, test, WhenWorse::Hold, ask.now)?;
            change(&row, &setting, (&note, None), repos, ask)?;
            telling::plan(test, repos, ask)?;
            return Ok(after(ask.now, LOOKED_AT));
        }
    }
    let is_old = stands_still(serve) && days(test, ask.now) >= MOST_DAYS;
    if is_old || is_over(serve, ask.now) {
        end(test.clone(), WhyEnded::Finished, None, repos, ask)?;
        return Ok(later);
    }
    Ok(match serve {
        _ if is_watched => after(ask.now, LOOKED_AT),
        // From then on, those who had the old one get the new one too.
        Serve::Gradual(gradual) if gradual.held_at.is_none() => gradual.ends_at().min(later),
        Serve::Gradual(_) | Serve::One { .. } | Serve::Split { .. } => later,
    })
}

/// Looks at every test that runs, and answers when to come back.
pub fn watch_all(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let mut next = after(ask.now, DAY);
    for test in repos.flag_tests().running()? {
        match watch(&test, repos, ask) {
            Ok(again) => next = next.min(again),
            Err(Stop::Db(fault)) => return Err(fault),
            // One flag that does not fit must not stop the others.
            Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => {}
        }
    }
    let kept_since = ask.now.saturating_sub(KEPT_AFTER).unwrap_or(ask.now);
    repos.flag_tests().forget_units(kept_since)?;
    using::forget(repos, ask)?;
    Ok(next)
}
