//! How a flag decides in one environment, and every way it did before.

use openmind_contract::flags::{FlagHistory, GetFlagHistory, SetFlag};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::flag::{Environment, FlagStep, Setting, apply, check_setting};
use openmind_ports::repos::Repos;
use openmind_ports::repos::flags::{FlagRow, NewSetting, SettingRow};

use super::{approves, known, makes, note, settings_of, wrong};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_NAME, LONGEST_SUMMARY};

const MOST_STEPS: usize = 50;
const PAGE: u32 = 50;

/// Turning something off must be quick, so it takes no more than making it.
fn only_turns_off(steps: &[FlagStep]) -> bool {
    steps.iter().all(|step| *step == FlagStep::TurnOff)
}

/// The setting after these steps, checked against the flag and what it points to.
fn stepped(
    flag: &FlagRow,
    row: &SettingRow,
    steps: &[FlagStep],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Setting, Stop> {
    let setting = apply(&row.setting, steps, ask.now).map_err(|_| Refusal::wrong("steps"))?;
    if setting == row.setting {
        return Err(Refusal::wrong("steps").into());
    }
    if only_turns_off(steps) {
        // Whatever is wrong with it by now must not stand in the way.
        return Ok(setting);
    }
    let has = flag.variations.iter().map(|one| one.key.clone()).collect();
    let others = known::others(row.environment, repos)?;
    wrong(&check_setting(&flag.key, &has, &setting, &others))?;
    let mut form = Form::default();
    for rule in &setting.rules {
        form.maybe_text("rules.name", &rule.name, LONGEST_NAME);
    }
    form.finish()?;
    Ok(setting)
}

impl Command for SetFlag {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_flag",
        path: "/api/v1/flags/set",
        title: "Set who gets what from a flag",
        description: "Turns a flag on or off in one environment, and says who gets which variation: named visitors, rules, a split, or a change that grows step by step. Try it in the test environment first. In the live one it reaches visitors at once.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            key: "new-heading".to_owned(),
            environment: Environment::Live,
            steps: vec![FlagStep::TurnOn],
            note: "The front desk has seen it.".to_owned(),
            version: 1,
            flag_version: 2,
        }
    }

    fn needs(&self) -> Need {
        if self.environment == Environment::Live && !only_turns_off(&self.steps) {
            approves()
        } else {
            makes()
        }
    }

    fn risk(&self) -> Risk {
        match self.environment {
            Environment::Live => Self::RISK,
            Environment::Test => Risk::Change,
        }
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let flag = repos.flags().flag(&self.key)?;
        let flag = flag.ok_or(ProblemCode::NotFound)?;
        let mut rows = settings_of(&self.key, repos)?.into_iter();
        let row = rows.find(|row| row.environment == self.environment);
        let row = row.ok_or(ProblemCode::NotFound)?;
        // The values could have changed since someone looked at what this does.
        if row.version != self.version || flag.version != self.flag_version {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let mut form = Form::default();
        let words = form.maybe_text("note", &self.note, LONGEST_SUMMARY);
        form.check("steps", (1..=MOST_STEPS).contains(&self.steps.len()));
        form.finish()?;
        let setting = stepped(&flag, &row, &self.steps, repos, ask)?;
        let new = NewSetting {
            flag: &self.key,
            environment: self.environment,
            setting: &setting,
            version: row.version.saturating_add(1),
            note: &words,
            by: Some(ask.person()?),
        };
        repos.flags().add_setting(&new, ask.now)?;
        note(&self.key, repos, ask)
    }
}

impl Query for GetFlagHistory {
    type Answer = FlagHistory;
    const FACTS: Facts = Facts {
        name: "get_flag_history",
        path: "/api/v1/flags/history",
        title: "How a flag was set before",
        description: "Every setting a flag had in one environment, the newest first, with who changed it and why.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            key: "new-heading".to_owned(),
            environment: Environment::Live,
            before: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagHistory, Stop> {
        let items = repos
            .flags()
            .history(&self.key, self.environment, self.before, PAGE)?;
        Ok(FlagHistory { items })
    }
}
