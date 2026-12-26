//! Sessions of a standing time are made weeks ahead, and paid when they can no longer be cancelled
//! for free. So a pack is not used up in advance.

use jiff::{SignedDuration, Timestamp};
use openmind_core::pass::Wish;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;

use super::Place;
use super::desk::{is_paid, used_for};
use crate::action::{Ask, Stop};
use crate::passes;

/// Until its visit is final, it can still be paid.
const LOOKS_BACK: SignedDuration = SignedDuration::from_hours(24);

/// Takes the visit from the best pass, if this one waited for that and is not paid. Without a pass
/// it stays as it is, and the desk sees that it is still to be paid.
pub fn pay_now(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let private = place.session.private.as_ref();
    let waited = private.is_some_and(|private| private.standing.is_some());
    if !waited || is_paid(row, repos)? {
        return Ok(());
    }
    if let Some(used) = used_for(row, place, &Wish::Best, repos)? {
        passes::take(&used, &row.id, repos, ask)?;
    }
    Ok(())
}

/// Pays all whose time to cancel is over.
pub fn pay_due(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut longest = 0;
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        let minutes = rules.map_or(0, |rules| rules.booking.cancel_minutes);
        longest = longest.max(minutes);
    }
    let ahead = SignedDuration::from_mins(i64::from(longest));
    let from = ask.now.saturating_sub(LOOKS_BACK).unwrap_or(ask.now);
    let until: Timestamp = ask.now.saturating_add(ahead).unwrap_or(ask.now);
    for row in repos.standing().standing_unpaid(from, until)? {
        let place = Place::read(&row.session, repos)?;
        let starts_at = place.session.slot.starts_at;
        if place.live.is_some() && place.rules.booking.cancel_until(starts_at) < ask.now {
            pay_now(&row, &place, repos, ask)?;
        }
    }
    Ok(())
}
