//! Tests on a flag: what staff do with them.

use std::collections::BTreeSet;

use openmind_contract::flag_tests::{
    ChangeFlagTest, CreateFlagTest, FlagTestCreated, FlagTestInfo, FlagTestPlan, FlagTestResults,
    FlagTestState, FlagTests, StartFlagTest, StopFlagTest, WhyEnded,
};
use openmind_contract::flags::FlagState;
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::flag::{By, Environment, PERSON, Serve, Setting, Share, VISITOR};
use openmind_core::id::{FlagTest, Id};
use openmind_core::measure::{Correction, Judging, Method};
use openmind_core::sign_in::after;
use openmind_core::split::Bps;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flag_tests::FlagTestRow;
use openmind_ports::repos::jobs::JobName;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::plans::check_alone;
use super::setting::{change, stepped};
use super::watching::{LOOKED_AT, MOST_DAYS, end, found, give_everyone, serve_at, tell};
use super::{kept, makes, setting_of};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_DESCRIPTION, LONGEST_NAME};

const MOST_METRICS: usize = 10;
const MOST_GROUPS: usize = 3;
const VISITORS: std::ops::RangeInclusive<u32> = 20..=1_000_000;
/// Each page view and each event looks at all of them.
const MOST_RUNNING: usize = 30;

fn info(row: FlagTestRow) -> FlagTestInfo {
    FlagTestInfo {
        flag_test_id: row.id,
        key: row.flag,
        environment: row.environment,
        rule_id: row.rule,
        plan: row.plan,
        state: row.state,
        compared: row.compared,
        why_ended: row.why_ended,
        worse_metric: row.worse_metric,
        started_at: row.started_at,
        ended_at: row.ended_at,
        version: row.version,
    }
}

/// Of one flag, or of all.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlagTests {
    #[serde(default)]
    pub key: Option<String>,
}

