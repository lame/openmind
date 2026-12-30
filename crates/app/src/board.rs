//! The board of a studio: what there is to do, by whom and until when.

use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::board::{ProjectState, Reviewer};
use openmind_core::id::{Id, Person, Project, Studio, Task};
use openmind_core::zone::Zone;
use openmind_ports::repos::Repos;
use openmind_ports::repos::board::TaskRow;

use crate::action::{Ask, Stop};

pub mod changes;
pub mod lists;
pub mod moves;
pub mod projects;
pub mod show;
pub mod tasks;

/// Who works with the board of this studio.
pub fn works_in(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::TasksEdit, Scope::Studio(studio.clone()))
}

/// Where the studio is known only once the task or project is found, it is checked then.
pub fn works() -> Need {
    Need::CanSomewhere(Permission::TasksEdit)
}

pub fn check_works_in(studio: &Id<Studio>, ask: &Ask<'_>) -> Result<(), Stop> {
    let met = ask.actor.meets(&works_in(studio));
    Ok(met.map_err(|_| ProblemCode::NotAllowed)?)
}

fn reviewer(studio: &Id<Studio>, ask: &Ask<'_>) -> Reviewer {
    let need = Need::Can(Permission::TasksApprove, Scope::Studio(studio.clone()));
    match ask.actor.meets(&need) {
        Ok(()) => Reviewer::Yes,
        Err(_) => Reviewer::No,
    }
}

/// A task that the caller may work with.
fn task(id: &Id<Task>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TaskRow, Stop> {
    let row = repos.board().task(id)?.ok_or(ProblemCode::NotFound)?;
    check_works_in(&row.studio, ask)?;
    Ok(row)
}

pub fn zone(studio: &Id<Studio>, repos: &dyn Repos) -> Result<Zone, Stop> {
    let mut studios = repos.places().studios()?.into_iter();
    let found = studios.find(|row| row.id == *studio);
    Ok(found.ok_or(ProblemCode::NotFound)?.time_zone)
}

/// Whether the person works in the studio, or was named there `before`: a task
/// stays with someone who has left until it is given to someone else.
fn fits_person(
    person: Option<&Id<Person>>,
    before: Option<&Id<Person>>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<bool, Stop> {
    let Some(person) = person.filter(|person| Some(*person) != before) else {
        return Ok(true);
    };
    let staff = repos.schedule().staff_of(studio)?;
    Ok(staff.iter().any(|one| one.person == *person))
}

/// Whether a task can be put into the project: one that is open, in the same studio, or the one it is
/// in already.
fn fits_project(
    project: Option<&Id<Project>>,
    before: Option<&Id<Project>>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<bool, Stop> {
    let Some(project) = project.filter(|project| Some(*project) != before) else {
        return Ok(true);
    };
    let found = repos.board().project(project)?;
    Ok(found.is_some_and(|row| row.studio == *studio && row.info.plan.state == ProjectState::Open))
}
