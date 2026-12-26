//! Sessions of a standing time are made weeks ahead, and paid when they can no longer be cancelled
//! for free. So a pack is not used up in advance.

use jiff::SignedDuration;
use openmind_core::appointment::PaidWhen;
use openmind_core::pass::Wish;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::standing::PaidUpTo;

use super::Place;
use super::desk::{is_paid, used_for};
use crate::action::{Ask, Stop};
use crate::passes;

const JOB: JobName = JobName::PayStandingTimes;
/// Until its visit is final, it can still be paid.
const LOOKS_BACK: SignedDuration = SignedDuration::from_hours(24);

/// Takes the visit from the best pass, if this one waited for that and is not paid. That is so for a
/// standing time, and for what is paid afterwards. Without a pass it stays as it is, and the desk
/// sees that it is still to be paid.
pub fn pay_now(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let private = place.session.private.as_ref();
    let option = place.option.as_ref();
    let waited = private.is_some_and(|private| private.standing.is_some())
        || option.is_some_and(|option| option.paid != PaidWhen::AtBooking);
    if !waited || is_paid(row, repos)? {
        return Ok(());
    }
    if let Some(used) = used_for(row, place, &Wish::Best, repos)? {
        passes::take(&used, &row.id, repos, ask)?;
    }
    Ok(())
}

/// The longest time that any studio gives for a free cancel.
fn longest_limit(repos: &dyn Repos) -> Result<SignedDuration, DbFault> {
    let mut longest = 0;
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        let minutes = rules.map_or(0, |rules| rules.booking.cancel_minutes);
        longest = longest.max(minutes);
    }
    Ok(SignedDuration::from_mins(i64::from(longest)))
}

/// Pays those whose time to cancel is over, some in one go. Whether there are more. A round goes
/// past those without a pass, so they hold up nobody, and the next round looks at them again.
pub fn pay_due(repos: &dyn Repos, ask: &Ask<'_>, most: u32) -> Result<bool, Stop> {
    let ahead = longest_limit(repos)?;
    let from = ask.now.saturating_sub(LOOKS_BACK).unwrap_or(ask.now);
    let until = ask.now.saturating_add(ahead).unwrap_or(ask.now);
    let cursor = repos.jobs().cursor(JOB)?;
    // A cursor that cannot be read only starts a new round.
    let after: Option<PaidUpTo> = cursor.and_then(|text| serde_json::from_str(&text).ok());
    let rows = repos
        .standing()
        .standing_unpaid(from, until, after.as_ref(), most)?;
    let mut last = None;
    for row in &rows {
        let place = Place::read(&row.session, repos)?;
        let starts_at = place.session.slot.starts_at;
        if place.rules.booking.cancel_until(starts_at) < ask.now {
            pay_now(row, &place, repos, ask)?;
        }
        last = Some(PaidUpTo {
            starts_at,
            booking: row.id.clone(),
        });
    }
    let is_more = rows.len() >= usize::try_from(most).unwrap_or(usize::MAX);
    let next = last.filter(|_| is_more);
    let next = serde_json::to_string(&next).map_err(|_| DbFault::TooLarge)?;
    repos.jobs().set_cursor(JOB, &next, ask.now)?;
    Ok(is_more)
}
