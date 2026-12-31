//! How often pages show a flag, and with what: to see which one is still in use before it is taken
//! out of the code.

use jiff::ToSpan as _;
use jiff::civil::Date;
use openmind_contract::flags::{FlagUse, NoteFlagsShown};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::flag::Environment;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flags::ShownOn;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::asking::audience;
use super::makes;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;
use crate::marketing::choosing::is_staff;

const MOST_FLAGS: usize = 50;
/// Over all flags, that a page can say at once.
const MOST_COUNTS: usize = 100;
/// Of one variation, that a page can say at once.
const MOST_TIMES: u32 = 10_000;
const MOST_DAYS: u16 = 366;

fn days_ago(days: u16, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Date, DbFault> {
    let today = repos.company().time_zone()?.day(ask.now);
    Ok(today.saturating_sub(i64::from(days).days()))
}

/// Nobody asks about the days before.
pub(super) fn forget(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let before = days_ago(MOST_DAYS, repos, ask)?;
    repos.flags().forget_shown(before)
}

impl Command for NoteFlagsShown {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_flags_shown",
        path: "/api/v1/flags/shown",
        title: "How often a page showed its flags",
        description: "Counts which variations a page showed, when the visitor leaves it. Nothing about the visitor is kept. The same request again counts again, so send it once. It decides nothing: it only tells the studio which flags are still in use.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        let shown = [("on".to_owned(), 1)].into();
        Self {
            environment: Environment::Live,
            shown: [("new-heading".to_owned(), shown)].into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let times = self.shown.values().flat_map(|flag| flag.values());
        let times: Vec<_> = times.copied().collect();
        let number = self.shown.len() <= MOST_FLAGS && times.len() <= MOST_COUNTS;
        let fits = number && times.iter().all(|times| *times <= MOST_TIMES);
        form.check("shown", fits);
        form.finish()?;
        if self.shown.is_empty() || is_staff(repos, ask)? {
            return Ok(Done {});
        }
        let keys: Vec<_> = self.shown.keys().cloned().collect();
        let day = days_ago(0, repos, ask)?;
        for (flag, variations) in repos.flags().variations(audience(ask), Some(&keys))? {
            let Some(shown) = self.shown.get(&flag) else {
                continue;
            };
            // What is no variation of it was made up.
            let known = variations
                .iter()
                .filter_map(|one| shown.get_key_value(&one.key));
            for (variation, times) in known.filter(|(_, times)| **times > 0) {
                let on = ShownOn {
                    flag: &flag,
                    environment: self.environment,
                    variation,
                    day,
                };
                repos.flags().note_shown(&on, *times)?;
            }
        }
        Ok(Done {})
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetFlagUse {
    pub key: String,
    pub environment: Environment,
    /// How far back, from 1 to 366 days.
    pub days: u16,
}

impl Query for GetFlagUse {
    type Answer = FlagUse;
    const FACTS: Facts = Facts {
        name: "get_flag_use",
        path: "/api/v1/flags/use",
        title: "How often a flag is shown",
        description: "How often pages showed each variation of a flag on each day, the newest first. Only pages that say so are counted. An empty list is a sign that the flag can go from the code only if `for_sites` is true and `last_said_on` is recent. Search the code before you take it out.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            key: "new-heading".to_owned(),
            environment: Environment::Live,
            days: 30,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagUse, Stop> {
        if !(1..=MOST_DAYS).contains(&self.days) {
            return Err(Refusal::wrong("days").into());
        }
        let flag = repos.flags().flag(&self.key)?;
        let flag = flag.ok_or(ProblemCode::NotFound)?;
        let since = days_ago(self.days.saturating_sub(1), repos, ask)?;
        let items = repos.flags().shown(&self.key, self.environment, since)?;
        Ok(FlagUse {
            for_sites: flag.for_sites,
            last_said_on: repos.flags().last_shown(self.environment)?,
            items,
        })
    }
}
