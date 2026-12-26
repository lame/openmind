//! What tests on a flag are judged by.

use openmind_contract::flag_tests::{
    ChangeMetric, CreateMetric, MetricCreated, MetricInfo, Metrics,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need};
use openmind_core::measure::{Counting, Measure};
use openmind_core::slug::Slug;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{kept, makes, wrong};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_DESCRIPTION, LONGEST_NAME};

const MOST_METRICS: usize = 200;

fn note(metric: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::MetricChanged {
        metric: metric.to_owned(),
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMetrics {}

impl Query for ListMetrics {
    type Answer = Metrics;
    const FACTS: Facts = Facts {
        name: "list_metrics",
        path: "/api/v1/flags/metrics",
        title: "Metrics",
        description: "What tests on a flag can be judged by: whether something happened, how often, an amount, or several steps in a row.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Metrics, Stop> {
        let items = repos.flag_tests().metrics()?;
        Ok(Metrics { items })
    }
}

impl Command for CreateMetric {
    type Done = MetricCreated;
    const FACTS: Facts = Facts {
        name: "create_metric",
        path: "/api/v1/flags/metrics/create",
        title: "Make a metric",
        description: "Says what a test on a flag is judged by. Pages send their own events with `track_flag_event`. Openmind itself sends `order-paid`, with the amount in cents, and `class-booked`. How a metric counts never changes afterwards.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            key: "trial-booked".to_owned(),
            name: "Trial booked".to_owned(),
            description: "The form for a first class was sent.".to_owned(),
            measure: Measure {
                counting: Counting::Happened {
                    event: "trial-form-sent".to_owned(),
                },
                more_is_better: true,
                hours: 24 * 7,
            },
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MetricCreated, Stop> {
        let mut form = Form::default();
        let key = form.read::<Slug>("key", &self.key);
        let name = form.text("name", &self.name, LONGEST_NAME);
        let description = form.lines("description", &self.description, LONGEST_DESCRIPTION);
        form.finish()?;
        wrong(&self.measure.check())?;
        let key = key?.as_str().to_owned();
        let there = repos.flag_tests().metrics()?;
        if there.iter().any(|metric| metric.key == key) {
            return Err(Refusal::fields(&[("key", FieldCode::Taken)]).into());
        }
        if there.iter().filter(|metric| !metric.is_archived).count() >= MOST_METRICS {
            return Err(ProblemCode::WrongMoment.into());
        }
        repos.flag_tests().add_metric(&MetricInfo {
            key: key.clone(),
            name,
            description,
            measure: self.measure.clone(),
            is_archived: false,
            version: 1,
        })?;
        note(&key, repos, ask)?;
        Ok(MetricCreated { key })
    }
}

impl Command for ChangeMetric {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_metric",
        path: "/api/v1/flags/metrics/change",
        title: "Rename or archive a metric",
        description: "Changes what a metric is called, or keeps it from new tests. How it counts stays, or the results so far would mean something else.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            key: "trial-booked".to_owned(),
            name: "First class booked".to_owned(),
            description: String::new(),
            is_archived: false,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let name = form.text("name", &self.name, LONGEST_NAME);
        let description = form.lines("description", &self.description, LONGEST_DESCRIPTION);
        form.finish()?;
        let mut there = repos.flag_tests().metrics()?.into_iter();
        let metric = there.find(|metric| metric.key == self.key);
        let metric = metric.ok_or(ProblemCode::NotFound)?;
        kept(repos.flag_tests().change_metric(&MetricInfo {
            name,
            description,
            is_archived: self.is_archived,
            version: self.version,
            ..metric
        })?)?;
        note(&self.key, repos, ask)?;
        Ok(Done {})
    }
}
