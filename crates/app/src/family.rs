//! Acting for someone one looks after.

use openmind_contract::problem::ProblemCode;
use openmind_core::id::{Id, Person};
use openmind_ports::repos::Repos;

use crate::action::{Ask, Stop};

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
