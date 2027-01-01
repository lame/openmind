//! A day after a session, who came is final: whoever was not checked in is marked as missing, and
//! what was paid for the visits is earned.

use openmind_contract::problem::ProblemCode;
use openmind_core::booking::policy::MissedRule;
use openmind_core::booking::{BookingState, TO_SET_RIGHT, Uses, missed};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, Reached};
use openmind_ports::repos::jobs::JobName;

use super::{Place, later};
use crate::action::{Ask, Stop};
use crate::bills::{bill, bill_class};
use crate::deposits::{ask_for_the_rest, or_kept, was_asked};
use crate::fees::{end_with_fee, has_fee};
use crate::passes;

const JOB: JobName = JobName::SettleVisits;

fn reached(repos: &dyn Repos) -> Result<Option<Reached>, DbFault> {
    let cursor = repos.jobs().cursor(JOB)?;
    let column = "cursor_json";
    let read = |text: String| serde_json::from_str(&text).map_err(|_| DbFault::Corrupt { column });
    cursor.map(read).transpose()
}

/// Whether the job has been here. Not the clock but this tells what is in the books.
pub(super) fn is_settled(place: &Place, repos: &dyn Repos) -> Result<bool, DbFault> {
    let session = &place.session;
    let own = (session.slot.ends_at, &session.id);
    let reached = reached(repos)?;
    Ok(reached.is_some_and(|last| own <= (last.ends_at, &last.session)))
}

/// Settles the sessions that ended a day ago, in the order they ended. Whether there may be more.
pub fn settle(repos: &dyn Repos, ask: &Ask<'_>, most: u32) -> Result<bool, Stop> {
    let until = ask.now.checked_sub(TO_SET_RIGHT);
    let until = until.map_err(|_| ProblemCode::NotOpen)?;
    let ended = repos
        .bookings()
        .ended(reached(repos)?.as_ref(), until, most)?;
    for one in &ended {
        let place = Place::read(&one.session, repos)?;
        // What ended before the studio went live is settled elsewhere, so nothing is made up for it.
        if place.is_in_our_books() {
            for row in repos.bookings().live_in(&one.session)? {
                visit(row, &place, repos, ask)?;
            }
            for row in repos.bookings().late(&one.session, None)? {
                passes::earned(&row.id, &place, repos, ask)?;
            }
        }
    }
    if let Some(last) = ended.last() {
        let cursor = serde_json::to_string(last).map_err(|_| DbFault::TooLarge)?;
        repos.jobs().set_cursor(JOB, &cursor, ask.now)?;
    }
    Ok(ended.len() >= usize::try_from(most).unwrap_or(usize::MAX))
}

/// Marked as missing by hand, where that costs nothing, or no more than a deposit.
fn was_free(row: &BookingRow, place: &Place, repos: &dyn Repos) -> Result<bool, DbFault> {
    let costs_nothing = place.rules.booking.no_show == MissedRule::GiveBack;
    Ok(row.state == BookingState::NoShow
        && (costs_nothing || was_asked(&row.id, repos)? || has_fee(&row.id, repos)?))
}

fn visit(row: BookingRow, place: &Place, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let ended = missed(row.state, &place.rules.booking);
    let ended = ended.map(|ended| or_kept(ended, &row.id, place, repos));
    let ended = ended.transpose()?;
    let is_free = ended
        .as_ref()
        .is_some_and(|ended| ended.uses == Uses::GiveBack);
    // Whoever was marked as missing before was dealt with then.
    if !is_free && row.state != BookingState::NoShow {
        later::pay_now(&row, place, repos, ask)?;
    }
    let (row, is_free) = match ended {
        Some(ended) => {
            let cost = end_with_fee(row, ended, place, repos, ask)?;
            (cost.over.row, !cost.is_kept)
        }
        None => (row, false),
    };
    let took_place = matches!(
        row.state,
        BookingState::Booked | BookingState::Attended | BookingState::NoShow
    );
    if took_place {
        if row.state != BookingState::NoShow {
            ask_for_the_rest(&row, place, repos, ask)?;
        }
        if !(is_free || was_free(&row, place, repos)?) {
            bill(&row, place, ask.now, repos, ask)?;
        }
        bill_class(&row, place, repos, ask)?;
        passes::earned(&row.id, place, repos, ask)?;
    }
    Ok(())
}
