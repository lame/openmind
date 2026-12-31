//! The check for robots in the payment box: when it is asked for, and that no card is tried
//! without it then.

use openmind_contract::payment_box::PayInBox;
use openmind_contract::problem::ProblemCode;
use openmind_core::keys::Purpose;
use openmind_core::network::household_of;
use openmind_core::robots::{RobotKeys, should_ask};
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::repos::orders::OrderRow;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::robots::RobotChecks;

use super::in_box::{DAY, HOUR, at_box, before, order_to_pay};
use crate::action::{Ask, Refusal, Said, Stop};

/// Cloudflare gives none that is longer.
const LONGEST_ANSWER: usize = 2_048;

/// What the check said about who pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Person,
    Robot,
    /// The service could not be asked.
    Unknown,
}

/// The network that the box is asked from, in a form that names nobody.
pub fn network_of(ask: &Ask<'_>) -> Result<String, Stop> {
    let network = household_of(&at_box(ask)?.network);
    let root = &ask.secrets.root;
    Ok(root.mark_text(Purpose::NetworkHash, &network))
}

/// The keys of the check, if whoever pays has to pass it now.
pub fn needed(
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<RobotKeys>, Stop> {
    let buyer = order.buyer.as_ref().ok_or(ProblemCode::NotFound)?;
    let repo = repos.payment_box();
    let of_person = repo.declines_of(buyer, before(ask.now, DAY))?;
    let from_network = repo.declines_from(&network_of(ask)?, before(ask.now, HOUR))?;
    if !should_ask(of_person, from_network) {
        return Ok(None);
    }
    // Nothing that a try-out asks for leaves it, so its check is made up too.
    if repos.try_out().is_one()? {
        return Ok(Some(RobotKeys::made_up()));
    }
    Ok(RobotKeys::of(&ask.secrets.variables))
}

/// Refuses to try a card for whoever has to pass the check and did not, just now. It believes only
/// what the service said to us, never the browser. When the service cannot be asked, no card is
/// tried either: or whoever tries out cards would only have to wait for that.
pub fn check(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if needed(order, repos, ask)?.is_none() {
        return Ok(());
    }
    match ask.outside {
        Some(Said::Robot(Seen::Person)) => Ok(()),
        Some(Said::Robot(Seen::Unknown)) => Err(ProblemCode::ServiceUnavailable.into()),
        Some(_) | None => Err(ProblemCode::NeedsRobotCheck.into()),
    }
}

/// Asks the service about the answer that the box sent along, if one is needed.
pub async fn said(
    robots: &dyn RobotChecks,
    store: &dyn Store,
    pay: &PayInBox,
    ask: &Ask<'_>,
) -> Result<Option<Said>, Stop> {
    let Some(answer) = &pay.robot_answer else {
        return Ok(None);
    };
    if answer.is_empty() || answer.len() > LONGEST_ANSWER {
        return Err(Refusal::wrong("robot_answer").into());
    }
    let mut found = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        found = order_to_pay(repos, ask).and_then(|order| needed(&order, repos, ask));
        Ok(())
    })?;
    let Some(keys) = found? else {
        return Ok(None);
    };
    let answer = Secret::new(answer.clone());
    let seen = match robots.is_person(&keys.secret, &answer).await {
        Ok(true) => Seen::Person,
        Ok(false) => Seen::Robot,
        Err(_) => Seen::Unknown,
    };
    Ok(Some(Said::Robot(seen)))
}