impl Query for ListFlagTests {
    type Answer = FlagTests;
    const FACTS: Facts = Facts {
        name: "list_flag_tests",
        path: "/api/v1/flags/tests",
        title: "Tests on flags",
        description: "The tests that compare the variations of a flag, the newest first. What one found is in `get_flag_test_results`.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self { key: None }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagTests, Stop> {
        let rows = repos.flag_tests().tests(self.key.as_deref())?;
        Ok(FlagTests {
            items: rows.into_iter().map(info).collect(),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetFlagTestResults {
    pub flag_test_id: Id<FlagTest>,
}

impl Query for GetFlagTestResults {
    type Answer = FlagTestResults;
    const FACTS: Facts = Facts {
        name: "get_flag_test_results",
        path: "/api/v1/flags/tests/results",
        title: "What a test on a flag found",
        description: "How many visitors saw each variation, each metric with how sure the difference is, and in one word what the test says. The first metric decides.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagTestResults, Stop> {
        let row = repos.flag_tests().test(&self.flag_test_id)?;
        let row = row.ok_or(ProblemCode::NotFound)?;
        Ok(FlagTestResults {
            found: found(&row, repos, ask.now)?,
            test: info(row),
        })
    }
}

fn fits_group(by: &By) -> bool {
    let is_short = |name: &str| (1..=LONGEST_NAME).contains(&name.len());
    is_short(&by.kind) && by.attribute.as_deref().is_some_and(is_short) && !by.names_someone()
}

/// The plan in its final form. What it says about the flag is checked at the start.
fn checked(plan: &FlagTestPlan, repos: &dyn Repos) -> Result<FlagTestPlan, Stop> {
    let there = repos.flag_tests().metrics()?;
    let there: BTreeSet<_> = there
        .iter()
        .filter(|metric| !metric.is_archived)
        .map(|metric| &metric.key)
        .collect();
    let named: BTreeSet<_> = plan.metrics.iter().collect();
    let mut form = Form::default();
    let name = form.text("plan.name", &plan.name, LONGEST_NAME);
    let hypothesis = form.lines("plan.hypothesis", &plan.hypothesis, LONGEST_DESCRIPTION);
    let number = (1..=MOST_METRICS).contains(&plan.metrics.len());
    let metrics_fit = number && named.len() == plan.metrics.len() && named.is_subset(&there);
    form.check("plan.metrics", metrics_fit);
    let sure_at = plan.judging.sure_at_bps;
    form.check("plan.judging", (8_000..=9_990).contains(&sure_at));
    form.check("plan.days", (1..=MOST_DAYS).contains(&plan.days));
    form.check("plan.visitors", VISITORS.contains(&plan.visitors));
    let knows: BTreeSet<_> = plan.groups_by.iter().map(By::name).collect();
    let is_known = knows.len() == plan.groups_by.len() && knows.len() <= MOST_GROUPS;
    form.check(
        "plan.groups_by",
        is_known && plan.groups_by.iter().all(fits_group),
    );
    form.finish()?;
    Ok(FlagTestPlan {
        name,
        hypothesis,
        ..plan.clone()
    })
}

fn example_plan() -> FlagTestPlan {
    FlagTestPlan {
        name: "New heading".to_owned(),
        hypothesis: "Naming the free class brings more trials.".to_owned(),
        present: "off".to_owned(),
        metrics: vec!["trial-booked".to_owned()],
        judging: Judging {
            method: Method::Chances,
            sure_at_bps: 9_500,
            correction: Correction::None,
            uses_before: false,
        },
        days: 14,
        visitors: 100,
        groups_by: Vec::new(),
        when_worse: None,
    }
}

impl Command for CreateFlagTest {
    type Done = FlagTestCreated;
    const FACTS: Facts = Facts {
        name: "create_flag_test",
        path: "/api/v1/flags/tests/create",
        title: "Make a test on a flag",
        description: "Compares the variations that a split or a gradual change of a flag gives, by metrics. Nothing is counted before it is started. With `when_worse` a gradual change goes back or stands still by itself when a measure gets worse. Prices are never tested.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            key: "new-heading".to_owned(),
            environment: Environment::Live,
            rule_id: None,
            plan: example_plan(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagTestCreated, Stop> {
        let plan = checked(&self.plan, repos)?;
        let row = setting_of(&self.key, self.environment, repos)?;
        if serve_at(&row.setting, self.rule_id.as_deref()).is_none() {
            return Err(Refusal::wrong("rule_id").into());
        }
        let test = FlagTestRow {
            id: ask.new_id()?,
            flag: self.key.clone(),
            environment: self.environment,
            rule: self.rule_id.clone(),
            plan,
            state: FlagTestState::Draft,
            by_person: false,
            compared: Vec::new(),
            why_ended: None,
            worse_metric: None,
            started_at: None,
            ended_at: None,
            found: None,
            version: 1,
        };
        repos.flag_tests().add(&test, ask.now)?;
        tell(&test, repos, ask)?;
        Ok(FlagTestCreated {
            flag_test_id: test.id,
        })
    }
}

fn seen(id: &Id<FlagTest>, version: u32, repos: &dyn Repos) -> Result<FlagTestRow, Stop> {
    let row = repos.flag_tests().test(id)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    if row.version != version {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    Ok(row)
}

fn save(test: &FlagTestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    kept(repos.flag_tests().change(test)?)?;
    tell(test, repos, ask)?;
    Ok(Done {})
}

fn check_draft(test: &FlagTestRow) -> Result<(), ProblemCode> {
    if test.state == FlagTestState::Draft {
        Ok(())
    } else {
        Err(ProblemCode::WrongMoment)
    }
}

impl Command for ChangeFlagTest {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_flag_test",
        path: "/api/v1/flags/tests/change",
        title: "Change a test on a flag",
        description: "Replaces the plan of a test that was not started. Afterwards it stays, or one could pick what fits the numbers.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
            plan: example_plan(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = seen(&self.flag_test_id, self.version, repos)?;
        check_draft(&row)?;
        let plan = checked(&self.plan, repos)?;
        save(&FlagTestRow { plan, ..row }, repos, ask)
    }
}

/// What is compared, and by what it is drawn.
fn compared(serve: &Serve) -> Option<(Vec<Share>, &By)> {
    let half = Bps::new(5_000).ok()?;
    match serve {
        Serve::One { .. } => None,
        Serve::Split { by, shares } => {
            let shares = shares.iter().filter(|share| share.share.get() > 0);
            Some((shares.cloned().collect(), by))
        }
        // As many are compared on each side as have the new one, and nobody once more than half do.
        Serve::Gradual(gradual) => {
            let is_fair = gradual.steps.iter().all(|step| step.share <= half);
            let share = |variation: &String| Share {
                variation: variation.clone(),
                share: half,
            };
            is_fair.then(|| (vec![share(&gradual.from), share(&gradual.to)], &gradual.by))
        }
    }
}

/// Whether each visitor or each person counts once. Nothing else is known when they do something.
fn counts_person(by: &By) -> Option<bool> {
    match (by.kind.as_str(), &by.attribute) {
        (VISITOR, None) => Some(false),
        (PERSON, None) => Some(true),
        _ => None,
    }
}

fn begun(test: FlagTestRow, serve: &Serve, ask: &Ask<'_>) -> Result<FlagTestRow, Refusal> {
    let wrong = || Refusal::wrong("rule_id");
    let (compared, by) = compared(serve).ok_or_else(wrong)?;
    let by_person = counts_person(by).ok_or_else(wrong)?;
    let present_fits = match serve {
        Serve::Gradual(gradual) => gradual.from == test.plan.present,
        Serve::Split { .. } | Serve::One { .. } => {
            let mut all = compared.iter();
            compared.len() > 1 && all.any(|one| one.variation == test.plan.present)
        }
    };
    if !present_fits {
        return Err(Refusal::wrong("plan.present"));
    }
    // Of a split nobody approved that everyone gets one of its variations.
    if test.plan.when_worse.is_some() && !matches!(serve, Serve::Gradual(_)) {
        return Err(Refusal::wrong("plan.when_worse"));
    }
    Ok(FlagTestRow {
        state: FlagTestState::Running,
        by_person,
        compared,
        started_at: Some(ask.now),
        ..test
    })
}

/// Pages must be able to ask for the flag, or nobody would be counted.
fn check_can_run(row: &FlagTestRow, setting: &Setting, repos: &dyn Repos) -> Result<(), Stop> {
    let flag = repos.flags().flag(&row.flag)?;
    let flag = flag.ok_or(ProblemCode::NotFound)?;
    let is_shown = flag.for_sites && flag.state != FlagState::Archived;
    if !setting.is_on || !is_shown {
        return Err(ProblemCode::WrongMoment.into());
    }
    let running = repos.flag_tests().running()?;
    let is_there = |other: &FlagTestRow| {
        let place = (&other.flag, other.environment, &other.rule);
        place == (&row.flag, row.environment, &row.rule)
    };
    if running.iter().any(is_there) {
        return Err(Refusal::fields(&[("rule_id", FieldCode::Taken)]).into());
    }
    if running.len() >= MOST_RUNNING {
        return Err(ProblemCode::WrongMoment.into());
    }
    Ok(())
}

impl Command for StartFlagTest {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "start_flag_test",
        path: "/api/v1/flags/tests/start",
        title: "Start a test on a flag",
        description: "Begins to count. Nobody sees anything else because of it: the flag must be on, web pages must be able to ask for it, and already split its visitors, or change step by step with no step above half. Whoever changes what is tested ends the test, and so do 92 days.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = seen(&self.flag_test_id, self.version, repos)?;
        check_draft(&row)?;
        let plan = checked(&row.plan, repos)?;
        let setting = setting_of(&row.flag, row.environment, repos)?.setting;
        check_can_run(&row, &setting, repos)?;
        let serve = serve_at(&setting, row.rule.as_deref());
        let serve = serve.ok_or_else(|| Refusal::wrong("rule_id"))?;
        let test = begun(FlagTestRow { plan, ..row }, serve, ask)?;
        let soon = after(ask.now, LOOKED_AT);
        repos.jobs().wake(JobName::WatchFlagTests, soon)?;
        save(&test, repos, ask)
    }
}

/// What ending it takes.
fn permission(keep: Option<&str>) -> Permission {
    if keep.is_some() {
        Permission::MarketingApprove
    } else {
        Permission::MarketingEdit
    }
}

impl Command for StopFlagTest {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "stop_flag_test",
        path: "/api/v1/flags/tests/stop",
        title: "End a test on a flag",
        description: "Stops counting and keeps what was found. With `keep`, everyone whom the test was about gets that variation from now on. A test that never started is cancelled.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
            keep: Some("on".to_owned()),
            version: 2,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(permission(self.keep.as_deref()))
    }

    fn risk(&self) -> Risk {
        if self.keep.is_some() {
            Self::RISK
        } else {
            Risk::Change
        }
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        if repos.flag_tests().test(&self.flag_test_id)?.is_none() {
            return Ok(About::default());
        }
        let permission = permission(self.keep.as_deref());
        Ok(about::takes(vec![permission], self.risk()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = seen(&self.flag_test_id, self.version, repos)?;
        match row.state {
            FlagTestState::Draft if self.keep.is_none() => {
                let state = FlagTestState::Cancelled;
                return save(&FlagTestRow { state, ..row }, repos, ask);
            }
            FlagTestState::Running => {}
            FlagTestState::Draft | FlagTestState::Ended | FlagTestState::Cancelled => {
                return Err(ProblemCode::WrongMoment.into());
            }
        }
        end(row.clone(), WhyEnded::Stopped, None, repos, ask)?;
        if let Some(keep) = &self.keep {
            keep_for_all(&row, keep, repos, ask)?;
        }
        Ok(Done {})
    }
}

fn keep_for_all(
    test: &FlagTestRow,
    keep: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !test.compared.iter().any(|share| share.variation == keep) {
        return Err(Refusal::wrong("keep").into());
    }
    let flag = repos.flags().flag(&test.flag)?;
    let flag = flag.ok_or(ProblemCode::NotFound)?;
    check_alone(&flag, test.environment)?;
    let row = setting_of(&test.flag, test.environment, repos)?;
    let step = give_everyone(test.rule.as_deref(), &row.setting, keep);
    let setting = stepped(&flag, &row, &[step], repos, ask)?;
    let person = Some(ask.person()?);
    change(&row, &setting, (&test.plan.name, person), repos, ask)
}
