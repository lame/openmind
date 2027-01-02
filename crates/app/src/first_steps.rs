//! What a new studio sets up before it opens, and what is left.

use openmind_contract::first_steps::{FirstStep, FirstSteps, LeaveOutFirstStep};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::first_steps::{Part, standing};
use openmind_ports::repos::Repos;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetFirstSteps {}

fn read(repos: &dyn Repos, ask: &Ask<'_>) -> Result<FirstSteps, Stop> {
    let steps = repos.first_steps();
    let done = steps.done(ask.now)?;
    let all = standing(steps.holds()?, &done, &steps.left_out()?);
    let items = all.into_iter().map(|(part, standing)| FirstStep {
        part,
        standing,
        waits_for: part.after().filter(|before| !done.contains(before)),
    });
    Ok(FirstSteps {
        items: items.collect(),
    })
}

impl Query for GetFirstSteps {
    type Answer = FirstSteps;
    const FACTS: Facts = Facts {
        name: "get_first_steps",
        path: "/api/v1/first-steps",
        title: "What is left to set up",
        description: "The parts of setting up a studio, such as its address, prices and timetable, in the order that makes sense, and which are done, open or left out.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::CompanyEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FirstSteps, Stop> {
        read(repos, ask)
    }
}

impl Command for LeaveOutFirstStep {
    type Done = FirstSteps;
    const FACTS: Facts = Facts {
        name: "leave_out_first_step",
        path: "/api/v1/first-steps/leave-out",
        title: "Leave out a part of the set-up",
        description: "Says that this studio does not need a part of the set-up, or takes it up again. It changes only the list of what is left.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            part: Part::Team,
            left_out: true,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::CompanyEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FirstSteps, Stop> {
        let person = ask.person()?;
        if self.left_out && !self.part.can_be_left_out() {
            return Err(Refusal::wrong("part").into());
        }
        if self.left_out {
            repos.first_steps().leave_out(self.part, person, ask.now)?;
        } else {
            repos.first_steps().take_up(self.part)?;
        }
        read(repos, ask)
    }
}
