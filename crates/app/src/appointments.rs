//! Private sessions: what is offered, when people are free for it, and how one is booked. Once it is
//! booked it is a session like any other.

use openmind_contract::problem::ProblemCode;
use openmind_core::id::{AppointmentOption, Id};
use openmind_core::service::ServiceKind;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::appointments::OptionRow;

use crate::action::Stop;

pub mod book;
pub mod hours;
pub mod moving;
pub mod options;
pub mod requests;
pub mod standing;
pub mod times;

/// Those whose service is still offered.
fn offered(repos: &dyn Repos) -> Result<Vec<OptionRow>, DbFault> {
    let services = repos.services().all()?;
    let is_offered = |row: &OptionRow| {
        let mut services = services.iter();
        services.any(|one| one.id == row.service && one.kind == ServiceKind::Appointment)
    };
    let rows = repos.appointments().options()?.into_iter();
    Ok(rows.filter(is_offered).collect())
}

pub fn option(id: &Id<AppointmentOption>, repos: &dyn Repos) -> Result<OptionRow, Stop> {
    let found = offered(repos)?.into_iter().find(|row| row.id == *id);
    found.ok_or_else(|| ProblemCode::NotFound.into())
}
