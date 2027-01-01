//! How a flag decides in one environment, and every way it did before.

use openmind_contract::flags::{FlagHistory, GetFlagHistory, SetFlag};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::flag::{Environment, FlagStep, Setting, apply, check_setting};
use openmind_core::id::{Id, Person};
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flags::{FlagRow, NewSetting, SettingRow};

use super::plans::check_alone;
use super::watching::end_changed;
use super::{FIRST, known, makes, setting_of, tell, wrong};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_NAME};

pub const MOST_STEPS: usize = 50;
const PAGE: u32 = 50;

/// Turning something off must be quick, so it takes no more than making it.
fn only_turns_off(steps: &[FlagStep]) -> bool {
    steps.iter().all(|step| *step == FlagStep::TurnOff)
}

/// What setting it takes.
fn permission(environment: Environment, steps: &[FlagStep]) -> Permission {
    if environment == Environment::Live && !only_turns_off(steps) {
        Permission::MarketingApprove
    } else {
        Permission::MarketingEdit
    }
}

/// The setting after these steps, checked against the flag and what it points to.
pub fn stepped(
    flag: &FlagRow,
    row: &SettingRow,
    steps: &[FlagStep],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Setting, Stop> {
    let setting = apply(&row.setting, steps, ask.now).map_err(|_| Refusal::wrong("steps"))?;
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

/// Keeps it as the newest, with why and by whom. The same again changes nothing.
pub fn change(
    row: &SettingRow,
    setting: &Setting,
    (why, by): (&str, Option<&Id<Person>>),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    // The first time counts even so: until then the flag decides nothing.
    if *setting == row.setting && row.version > FIRST {
        return Ok(());
    }
    end_changed(row, setting, repos, ask)?;
    let new = NewSetting {
        flag: &row.flag,
        environment: row.environment,
        setting,
        version: row.version.saturating_add(1),
        note: why,
        by,
    };
    repos.flags().add_setting(&new, ask.now)?;
    tell(&row.flag, repos, ask)?;
    Ok(())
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

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            key: "new-heading".into(),
            environment: Environment::Live,
            steps: vec![FlagStep::TurnOn],
            note: "The front desk has seen it.".into(),
            version: 1,
            flag_version: 2,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(permission(self.environment, &self.steps))
    }

    fn risk(&self) -> Risk {
        match self.environment {
            Environment::Live => Self::RISK,
            Environment::Test => Risk::Change,
        }
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        if repos.flags().flag(self.key.as_typed())?.is_none() {
            return Ok(About::default());
        }
        let permission = permission(self.environment, &self.steps);
        Ok(about::takes(vec![permission], self.risk()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let flag = repos.flags().flag(self.key.as_typed())?;
        let flag = flag.ok_or(ProblemCode::NotFound)?;
        let row = setting_of(self.key.as_typed(), self.environment, repos)?;
        // The values could have changed since someone looked at what this does.
        if row.version != self.version || flag.version != self.flag_version {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        if !only_turns_off(&self.steps) {
            check_alone(&flag, self.environment)?;
        }
        let mut form = Form::default();
        let words = form.words("note", &self.note);
        form.check("steps", (1..=MOST_STEPS).contains(&self.steps.len()));
        form.finish()?;
        let setting = stepped(&flag, &row, &self.steps, repos, ask)?;
        if setting == row.setting {
            return Err(Refusal::wrong("steps").into());
        }
        change(&row, &setting, (&words, Some(ask.person()?)), repos, ask)?;
        Ok(Done {})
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
            key: "new-heading".into(),
            environment: Environment::Live,
            before: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagHistory, Stop> {
        let items =
            repos
                .flags()
                .history(self.key.as_typed(), self.environment, self.before, PAGE)?;
        Ok(FlagHistory { items })
    }
}
