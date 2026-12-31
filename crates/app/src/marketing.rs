//! The marketing hub: where the studio speaks, what it plans to say, and who agreed to it.

use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Channel, Id, MarketingPlan, Studio};
use openmind_core::zone::Zone;
use openmind_ports::repos::marketing::{ChannelRow, Kept};
use openmind_ports::repos::{Repos, Saved};

use crate::action::{Ask, Stop};

pub mod auto_emails;
pub(crate) mod auto_sending;
pub mod calendar;
pub mod campaigns;
pub mod channels;
pub mod choosing;
pub mod clips;
pub mod codes;
pub mod email_pictures;
pub mod experiments;
pub mod feeds;
pub mod ideas;
pub mod letters;
pub mod links;
pub mod media;
pub(crate) mod moving;
pub mod outlook;
pub mod plans;
pub mod posts;
pub mod referrals;
pub(crate) mod reminders;
pub mod results;
pub mod returned;
pub mod sending;
pub mod small;
pub(crate) mod test_emails;
mod writing;

/// What most of the hub needs. Where it is about one channel, the studio of that channel is
/// checked once it is known.
pub(crate) fn makes() -> Need {
    Need::CanSomewhere(Permission::MarketingEdit)
}

fn scope(studio: Option<&Id<Studio>>) -> Scope {
    studio.map_or(Scope::Company, |studio| Scope::Studio(studio.clone()))
}

/// Those where the caller does marketing.
fn own_studios(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<Id<Studio>>, Stop> {
    let studios = repos.places().studios()?.into_iter().map(|row| row.id);
    let is_own = |id: &Id<Studio>| {
        let need = Need::Can(Permission::MarketingEdit, scope(Some(id)));
        ask.actor.meets(&need).is_ok()
    };
    Ok(studios.filter(is_own).collect())
}

/// Whether the caller may do this for the studio of the channel.
fn may(permission: Permission, channel: &ChannelRow, ask: &Ask<'_>) -> bool {
    let need = Need::Can(permission, scope(channel.studio.as_ref()));
    ask.actor.meets(&need).is_ok()
}

/// A channel that still takes posts, for someone who may do this there.
fn channel(
    id: &Id<Channel>,
    permission: Permission,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ChannelRow, Stop> {
    let mut rows = repos.marketing().channels()?.into_iter();
    let row = rows
        .find(|row| row.id == *id && row.kept == Kept::Yes)
        .ok_or(ProblemCode::NotFound)?;
    if !may(permission, &row, ask) {
        return Err(ProblemCode::NotAllowed.into());
    }
    Ok(row)
}

/// The clock of a channel: that of its studio, or of the company.
fn zone(channel: &ChannelRow, repos: &dyn Repos) -> Result<Zone, Stop> {
    let mut studios = repos.places().studios()?.into_iter();
    match studios.find(|studio| Some(&studio.id) == channel.studio.as_ref()) {
        Some(studio) => Ok(studio.time_zone),
        None => Ok(repos.company().time_zone()?),
    }
}

/// Refuses a plan that is not there or was archived.
fn check_plan(plan: Option<&Id<MarketingPlan>>, repos: &dyn Repos) -> Result<(), Stop> {
    let Some(plan) = plan else {
        return Ok(());
    };
    let plans = repos.marketing().plans()?;
    let is_there = plans.iter().any(|row| row.id == *plan);
    Ok(is_there.then_some(()).ok_or(ProblemCode::NotFound)?)
}

fn kept(saved: Saved) -> Result<(), ProblemCode> {
    match saved {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile),
    }
}
