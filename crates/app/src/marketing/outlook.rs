//! How long an A/B test will take, before anyone starts it.

use openmind_contract::experiments::{ExperimentGoal, ExperimentOutlook, ForeseeExperiment};
use openmind_core::access::{ApiScope, Need};
use openmind_core::experiment::{ExperimentRules, LEAST_SHARE, Outlook, days_needed};
use openmind_core::slug::Slug;
use openmind_core::split::Bps;
use openmind_ports::repos::Repos;
use openmind_ports::repos::experiments::ExperimentRow;

use super::experiments::days_of;
use super::makes;
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::form::Form;

/// A fifth more or less. A smaller change is seldom worth the wait in a studio.
const LIFT_BPS: u16 = 2_000;
/// An earlier test tells of a usual week only if it ran for one.
const A_WEEK: u16 = 7;

impl Query for ForeseeExperiment {
    type Answer = ExperimentOutlook;
    const FACTS: Facts = Facts {
        name: "foresee_experiment",
        path: "/api/v1/marketing/experiments/foresee",
        title: "How long an A/B test will take",
        description: "Says how many days a test needs to find a change of a fifth, from the visitors a week and how many of them reach the goal. Advise against one that is not worth it.",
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ExperimentOutlook, Stop> {
        let mut form = Form::default();
        let slot = form.read::<Slug>("slot", &self.slot);
        let least_share = Bps::new(self.least_share_bps).ok();
        let least_share = least_share.filter(|share| share.get() >= LEAST_SHARE);
        form.check("least_share_bps", least_share.is_some());
        let said = self.rate_bps.map(Bps::new);
        form.check("rate_bps", !matches!(said, Some(Err(_))));
        form.finish()?;
        let slot = slot?;
        let tests = repos.experiments().list()?.into_iter();
        let mut before = tests.filter(|test| test.slot == slot && test.goal == self.goal);
        let known = before.find_map(|test| seen_before(&test, ask));
        let visitors_a_week = self.visitors_a_week.or(known.map(|(visitors, _)| visitors));
        let rate = said
            .and_then(Result::ok)
            .or(known.and_then(|(_, rate)| rate));
        let outlook = visitors_a_week.zip(rate).zip(least_share);
        let rules = ExperimentRules::default();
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
            lift_bps: lift.get(),
            days,
            is_worth_it: days.is_some_and(|days| days <= rules.most_days.into()),
        })
    }
}

/// The visitors of a usual week, and how many of them reached the goal with what was there. The
/// rate is missing if nobody did.
fn seen_before(test: &ExperimentRow, ask: &Ask<'_>) -> Option<(u32, Option<Bps>)> {
    let days = days_of(test, ask).filter(|days| *days >= A_WEEK)?;
    let seen: u32 = test.versions.iter().map(|version| version.seen).sum();
    let shares = test.versions.iter().map(|version| version.share.get());
    let shares: u32 = shares.map(u32::from).sum();
    // Those who were left out of that test come to the page as well.
    let everyone = u64::from(seen).saturating_mul(Bps::WHOLE.get().into());
    let everyone = everyone.checked_div(shares.into())?;
    let a_week = everyone.saturating_mul(7).checked_div(days.into())?;
    let a_week = u32::try_from(a_week)
        .ok()
        .filter(|visitors| *visitors > 0)?;
    let present = test.versions.iter().find(|version| version.is_present)?;
    let rate = u64::from(present.goals).saturating_mul(Bps::WHOLE.get().into());
    let rate = rate.checked_div(present.seen.into());
    let rate = rate.and_then(|bps| Bps::new(u16::try_from(bps).ok()?).ok());
    Some((a_week, rate.filter(|rate| rate.get() > 0)))
}
