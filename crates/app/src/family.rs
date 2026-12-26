//! Acting for someone one looks after.

use openmind_contract::people::{Family, GetMyFamily};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, Person};
use openmind_ports::repos::Repos;

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::people::guardianship;

/// The person a request is about: the caller, or someone they may book for. Anyone else is as if
/// they were not there.
pub fn on_behalf_of(
    named: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    let caller = ask.person()?;
    let Some(named) = named.filter(|named| *named != caller) else {
        return Ok(caller.clone());
    };
    let mut guardians = repos.directory().guardians(named)?.into_iter();
    if guardians.any(|row| row.guardian == *caller && row.can_book) {
        Ok(named.clone())
    } else {
        Err(ProblemCode::NotFound.into())
    }
}

impl Query for GetMyFamily {
    type Answer = Family;
    const FACTS: Facts = Facts {
        name: "get_my_family",
        path: "/api/v1/me/family",
        title: "Those I look after",
        description: "The people whom the person who asks looks after, such as their children, and whether they may book and pay for each.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Family, Stop> {
        let caller = ask.person()?;
        let rows = repos.directory().dependents(caller)?.into_iter();
        Ok(Family {
            items: rows.map(|row| guardianship(row, caller)).collect(),
        })
    }
}
