//! How long an A/B test will take, before anyone starts it.

use openmind_contract::experiments::{ExperimentGoal, ExperimentOutlook, ForeseeExperiment};
use openmind_core::access::{ApiScope, Need};
use openmind_core::experiment::{ExperimentRules, LEAST_SHARE, Outlook, days_needed};
use openmind_core::slug::Slug;
use openmind_core::split::Bps;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::experiments::ExperimentRow;

use super::makes;
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::form::Form;

/// A fifth more or less. A smaller change is seldom worth the wait in a studio.
const LIFT_BPS: u16 = 2_000;
/// An earlier test tells of a usual week only if it ran for one.
const A_WEEK: u32 = 7;

impl Query for ForeseeExperiment {
    type Answer = ExperimentOutlook;
    const FACTS: Facts = Facts {
        name: "foresee_experiment",
        path: "/api/v1/marketing/experiments/foresee",
        title: "How long an A/B test will take",
        description: "Says how many days a test needs to find a change of a fifth, from the visitors a week and how many of them reach the goal. A test whose shares move can take longer. Advise against one that is not worth it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            slot: "home-heading".to_owned(),
            goal: ExperimentGoal::Clicked,
            least_share_bps: 5_000,
            visitors_a_week: Some(1_000),
            rate_bps: Some(1_000),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<ExperimentOutlook, Stop> {
        let mut form = Form::default();
        let slot = form.read::<Slug>("slot", &self.slot);
        let least_share = Bps::new(self.least_share_bps).ok();
        let least_share = least_share.filter(|share| share.get() >= LEAST_SHARE);
        form.check("least_share_bps", least_share.is_some());
        let said = self.rate_bps.map(Bps::new);
        form.check("rate_bps", !matches!(said, Some(Err(_))));
        form.finish()?;
        let slot = slot?;
        let rules = ExperimentRules::default();
        let known = newest_known((&slot, self.goal), &rules, repos)?;
        let said = said.and_then(Result::ok);
        let visitors_a_week = self
            .visitors_a_week
            .or(known.map(|known| known.visitors_a_week));
        let rate = said.or(known.and_then(|known| known.rate));
        let is_from_earlier = visitors_a_week != self.visitors_a_week || rate != said;
        let outlook = visitors_a_week.zip(rate).zip(least_share);
        let lift = Bps::new(LIFT_BPS).unwrap_or(Bps::WHOLE);
        let days = outlook.and_then(|((visitors_a_week, rate), least_share)| {
            let outlook = Outlook {
                visitors_a_week,
                rate,
                least_share,
            };
            days_needed(outlook, lift, &rules)
        });
        Ok(ExperimentOutlook {
            visitors_a_week,
            rate_bps: rate.map(Bps::get),
            is_from_earlier,
            lift_bps: lift.get(),
            days,
            is_worth_it: days.is_some_and(|days| days <= rules.most_days.into()),
        })
    }
}

/// The newest test of the same part and goal that can tell anything.
fn newest_known(
    asked: (&Slug, ExperimentGoal),
    rules: &ExperimentRules,
    repos: &dyn Repos,
) -> Result<Option<Known>, DbFault> {
    for test in repos.experiments().list()? {
        if (&test.slot, test.goal) == asked
            && let Some(known) = known_from(&test, repos, rules)?
        {
            return Ok(Some(known));
        }
    }
    Ok(None)
}

/// What an earlier test tells of its part of the site.
#[derive(Clone, Copy)]
struct Known {
    visitors_a_week: u32,
    /// Missing if too few saw what is shown now, or none of them reached the goal.
    rate: Option<Bps>,
}

/// `None` if hardly a week was counted. The days of a pause are left out.
fn known_from(
    test: &ExperimentRow,
    repos: &dyn Repos,
    rules: &ExperimentRules,
) -> Result<Option<Known>, DbFault> {
    let days = repos.experiments().days_seen(&test.id)?;
    if days < A_WEEK {
        return Ok(None);
    }
    let known = visitors_a_week(test, days).map(|visitors_a_week| Known {
        visitors_a_week,
        rate: rate_now(test, rules),
    });
    Ok(known)
}

/// Those who were left out of that test came to the page as well.
fn visitors_a_week(test: &ExperimentRow, days: u32) -> Option<u32> {
    let seen = test.versions.iter().map(|version| u64::from(version.seen));
    let shares = test.versions.iter().map(|version| version.share.get());
    let shares: u64 = shares.map(u64::from).sum();
    let everyone = seen.sum::<u64>().saturating_mul(Bps::WHOLE.get().into());
    let a_week = everyone.checked_div(shares)?.saturating_mul(7);
    let a_week = a_week.checked_div(days.into())?;
    u32::try_from(a_week).ok().filter(|visitors| *visitors > 0)
}

/// Of the version that everyone sees since then: the winner, or else what was there before.
fn rate_now(test: &ExperimentRow, rules: &ExperimentRules) -> Option<Bps> {
    let mut versions = test.versions.iter();
    let shown = versions.find(|version| match &test.winner {
        Some(winner) => version.id == *winner,
        None => version.is_present,
    });
    let shown = shown.filter(|version| version.seen >= rules.smallest_sample)?;
    let goals = u64::from(shown.goals).saturating_mul(Bps::WHOLE.get().into());
    let rate = u16::try_from(goals.checked_div(shown.seen.into())?).ok()?;
    Bps::new(rate).ok().filter(|rate| rate.get() > 0)
}
